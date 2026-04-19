use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum OpportunityStatus {
    Watch,
    Actionable,
    Risky,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Opportunity {
    pub id: String,
    pub protocol: String,
    pub chain: String,
    pub market: String,
    pub borrower: String,
    pub debt_asset: String,
    pub collateral_asset: String,
    pub health_factor: f64,
    pub estimated_gross_usd: f64,
    pub estimated_gas_usd: f64,
    pub estimated_slippage_usd: f64,
    pub estimated_net_usd: f64,
    pub confidence_score: u8,
    pub status: OpportunityStatus,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DashboardSummary {
    pub protocol: String,
    pub chain: String,
    pub scan_status: String,
    pub relay_status: String,
    pub candidate_count: usize,
    pub actionable_count: usize,
    pub total_estimated_net_usd: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OpportunityExplanation {
    pub opportunity_id: String,
    pub verdict: String,
    pub narrative: String,
    pub primary_risk: String,
    pub operator_action: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MarketSnapshot {
    pub unique_key: String,
    pub market: String,
    pub loan_asset_symbol: String,
    pub collateral_asset_symbol: String,
    pub borrow_assets_usd: f64,
    pub supply_assets_usd: f64,
    pub liquidity_assets_usd: f64,
    pub utilization: f64,
    pub lltv: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PositionReviewStatus {
    Observed,
    Watch,
    Review,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MarketPositionSnapshot {
    pub user_address: String,
    pub market_unique_key: String,
    pub market_label: String,
    pub supply_assets: f64,
    pub supply_assets_usd: f64,
    pub borrow_assets: f64,
    pub borrow_assets_usd: f64,
    pub collateral: f64,
    pub collateral_usd: f64,
    pub lltv: f64,
    pub ltv_proxy: f64,
    pub distance_to_lltv: f64,
    pub status: PositionReviewStatus,
    pub status_reason: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PositionReviewExplanation {
    pub user_address: String,
    pub market_unique_key: String,
    pub verdict: String,
    pub narrative: String,
    pub primary_risk: String,
    pub operator_action: String,
}