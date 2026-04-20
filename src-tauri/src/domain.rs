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

// ── On-chain confirmation types ─────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TokenInfo {
    pub address: String,
    pub symbol: Option<String>,
    pub decimals: Option<u8>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OnchainMarketParams {
    pub loan_token: String,
    pub collateral_token: String,
    pub oracle: String,
    pub irm: String,
    pub lltv_raw: String,
    pub lltv: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OnchainMarketState {
    pub total_supply_assets_raw: String,
    pub total_supply_shares_raw: String,
    pub total_borrow_assets_raw: String,
    pub total_borrow_shares_raw: String,
    pub expected_total_borrow_assets_raw: String,
    pub last_update: u64,
    pub fee_raw: String,
    pub borrow_rate_raw: Option<String>,
    pub elapsed_seconds: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BorrowerDebtState {
    pub borrow_shares_raw: String,
    pub borrow_assets_raw: String,
    pub borrow_assets: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BorrowerCollateralState {
    pub collateral_assets_raw: String,
    pub collateral_assets: Option<f64>,
    pub collateral_value_loan_assets_raw: String,
    pub collateral_value_loan_assets: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OraclePriceInput {
    pub oracle: String,
    pub price_raw: String,
    pub price_scale_raw: String,
    pub collateral_unit_price_in_loan_token: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LiquidationEstimate {
    pub liquidation_incentive_factor: f64,
    pub liquidation_incentive_factor_raw: String,
    pub repay_shares_raw: String,
    pub repay_assets_raw: String,
    pub repay_assets: Option<f64>,
    pub seize_collateral_assets_raw: String,
    pub seize_collateral_assets: Option<f64>,
    pub seize_value_loan_assets_raw: String,
    pub seize_value_loan_assets: Option<f64>,
    pub gross_profit_loan_assets_raw: String,
    pub gross_profit_loan_assets: Option<f64>,
    pub capped_by_collateral: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MorphoPositionConfirmation {
    pub market_unique_key: String,
    pub borrower: String,
    pub morpho: String,
    pub block_number: u64,
    pub block_timestamp: u64,
    pub loan_asset: TokenInfo,
    pub collateral_asset: TokenInfo,
    pub market_params: OnchainMarketParams,
    pub market_state: OnchainMarketState,
    pub debt_state: BorrowerDebtState,
    pub collateral_state: BorrowerCollateralState,
    pub oracle_price_input: OraclePriceInput,
    pub exact_ltv: Option<f64>,
    pub exact_lltv: f64,
    pub liquidatable: bool,
    pub liquidation_live_this_block: bool,
    pub preliminary_seize_profit: LiquidationEstimate,
    pub operator_line: String,
}

// ── AI analysis types ────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AiRankedPosition {
    pub user_address: String,
    /// 1 = highest priority.
    pub rank: u32,
    pub reason: String,
    pub suggested_action: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AiPositionRanking {
    pub rows: Vec<AiRankedPosition>,
    pub summary: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AiEscalationItem {
    pub user_address: String,
    /// "critical" | "high" | "medium"
    pub urgency: String,
    pub reason: String,
    pub action: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AiEscalationReport {
    pub escalate: Vec<AiEscalationItem>,
    pub summary: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AiAnomaly {
    pub user_address: String,
    pub description: String,
    /// "critical" | "high" | "medium" | "low"
    pub severity: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AiAnomalyReport {
    pub anomalies: Vec<AiAnomaly>,
    pub overall_assessment: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AiPostmortem {
    pub what_happened: String,
    pub likely_cause: String,
    pub mitigation: String,
    pub retry_recommendation: String,
}
