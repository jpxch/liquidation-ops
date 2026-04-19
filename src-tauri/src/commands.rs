use crate::config::AppConfig;
use crate::domain::{
    DashboardSummary, MarketSnapshot, Opportunity, OpportunityExplanation, OpportunityStatus,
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
        scan_status: "mock scanner + live market discovery".into(),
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
