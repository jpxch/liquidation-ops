use crate::config::AppConfig;
use crate::domain::{
    AiAnomalyReport, AiEscalationReport, AiPositionRanking, AiPostmortem, DashboardSummary,
    MarketPositionSnapshot, MarketSnapshot, MorphoPositionConfirmation, Opportunity,
    OpportunityExplanation, OpportunityStatus, PositionReviewExplanation, PositionReviewStatus,
};
use crate::services::morpho::MorphoClient;
use crate::services::morpho_confirm::MorphoConfirmationClient;
use crate::services::openai::OpenAiClient;

fn mock_opportunities() -> Vec<Opportunity> {
    vec![
        Opportunity {
            id: "morpho-eth-usdc-001".into(),
            protocol: "Morpho".into(),
            chain: "Ethereum".into(),
            market: "wstETH / USDC".into(),
            borrower: "0x8a31...8f21".into(),
            debt_asset: "USDC".into(),
            collateral_asset: "wstETH".into(),
            health_factor: 0.94,
            estimated_gross_usd: 186.40,
            estimated_gas_usd: 31.25,
            estimated_slippage_usd: 12.80,
            estimated_net_usd: 142.35,
            confidence_score: 87,
            status: OpportunityStatus::Actionable,
            updated_at: "2026-04-19T10:00:00Z".into(),
        },
        Opportunity {
            id: "morpho-wbtc-usdt-002".into(),
            protocol: "Morpho".into(),
            chain: "Ethereum".into(),
            market: "WBTC / USDT".into(),
            borrower: "0xc291...12b4".into(),
            debt_asset: "USDT".into(),
            collateral_asset: "WBTC".into(),
            health_factor: 0.98,
            estimated_gross_usd: 73.15,
            estimated_gas_usd: 28.90,
            estimated_slippage_usd: 15.10,
            estimated_net_usd: 29.15,
            confidence_score: 63,
            status: OpportunityStatus::Watch,
            updated_at: "2026-04-19T10:00:00Z".into(),
        },
        Opportunity {
            id: "morpho-reth-dai-003".into(),
            protocol: "Morpho".into(),
            chain: "Ethereum".into(),
            market: "rETH / DAI".into(),
            borrower: "0x21fd...aa90".into(),
            debt_asset: "DAI".into(),
            collateral_asset: "rETH".into(),
            health_factor: 0.91,
            estimated_gross_usd: 98.70,
            estimated_gas_usd: 42.30,
            estimated_slippage_usd: 39.20,
            estimated_net_usd: 17.20,
            confidence_score: 41,
            status: OpportunityStatus::Risky,
            updated_at: "2026-04-19T10:00:00Z".into(),
        },
    ]
}

fn explain(opportunity: &Opportunity) -> OpportunityExplanation {
    let (verdict, operator_action) = match opportunity.status {
        OpportunityStatus::Actionable => (
            "High-conviction manual review candidate",
            "Resimulate immediately, then approve only if on-chain state still matches the snapshot.",
        ),
        OpportunityStatus::Watch => (
            "Borderline opportunity",
            "Keep it on the board and refresh before acting. The margin is positive but thin.",
        ),
        OpportunityStatus::Risky => (
            "Low-quality opportunity",
            "Do not execute yet. Wait for a better margin or a cleaner unwind path.",
        ),
    };

    let narrative = format!(
        "Health factor is {:.2}, estimated gross is ${:.2}, gas is ${:.2}, slippage buffer is ${:.2}, and projected net is ${:.2}. Confidence is {} out of 100. This candidate is being ranked mainly by remaining margin after execution costs.",
        opportunity.health_factor,
        opportunity.estimated_gross_usd,
        opportunity.estimated_gas_usd,
        opportunity.estimated_slippage_usd,
        opportunity.estimated_net_usd,
        opportunity.confidence_score
    );

    let primary_risk = if opportunity.estimated_net_usd < 25.0 {
        "Net margin is too thin and could disappear from gas movement or stale state.".to_string()
    } else if opportunity.health_factor > 0.95 {
        "The position is only slightly below threshold, so it may recover before execution."
            .to_string()
    } else {
        "Main risk is state drift between scan time and submission time.".to_string()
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
    let opportunities = mock_opportunities();

    let actionable_count = opportunities
        .iter()
        .filter(|item| matches!(item.status, OpportunityStatus::Actionable))
        .count();

    let total_estimated_net_usd = opportunities
        .iter()
        .map(|item| item.estimated_net_usd.max(0.0))
        .sum::<f64>();

    Ok(DashboardSummary {
        protocol: "Morpho".into(),
        chain: "Ethereum".into(),
        scan_status: "mock scanner + market feed + borrower review".into(),
        relay_status: "not connected".into(),
        candidate_count: opportunities.len(),
        actionable_count,
        total_estimated_net_usd,
    })
}

#[tauri::command]
pub async fn list_opportunities() -> Result<Vec<Opportunity>, String> {
    let mut opportunities = mock_opportunities();

    opportunities.sort_by(|a, b| {
        b.estimated_net_usd
            .partial_cmp(&a.estimated_net_usd)
            .unwrap_or(std::cmp::Ordering::Equal)
    });

    Ok(opportunities)
}

#[tauri::command]
pub async fn explain_opportunity(id: String) -> Result<OpportunityExplanation, String> {
    let opportunities = mock_opportunities();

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

// ── helpers ──────────────────────────────────────────────────────────────────

fn openai_client(config: &AppConfig) -> Result<OpenAiClient, String> {
    let key = config.openai_api_key.clone().ok_or_else(|| {
        "OPENAI_API_KEY is not set. Export it in your environment and restart the app.".to_string()
    })?;

    Ok(OpenAiClient::new(key, config.openai_model.clone()))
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

    let opportunities = mock_opportunities();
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
        "healthFactor": opp.health_factor,
        "estimatedGrossUsd": opp.estimated_gross_usd,
        "estimatedGasUsd": opp.estimated_gas_usd,
        "estimatedSlippageUsd": opp.estimated_slippage_usd,
        "estimatedNetUsd": opp.estimated_net_usd,
        "confidenceScore": opp.confidence_score,
        "status": format!("{:?}", opp.status).to_lowercase(),
    })
    .to_string();

    let system = r#"You are a senior DeFi liquidation analyst operating on Morpho protocol.
Given a liquidation candidate, produce a concise operator-briefing.
Return exactly this JSON object (no other keys):
{
  "opportunityId": "<copy from input id>",
  "verdict": "<one-sentence high-conviction assessment>",
  "narrative": "<2-3 sentences explaining the numbers and what they mean for execution>",
  "primaryRisk": "<the single biggest risk before executing>",
  "operatorAction": "<specific next action for the operator>"
}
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
