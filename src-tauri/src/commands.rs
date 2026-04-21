use crate::config::{build_http_client, AppConfig, ConfigStatus};
use crate::domain::{
    AiAnomalyReport, AiEscalationReport, AiPositionRanking, AiPostmortem, AssistantStatus,
    DashboardSummary, MarketPositionSnapshot, MarketSnapshot, MorphoLiquidationCandidate,
    MorphoLiquidationCandidateSearchResult, MorphoPositionConfirmation, OperatorWalletStatus,
    Opportunity, OpportunityExplanation, OpportunityStatus, PositionReviewExplanation,
    PositionReviewStatus, PreflightResult, PrivateExecutionAttempt,
};
use crate::services::morpho::MorphoClient;
use crate::services::morpho_confirm::MorphoConfirmationClient;
use crate::services::openai::OpenAiClient;
use crate::services::preflight::PreflightEngine;
use crate::services::private_execution::PrivateExecutionClient;
use crate::services::protocols::{MorphoScanner, ProtocolScanner};
use ethers_core::types::U256;
use ethers_signers::{LocalWallet, Signer};
use serde::Deserialize;
use serde_json::json;
use std::time::{SystemTime, UNIX_EPOCH};

const LIVE_OPPORTUNITY_MARKET_LIMIT: usize = 8;
const LIVE_OPPORTUNITY_ROWS_PER_MARKET: usize = 3;

async fn live_opportunities(config: &AppConfig) -> Result<Vec<Opportunity>, String> {
    // Add all protocol scanners here
    let scanners: Vec<Box<dyn ProtocolScanner>> = vec![
        Box::new(MorphoScanner {
            client: crate::services::morpho::MorphoClient::new(config),
        }),
        // Future: Box::new(AaveScanner { ... }),
    ];

    let mut opportunities = Vec::new();

    for scanner in scanners {
        let markets = scanner.fetch_markets().await?;
        for market in markets
            .into_iter()
            .filter(is_phase4_supported_market)
            .take(LIVE_OPPORTUNITY_MARKET_LIMIT)
        {
            let positions = scanner.fetch_positions(&market).await?;
            let updated_at = unix_timestamp_string();
            for position in positions
                .into_iter()
                .filter(|position| {
                    matches!(
                        position.status,
                        PositionReviewStatus::Review | PositionReviewStatus::Watch
                    )
                })
                .take(LIVE_OPPORTUNITY_ROWS_PER_MARKET)
            {
                opportunities.push(Opportunity {
                    id: format!(
                        "{}:{}",
                        market.unique_key,
                        position.user_address.to_lowercase()
                    ),
                    protocol: scanner.protocol_name().into(),
                    chain: "Ethereum".into(),
                    market: market.market.clone(),
                    borrower: position.user_address.clone(),
                    debt_asset: market.loan_asset_symbol.clone(),
                    collateral_asset: market.collateral_asset_symbol.clone(),
                    borrow_usd: position.borrow_assets_usd,
                    collateral_usd: position.collateral_usd,
                    ltv_proxy: position.ltv_proxy,
                    lltv: position.lltv,
                    distance_to_lltv: position.distance_to_lltv,
                    status: match position.status {
                        PositionReviewStatus::Review => OpportunityStatus::Actionable,
                        PositionReviewStatus::Watch => OpportunityStatus::Watch,
                        PositionReviewStatus::Observed => OpportunityStatus::Risky,
                    },
                    updated_at: updated_at.clone(),
                });
            }
        }
    }

    opportunities.sort_by(|a, b| {
        a.distance_to_lltv
            .partial_cmp(&b.distance_to_lltv)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| {
                b.borrow_usd
                    .partial_cmp(&a.borrow_usd)
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
    });

    Ok(opportunities)
}

fn unix_timestamp_string() -> String {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs().to_string())
        .unwrap_or_else(|_| "0".to_string())
}

fn explain(opportunity: &Opportunity) -> OpportunityExplanation {
    let (verdict, operator_action) = match opportunity.status {
        OpportunityStatus::Actionable => (
            "Closest indexed borrower on the live board",
            "Confirm on-chain immediately and only submit if exact state flips live on the current block.",
        ),
        OpportunityStatus::Watch => (
            "Near-threshold borrower",
            "Keep it on the board and refresh often. It is close enough that a small move could matter.",
        ),
        OpportunityStatus::Risky => (
            "Low-priority borrower",
            "Do not act yet. Leave it on the broader market board until it moves closer to LLTV.",
        ),
    };

    let narrative = format!(
        "Borrow is ${:.2}, collateral is ${:.2}, proxy LTV is {:.2}%, and market LLTV is {:.2}%. Gap to LLTV is {:.2} percentage points. This board is ranked by live indexed proximity to the threshold, then by borrow size.",
        opportunity.borrow_usd,
        opportunity.collateral_usd,
        opportunity.ltv_proxy * 100.0,
        opportunity.lltv * 100.0,
        opportunity.distance_to_lltv * 100.0,
    );

    let primary_risk = if opportunity.collateral_usd <= 0.0 {
        "Collateral value is missing or zero in the indexed snapshot, so this row is not reliable without direct confirmation.".to_string()
    } else if opportunity.distance_to_lltv <= 0.0 {
        "The indexed row is already at or beyond LLTV, but execution still depends on exact on-chain confirmation."
            .to_string()
    } else if opportunity.distance_to_lltv <= 0.01 {
        "The borrower is close, but still below the threshold. A small price move can change that quickly."
            .to_string()
    } else {
        "The main risk is that this is only indexed data. Exact on-chain state can still differ by the time you act.".to_string()
    };

    OpportunityExplanation {
        opportunity_id: opportunity.id.clone(),
        verdict: verdict.into(),
        narrative,
        primary_risk,
        operator_action: operator_action.into(),
    }
}

fn explain_position(position: &MarketPositionSnapshot) -> PositionReviewExplanation {
    let verdict = match position.status {
        PositionReviewStatus::Review => "High-priority borrower review",
        PositionReviewStatus::Watch => "Watchlist borrower",
        PositionReviewStatus::Observed => "Observed borrower",
    };

    let narrative = format!(
        "Borrow exposure is ${:.2}, collateral is ${:.2}, proxy LTV is {:.2}%, and market LLTV is {:.2}%. Distance to LLTV is {:.2} percentage points.",
        position.borrow_assets_usd,
        position.collateral_usd,
        position.ltv_proxy * 100.0,
        position.lltv * 100.0,
        position.distance_to_lltv * 100.0,
    );

    let primary_risk = if position.collateral_usd <= 0.0 {
        "Collateral USD is zero or missing in the indexed snapshot, so the proxy view is unreliable.".to_string()
    } else if position.distance_to_lltv <= 0.0 {
        "Proxy LTV is already at or beyond LLTV, but this still requires on-chain confirmation before acting.".to_string()
    } else if position.distance_to_lltv <= 0.03 {
        "This borrower is close enough to LLTV that small market moves could matter.".to_string()
    } else {
        "This is still only an indexed API snapshot, not the final execution truth.".to_string()
    };

    let operator_action = match position.status {
        PositionReviewStatus::Review => {
            "Pull on-chain market params, oracle price, and user state next. This is the right kind of row to escalate.".to_string()
        }
        PositionReviewStatus::Watch => {
            "Keep this row visible and refresh it periodically. It is interesting, but not yet a top-priority escalation.".to_string()
        }
        PositionReviewStatus::Observed => {
            "No action yet. Leave it in observed unless later scans move it closer to LLTV.".to_string()
        }
    };

    PositionReviewExplanation {
        user_address: position.user_address.clone(),
        market_unique_key: position.market_unique_key.clone(),
        verdict: verdict.into(),
        narrative,
        primary_risk,
        operator_action,
    }
}

#[tauri::command]
pub async fn get_dashboard_summary() -> Result<DashboardSummary, String> {
    let config = AppConfig::from_env();
    let opportunities = live_opportunities(&config).await?;

    let actionable_count = opportunities
        .iter()
        .filter(|item| matches!(item.status, OpportunityStatus::Actionable))
        .count();

    let total_borrow_usd = opportunities
        .iter()
        .map(|item| item.borrow_usd.max(0.0))
        .sum::<f64>();

    Ok(DashboardSummary {
        protocol: "Morpho".into(),
        chain: "Ethereum".into(),
        scan_status: with_config_warnings(
            "live market feed + indexed borrower board + on-chain confirmation".into(),
            config.scan_warning_messages(),
        ),
        relay_status: relay_status(&config),
        candidate_count: opportunities.len(),
        actionable_count,
        total_borrow_usd,
    })
}

#[tauri::command]
pub async fn list_opportunities() -> Result<Vec<Opportunity>, String> {
    let config = AppConfig::from_env();
    let mut opportunities = live_opportunities(&config).await?;

    opportunities.sort_by(|a, b| {
        a.distance_to_lltv
            .partial_cmp(&b.distance_to_lltv)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| {
                b.borrow_usd
                    .partial_cmp(&a.borrow_usd)
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
    });

    Ok(opportunities)
}

#[tauri::command]
pub async fn explain_opportunity(id: String) -> Result<OpportunityExplanation, String> {
    let config = AppConfig::from_env();
    let opportunities = live_opportunities(&config).await?;

    let opportunity = opportunities
        .iter()
        .find(|item| item.id == id)
        .ok_or_else(|| format!("no opportunity found for id: {id}"))?;

    Ok(explain(opportunity))
}

#[tauri::command]
pub async fn list_live_markets() -> Result<Vec<MarketSnapshot>, String> {
    let config = AppConfig::from_env();
    let client = MorphoClient::new(&config);

    client
        .fetch_listed_markets()
        .await
        .map_err(|error| error.to_string())
}

#[tauri::command]
pub async fn list_market_positions(
    market_unique_key: String,
    market_lltv: f64,
) -> Result<Vec<MarketPositionSnapshot>, String> {
    let config = AppConfig::from_env();
    let client = MorphoClient::new(&config);

    client
        .fetch_market_positions(&market_unique_key, market_lltv)
        .await
        .map_err(|error| error.to_string())
}

#[tauri::command]
pub async fn explain_market_position(
    market_unique_key: String,
    market_lltv: f64,
    user_address: String,
) -> Result<PositionReviewExplanation, String> {
    let config = AppConfig::from_env();
    let client = MorphoClient::new(&config);

    let positions = client
        .fetch_market_positions(&market_unique_key, market_lltv)
        .await
        .map_err(|error| error.to_string())?;

    let position = positions
        .iter()
        .find(|item| item.user_address.eq_ignore_ascii_case(&user_address))
        .ok_or_else(|| format!("no position found for user: {user_address}"))?;

    Ok(explain_position(position))
}

#[tauri::command]
pub async fn confirm_morpho_position(
    market_unique_key: String,
    user_address: String,
) -> Result<MorphoPositionConfirmation, String> {
    let config = AppConfig::from_env();
    let client = MorphoConfirmationClient::new(&config).map_err(|error| error.to_string())?;

    client
        .confirm_position(&market_unique_key, &user_address)
        .await
        .map_err(|error| error.to_string())
}

#[tauri::command]
pub async fn find_morpho_liquidation_candidate(
) -> Result<MorphoLiquidationCandidateSearchResult, String> {
    // Wider health-factor window: the indexed API can be minutes stale, so we
    // confirm everything ≤ 5% above LLTV rather than relying on proxy LTV alone.
    const MAX_HEALTH_FACTOR: f64 = 1.05;
    const MAX_MARKETS: usize = 64;
    const MAX_CONFIRMATIONS: usize = 64;
    const AT_RISK_FETCH_LIMIT: i32 = 500;

    let config = AppConfig::from_env();
    let market_client = MorphoClient::with_page_size(&config, 64);
    let confirmation_client =
        MorphoConfirmationClient::new(&config).map_err(|error| error.to_string())?;

    let markets = market_client
        .fetch_listed_markets()
        .await
        .map_err(|error| error.to_string())?;

    let phase4_markets: Vec<_> = markets
        .into_iter()
        .filter(is_phase4_supported_market)
        .take(MAX_MARKETS)
        .collect();

    let scanned_markets = phase4_markets.len();

    // Build a map of market_key → lltv and collect all keys for the batch query
    let market_lltv_by_key: std::collections::HashMap<String, f64> = phase4_markets
        .iter()
        .map(|m| (m.unique_key.clone(), m.lltv))
        .collect();
    let market_keys: Vec<String> = phase4_markets
        .iter()
        .map(|m| m.unique_key.clone())
        .collect();

    // Single batch API call to fetch all at-risk positions across all Phase 4 markets
    let positions = match market_client
        .fetch_at_risk_positions(
            &market_keys,
            &market_lltv_by_key,
            MAX_HEALTH_FACTOR,
            AT_RISK_FETCH_LIMIT,
        )
        .await
    {
        Ok(value) => value,
        Err(error) => {
            // Fall back to per-market fetching if the batch health-factor query fails
            // (e.g., the API endpoint doesn't support the healthFactor filter yet)
            return find_morpho_liquidation_candidate_fallback(
                market_client,
                confirmation_client,
                phase4_markets,
                scanned_markets,
            )
            .await
            .map_err(|e| format!("fallback scan failed: {e}; original error: {error}"));
        }
    };

    let scanned_positions = positions.len();
    let mut confirmed_positions = 0usize;
    let mut errors = Vec::new();
    let mut closest: Option<MorphoLiquidationCandidate> = None;

    // Sort by closest to LLTV first, then largest borrow for tiebreaking
    let mut candidates = positions;
    candidates.sort_by(|a, b| {
        a.distance_to_lltv
            .partial_cmp(&b.distance_to_lltv)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| {
                b.borrow_assets_usd
                    .partial_cmp(&a.borrow_assets_usd)
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
    });

    for position in candidates {
        if confirmed_positions >= MAX_CONFIRMATIONS {
            break;
        }

        // Look up the market snapshot for this position
        let market = match phase4_markets
            .iter()
            .find(|m| m.unique_key == position.market_unique_key)
        {
            Some(m) => m.clone(),
            None => continue,
        };

        confirmed_positions += 1;

        let confirmation = match confirmation_client
            .confirm_position(&market.unique_key, &position.user_address)
            .await
        {
            Ok(value) => value,
            Err(error) => {
                errors.push(format!(
                    "{} {}: {}",
                    market.market, position.user_address, error
                ));
                continue;
            }
        };

        let candidate = MorphoLiquidationCandidate {
            market: market.clone(),
            position,
            confirmation,
        };

        if candidate.confirmation.liquidation_live_this_block {
            let summary = format!(
                "Found live borrower after scanning {scanned_markets} Phase 4 markets, {scanned_positions} at-risk indexed positions, and {confirmed_positions} on-chain confirmations."
            );

            return Ok(MorphoLiquidationCandidateSearchResult {
                found: Some(candidate),
                closest,
                scanned_markets,
                scanned_positions,
                confirmed_positions,
                errors,
                summary,
            });
        }

        closest = better_candidate(closest, candidate);
    }

    let summary = if let Some(candidate) = &closest {
        let exact_ltv = candidate
            .confirmation
            .exact_ltv
            .map(|value| format!("{:.4}%", value * 100.0))
            .unwrap_or_else(|| "n/a".to_string());

        format!(
            "No live borrower found after scanning {scanned_markets} markets, {scanned_positions} at-risk positions, and {confirmed_positions} exact confirmations. Closest confirmed row is {} on {} at LTV {exact_ltv} vs LLTV {:.4}%.",
            candidate.position.user_address,
            candidate.market.market,
            candidate.confirmation.exact_lltv * 100.0
        )
    } else {
        format!(
            "No near-threshold borrowers found after scanning {scanned_markets} Phase 4 markets (health factor ≤ {MAX_HEALTH_FACTOR})."
        )
    };

    Ok(MorphoLiquidationCandidateSearchResult {
        found: None,
        closest,
        scanned_markets,
        scanned_positions,
        confirmed_positions,
        errors,
        summary,
    })
}

/// Fallback scanner used when the health-factor batch query is unsupported.
/// Scans per-market with a wider distance threshold.
async fn find_morpho_liquidation_candidate_fallback(
    market_client: MorphoClient,
    confirmation_client: MorphoConfirmationClient,
    phase4_markets: Vec<MarketSnapshot>,
    scanned_markets: usize,
) -> Result<MorphoLiquidationCandidateSearchResult, String> {
    const MAX_DISTANCE_TO_LLTV: f64 = 0.05;
    const MAX_CONFIRMATIONS: usize = 64;
    const MAX_CANDIDATES_PER_MARKET: usize = 12;

    let mut scanned_positions = 0usize;
    let mut confirmed_positions = 0usize;
    let mut errors = Vec::new();
    let mut closest: Option<MorphoLiquidationCandidate> = None;

    for market in &phase4_markets {
        let positions = match market_client
            .fetch_market_positions(&market.unique_key, market.lltv)
            .await
        {
            Ok(value) => value,
            Err(error) => {
                errors.push(format!("{}: {}", market.market, error));
                continue;
            }
        };

        scanned_positions += positions.len();

        let mut candidates: Vec<MarketPositionSnapshot> = positions
            .into_iter()
            .filter(|p| {
                p.borrow_assets_usd > 0.0
                    && p.collateral_usd > 0.0
                    && p.distance_to_lltv <= MAX_DISTANCE_TO_LLTV
            })
            .collect();

        candidates.sort_by(|a, b| {
            a.distance_to_lltv
                .partial_cmp(&b.distance_to_lltv)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| {
                    b.borrow_assets_usd
                        .partial_cmp(&a.borrow_assets_usd)
                        .unwrap_or(std::cmp::Ordering::Equal)
                })
        });

        for position in candidates.into_iter().take(MAX_CANDIDATES_PER_MARKET) {
            if confirmed_positions >= MAX_CONFIRMATIONS {
                break;
            }

            confirmed_positions += 1;

            let confirmation = match confirmation_client
                .confirm_position(&market.unique_key, &position.user_address)
                .await
            {
                Ok(value) => value,
                Err(error) => {
                    errors.push(format!(
                        "{} {}: {}",
                        market.market, position.user_address, error
                    ));
                    continue;
                }
            };

            let candidate = MorphoLiquidationCandidate {
                market: market.clone(),
                position,
                confirmation,
            };

            if candidate.confirmation.liquidation_live_this_block {
                let summary = format!(
                    "Found live borrower after scanning {scanned_markets} markets and {confirmed_positions} confirmations (fallback mode)."
                );

                return Ok(MorphoLiquidationCandidateSearchResult {
                    found: Some(candidate),
                    closest,
                    scanned_markets,
                    scanned_positions,
                    confirmed_positions,
                    errors,
                    summary,
                });
            }

            closest = better_candidate(closest, candidate);
        }

        if confirmed_positions >= MAX_CONFIRMATIONS {
            break;
        }
    }

    let summary = if let Some(candidate) = &closest {
        let exact_ltv = candidate
            .confirmation
            .exact_ltv
            .map(|v| format!("{:.4}%", v * 100.0))
            .unwrap_or_else(|| "n/a".to_string());

        format!(
            "Fallback scan: no live borrower. Closest: {} on {} at LTV {exact_ltv} vs LLTV {:.4}%.",
            candidate.position.user_address,
            candidate.market.market,
            candidate.confirmation.exact_lltv * 100.0
        )
    } else {
        format!(
            "Fallback scan: no near-threshold borrowers found across {scanned_markets} markets."
        )
    };

    Ok(MorphoLiquidationCandidateSearchResult {
        found: None,
        closest,
        scanned_markets,
        scanned_positions,
        confirmed_positions,
        errors,
        summary,
    })
}

#[tauri::command]
pub async fn submit_private_morpho_execution(
    market_unique_key: String,
    user_address: String,
) -> Result<PrivateExecutionAttempt, String> {
    let config = AppConfig::from_env();
    let confirmation_client =
        MorphoConfirmationClient::new(&config).map_err(|error| error.to_string())?;
    let execution_client =
        PrivateExecutionClient::new(&config).map_err(|error| error.to_string())?;

    let confirmation = confirmation_client
        .confirm_position(&market_unique_key, &user_address)
        .await
        .map_err(|error| error.to_string())?;

    execution_client
        .submit(&confirmation)
        .await
        .map_err(|error| error.to_string())
}

#[tauri::command]
pub async fn check_private_morpho_execution(
    tx_hash: String,
    max_block_number: u64,
) -> Result<PrivateExecutionAttempt, String> {
    let config = AppConfig::from_env();
    let execution_client =
        PrivateExecutionClient::new(&config).map_err(|error| error.to_string())?;

    execution_client
        .check_status(&tx_hash, max_block_number)
        .await
        .map_err(|error| error.to_string())
}

#[tauri::command]
pub async fn retry_private_morpho_execution(
    market_unique_key: String,
    user_address: String,
    previous_attempt_number: u32,
    previous_tx_hash: Option<String>,
) -> Result<PrivateExecutionAttempt, String> {
    let config = AppConfig::from_env();
    let confirmation_client =
        MorphoConfirmationClient::new(&config).map_err(|error| error.to_string())?;
    let execution_client =
        PrivateExecutionClient::new(&config).map_err(|error| error.to_string())?;

    let confirmation = confirmation_client
        .confirm_position(&market_unique_key, &user_address)
        .await
        .map_err(|error| error.to_string())?;

    execution_client
        .retry(
            &confirmation,
            previous_attempt_number,
            previous_tx_hash.as_deref(),
        )
        .await
        .map_err(|error| error.to_string())
}

// ── helpers ──────────────────────────────────────────────────────────────────

fn better_candidate(
    current: Option<MorphoLiquidationCandidate>,
    candidate: MorphoLiquidationCandidate,
) -> Option<MorphoLiquidationCandidate> {
    match current {
        None => Some(candidate),
        Some(current) => {
            let current_gap = exact_gap_to_lltv(&current);
            let candidate_gap = exact_gap_to_lltv(&candidate);

            if candidate_gap < current_gap {
                Some(candidate)
            } else {
                Some(current)
            }
        }
    }
}

fn exact_gap_to_lltv(candidate: &MorphoLiquidationCandidate) -> f64 {
    candidate
        .confirmation
        .exact_ltv
        .map(|ltv| candidate.confirmation.exact_lltv - ltv)
        .unwrap_or(f64::MAX)
}

fn is_phase4_supported_market(market: &MarketSnapshot) -> bool {
    market.loan_asset_symbol == "WETH"
        && matches!(
            market.collateral_asset_symbol.as_str(),
            "wstETH" | "weETH" | "rETH"
        )
}

fn relay_status(config: &AppConfig) -> String {
    let warnings = config.private_execution_warning_messages();

    match config.private_execution_status() {
        ConfigStatus::Ready => {
            with_config_warnings("flashbots private submit configured".to_string(), warnings)
        }
        ConfigStatus::NeedsSetup => {
            let missing = config.private_execution_missing_vars();
            let mut reasons = Vec::new();

            if !missing.is_empty() {
                reasons.push(format!("missing {}", missing.join(", ")));
            }
            if !warnings.is_empty() {
                reasons.push(format!("fix {}", warnings.join("; ")));
            }

            format!("private relay not configured: {}", reasons.join("; "))
        }
    }
}

fn with_config_warnings(summary: String, warnings: Vec<String>) -> String {
    if warnings.is_empty() {
        summary
    } else {
        format!("{summary} Config notes: {}", warnings.join("; "))
    }
}

#[derive(Debug, Deserialize)]
struct RpcEnvelope<T> {
    result: Option<T>,
    error: Option<RpcError>,
}

#[derive(Debug, Deserialize)]
struct RpcError {
    message: String,
}

#[tauri::command]
pub async fn get_operator_wallet_status() -> Result<OperatorWalletStatus, String> {
    let config = AppConfig::from_env();
    let warnings = config.private_execution_warning_messages();

    let operator_private_key = match config.operator_private_key.as_deref() {
        Some(value) if !value.trim().is_empty() => value,
        _ => {
            let missing = config.private_execution_missing_vars();
            let mut clauses = Vec::new();

            if !missing.is_empty() {
                clauses.push(format!("Missing {}.", missing.join(", ")));
            }
            if !warnings.is_empty() {
                clauses.push(format!("Config notes: {}", warnings.join("; ")));
            }

            return Ok(OperatorWalletStatus {
                address: None,
                balance_eth: None,
                executor_address: config.phase4_executor_address.clone(),
                summary: format!("No operator wallet configured yet. {}", clauses.join(" ")),
            });
        }
    };

    let wallet: LocalWallet = match operator_private_key.parse() {
        Ok(wallet) => wallet,
        Err(_) => {
            return Ok(OperatorWalletStatus {
                address: None,
                balance_eth: None,
                executor_address: config.phase4_executor_address.clone(),
                summary: with_config_warnings(
                    "Operator wallet is configured, but the private key is invalid.".to_string(),
                    warnings,
                ),
            })
        }
    };
    let address = format!("{:#x}", wallet.address());

    let Some(rpc_url) = config.morpho_rpc_url.clone() else {
        return Ok(OperatorWalletStatus {
            address: Some(address),
            balance_eth: None,
            executor_address: config.phase4_executor_address.clone(),
            summary: with_config_warnings(
                "Operator wallet loaded, but MORPHO_RPC_URL is missing so the live ETH balance is unavailable."
                    .to_string(),
                warnings,
            ),
        });
    };

    let balance_hex =
        rpc_call::<String>(&rpc_url, "eth_getBalance", json!([address, "latest"])).await?;

    let balance_wei = parse_hex_u256(&balance_hex)?;
    let balance_eth = wei_to_eth(balance_wei);

    Ok(OperatorWalletStatus {
        address: Some(address),
        balance_eth: Some(balance_eth),
        executor_address: config.phase4_executor_address.clone(),
        summary: if config.executor_configured() {
            with_config_warnings(
                "Operator wallet and executor are loaded for live review.".to_string(),
                warnings,
            )
        } else {
            with_config_warnings(
                "Operator wallet is loaded. Add PHASE4_EXECUTOR_ADDRESS to enable live execution from this app."
                    .to_string(),
                warnings,
            )
        },
    })
}

async fn rpc_call<T>(rpc_url: &str, method: &str, params: serde_json::Value) -> Result<T, String>
where
    T: serde::de::DeserializeOwned,
{
    let response = build_http_client()
        .post(rpc_url)
        .json(&json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": method,
            "params": params,
        }))
        .send()
        .await
        .map_err(|error| error.to_string())?;

    let envelope: RpcEnvelope<T> = response.json().await.map_err(|error| error.to_string())?;

    if let Some(error) = envelope.error {
        return Err(error.message);
    }

    envelope
        .result
        .ok_or_else(|| format!("rpc method `{method}` returned no result"))
}

fn parse_hex_u256(value: &str) -> Result<U256, String> {
    let trimmed = value.trim();
    let trimmed = trimmed.strip_prefix("0x").unwrap_or(trimmed);

    U256::from_str_radix(trimmed, 16).map_err(|error| error.to_string())
}

fn wei_to_eth(value: U256) -> f64 {
    value
        .to_string()
        .parse::<f64>()
        .map(|raw| raw / 1_000_000_000_000_000_000.0)
        .unwrap_or(0.0)
}

fn openai_client(config: &AppConfig) -> Result<OpenAiClient, String> {
    let key = config.openai_api_key.clone().ok_or_else(|| {
        "OPENAI_API_KEY is not set. Export it in your environment and restart the app.".to_string()
    })?;

    Ok(OpenAiClient::new(key, config.openai_model.clone()))
}

#[tauri::command]
pub async fn get_assistant_status() -> Result<AssistantStatus, String> {
    let config = AppConfig::from_env();
    let warnings = config.assistant_warning_messages();

    Ok(AssistantStatus {
        enabled: config.assistant_status() == ConfigStatus::Ready,
        model: config.openai_api_key.as_ref().map(|_| config.openai_model.clone()),
        summary: match config.assistant_status() {
            ConfigStatus::Ready => with_config_warnings(
                format!(
                    "Live OpenAI assistant ready on {} via the Responses API.",
                    config.openai_model
                ),
                warnings,
            ),
            ConfigStatus::NeedsSetup => with_config_warnings(
                "Local fallback briefing active. Add OPENAI_API_KEY and restart the app to enable the live assistant."
                    .to_string(),
                warnings,
            ),
        },
    })
}

/// Serialise a slice of positions into compact JSON for the model prompt.
/// Caps at 50 rows (already sorted hottest-first by MorphoClient).
fn positions_to_prompt_json(positions: &[MarketPositionSnapshot]) -> String {
    #[derive(serde::Serialize)]
    #[serde(rename_all = "camelCase")]
    struct Row<'a> {
        user_address: &'a str,
        borrow_assets_usd: f64,
        collateral_usd: f64,
        ltv_proxy: f64,
        lltv: f64,
        distance_to_lltv: f64,
        status: &'a str,
    }

    let rows: Vec<Row<'_>> = positions
        .iter()
        .take(50)
        .map(|p| Row {
            user_address: &p.user_address,
            borrow_assets_usd: p.borrow_assets_usd,
            collateral_usd: p.collateral_usd,
            ltv_proxy: p.ltv_proxy,
            lltv: p.lltv,
            distance_to_lltv: p.distance_to_lltv,
            status: match p.status {
                crate::domain::PositionReviewStatus::Review => "review",
                crate::domain::PositionReviewStatus::Watch => "watch",
                crate::domain::PositionReviewStatus::Observed => "observed",
            },
        })
        .collect();

    serde_json::to_string(&rows).unwrap_or_default()
}

// ── AI commands ──────────────────────────────────────────────────────────────

/// AI-powered explanation of a single liquidation opportunity.
#[tauri::command]
pub async fn ai_explain_opportunity(id: String) -> Result<OpportunityExplanation, String> {
    let config = AppConfig::from_env();
    let ai = openai_client(&config)?;

    let opportunities = live_opportunities(&config).await?;
    let opp = opportunities
        .iter()
        .find(|o| o.id == id)
        .ok_or_else(|| format!("no opportunity found for id: {id}"))?;

    let user_msg = serde_json::json!({
        "id": opp.id,
        "market": opp.market,
        "borrower": opp.borrower,
        "debtAsset": opp.debt_asset,
        "collateralAsset": opp.collateral_asset,
        "borrowUsd": opp.borrow_usd,
        "collateralUsd": opp.collateral_usd,
        "ltvProxy": opp.ltv_proxy,
        "lltv": opp.lltv,
        "distanceToLltv": opp.distance_to_lltv,
        "status": format!("{:?}", opp.status).to_lowercase(),
    })
    .to_string();

    let system = r#"You are a senior DeFi liquidation analyst operating on Morpho protocol.
Given a live indexed borrower candidate, produce a concise operator-briefing.
Return exactly this JSON object (no other keys):
{
  "opportunityId": "<copy from input id>",
  "verdict": "<one-sentence high-conviction assessment>",
  "narrative": "<2-3 sentences explaining the numbers and what they mean for execution>",
  "primaryRisk": "<the single biggest risk before executing>",
  "operatorAction": "<specific next action for the operator>"
}
Do not invent profit, gas, slippage, or health factor values that are not present in the input.
Be direct. Write as if briefing a senior quant under time pressure."#;

    ai.chat::<OpportunityExplanation>(system, &user_msg)
        .await
        .map_err(|e| e.to_string())
}

/// AI-powered explanation of a single borrower position.
#[tauri::command]
pub async fn ai_explain_position(
    market_unique_key: String,
    market_lltv: f64,
    user_address: String,
) -> Result<PositionReviewExplanation, String> {
    let config = AppConfig::from_env();
    let ai = openai_client(&config)?;
    let morpho = MorphoClient::new(&config);

    let positions = morpho
        .fetch_market_positions(&market_unique_key, market_lltv)
        .await
        .map_err(|e| e.to_string())?;

    let position = positions
        .iter()
        .find(|p| p.user_address.eq_ignore_ascii_case(&user_address))
        .ok_or_else(|| format!("no position found for user: {user_address}"))?;

    let user_msg = serde_json::json!({
        "userAddress": position.user_address,
        "marketUniqueKey": position.market_unique_key,
        "market": position.market_label,
        "borrowAssetsUsd": position.borrow_assets_usd,
        "collateralUsd": position.collateral_usd,
        "ltvProxy": position.ltv_proxy,
        "lltv": position.lltv,
        "distanceToLltv": position.distance_to_lltv,
        "status": format!("{:?}", position.status).to_lowercase(),
        "statusReason": position.status_reason,
    })
    .to_string();

    let system = r#"You are a DeFi borrower-risk analyst on Morpho protocol.
Given a borrower position snapshot, produce a clear operator summary.
Return exactly this JSON object (no other keys):
{
  "userAddress": "<copy from input>",
  "marketUniqueKey": "<copy from input>",
  "verdict": "<one-sentence assessment of this position's risk>",
  "narrative": "<2-3 sentences: what the numbers mean, how close they are to liquidation>",
  "primaryRisk": "<most important risk or data quality caveat>",
  "operatorAction": "<specific next step for the operator>"
}
Be precise. Speak in terms of dollars, percentages, and thresholds."#;

    ai.chat::<PositionReviewExplanation>(system, &user_msg)
        .await
        .map_err(|e| e.to_string())
}

/// AI ranks all borrower positions in a market by liquidation priority.
#[tauri::command]
pub async fn ai_rank_positions(
    market_unique_key: String,
    market_lltv: f64,
) -> Result<AiPositionRanking, String> {
    let config = AppConfig::from_env();
    let ai = openai_client(&config)?;
    let morpho = MorphoClient::new(&config);

    let positions = morpho
        .fetch_market_positions(&market_unique_key, market_lltv)
        .await
        .map_err(|e| e.to_string())?;

    let rows_json = positions_to_prompt_json(&positions);

    let user_msg = format!(
        "Market LLTV: {:.4}\nPositions (sorted by ltv_proxy desc):\n{rows_json}",
        market_lltv
    );

    let system = r#"You are a DeFi liquidation operator ranking borrower positions for review priority.
Rank 1 = most urgent attention needed.
Return exactly this JSON object (no other keys):
{
  "rows": [
    {
      "userAddress": "<address>",
      "rank": <integer, 1 = highest priority>,
      "reason": "<why this rank in one sentence>",
      "suggestedAction": "<what to do next>"
    }
  ],
  "summary": "<2-3 sentence assessment of overall risk exposure in this market>"
}
Rank by: proximity to LLTV (distanceToLltv), borrow size (borrowAssetsUsd), then status.
Include only positions that have borrow exposure."#;

    ai.chat::<AiPositionRanking>(system, &user_msg)
        .await
        .map_err(|e| e.to_string())
}

/// AI identifies which borrower rows require immediate escalation.
#[tauri::command]
pub async fn ai_suggest_escalations(
    market_unique_key: String,
    market_lltv: f64,
) -> Result<AiEscalationReport, String> {
    let config = AppConfig::from_env();
    let ai = openai_client(&config)?;
    let morpho = MorphoClient::new(&config);

    let positions = morpho
        .fetch_market_positions(&market_unique_key, market_lltv)
        .await
        .map_err(|e| e.to_string())?;

    let rows_json = positions_to_prompt_json(&positions);

    let user_msg = format!("Market LLTV: {:.4}\nPositions:\n{rows_json}", market_lltv);

    let system = r#"You are a DeFi liquidation operations lead reviewing borrower positions on Morpho.
Identify which positions require immediate escalation.
Return exactly this JSON object (no other keys):
{
  "escalate": [
    {
      "userAddress": "<address>",
      "urgency": "critical|high|medium",
      "reason": "<why this needs escalation in one sentence>",
      "action": "<specific action to take right now>"
    }
  ],
  "summary": "<2-3 sentences on the overall escalation situation>"
}
Escalate when: ltv_proxy is near or above lltv, large borrow exists, or collateral appears insufficient.
If nothing warrants escalation, return escalate: [] with an appropriate summary."#;

    ai.chat::<AiEscalationReport>(system, &user_msg)
        .await
        .map_err(|e| e.to_string())
}

/// AI scans all positions in a market for anomalies and unusual patterns.
#[tauri::command]
pub async fn ai_spot_anomalies(
    market_unique_key: String,
    market_lltv: f64,
) -> Result<AiAnomalyReport, String> {
    let config = AppConfig::from_env();
    let ai = openai_client(&config)?;
    let morpho = MorphoClient::new(&config);

    let positions = morpho
        .fetch_market_positions(&market_unique_key, market_lltv)
        .await
        .map_err(|e| e.to_string())?;

    let rows_json = positions_to_prompt_json(&positions);

    let user_msg = format!("Market LLTV: {:.4}\nPositions:\n{rows_json}", market_lltv);

    let system = r#"You are a DeFi risk analyst scanning a Morpho market for anomalies.
Look for: borrow with zero or missing collateral, ltv_proxy well above lltv, unusual concentration, outlier borrow sizes.
Return exactly this JSON object (no other keys):
{
  "anomalies": [
    {
      "userAddress": "<address>",
      "description": "<what is anomalous in one sentence>",
      "severity": "critical|high|medium|low"
    }
  ],
  "overallAssessment": "<2-3 sentence assessment of data quality and unusual patterns>"
}
If no anomalies found, return anomalies: [] with an appropriate overallAssessment."#;

    ai.chat::<AiAnomalyReport>(system, &user_msg)
        .await
        .map_err(|e| e.to_string())
}

/// AI generates a structured postmortem for a failed liquidation attempt.
#[tauri::command]
pub async fn ai_postmortem(attempt_summary: String) -> Result<AiPostmortem, String> {
    let config = AppConfig::from_env();
    let ai = openai_client(&config)?;

    let system = r#"You are a DeFi liquidation operations analyst writing postmortems for failed attempts.
Given a description of a failed attempt, return exactly this JSON object (no other keys):
{
  "whatHappened": "<factual summary of what failed>",
  "likelyCause": "<most probable root cause>",
  "mitigation": "<what could prevent this in future>",
  "retryRecommendation": "<whether and how to retry, including any conditions to wait for>"
}
Be precise and actionable. Write for a senior operator deciding next steps immediately."#;

    ai.chat::<AiPostmortem>(system, &attempt_summary)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn run_preflight(
    market_unique_key: String,
    user_address: String,
) -> Result<PreflightResult, String> {
    let config = AppConfig::from_env();

    // Fresh on-chain confirmation — ensures we have the latest block state.
    let confirmation_client = MorphoConfirmationClient::new(&config).map_err(|e| e.to_string())?;
    let confirmation = confirmation_client
        .confirm_position(&market_unique_key, &user_address)
        .await
        .map_err(|e| e.to_string())?;

    // Preflight evaluation (gas fetch may fail gracefully with a risk flag).
    let engine = PreflightEngine::new(&config).map_err(|e| e.to_string())?;
    Ok(engine.evaluate(&confirmation).await)
}
