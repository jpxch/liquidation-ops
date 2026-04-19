use crate::config::AppConfig;
use crate::domain::{
    DashboardSummary, MarketPositionSnapshot, MarketSnapshot, Opportunity,
    OpportunityExplanation, OpportunityStatus, PositionReviewExplanation,
    PositionReviewStatus,
};
use crate::services::morpho::MorphoClient;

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
        "The position is only slightly below threshold, so it may recover before execution.".to_string()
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