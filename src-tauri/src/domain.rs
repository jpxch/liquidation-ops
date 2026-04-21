use serde::{Deserialize, Serialize};

/// Emitted as a Tauri event (`liquidation-alert`) by the background scanner
/// whenever a position is confirmed liquidatable on the current block.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LiquidationAlertPayload {
    pub market_unique_key: String,
    pub market_label: String,
    pub borrower: String,
    pub borrow_usd: f64,
    pub exact_ltv: Option<f64>,
    pub exact_lltv: f64,
    pub gross_profit_loan_assets: Option<f64>,
    pub loan_asset_symbol: Option<String>,
    pub block_number: u64,
    pub scanned_markets: usize,
    pub confirmed_positions: usize,
}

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
    pub borrow_usd: f64,
    pub collateral_usd: f64,
    pub ltv_proxy: f64,
    pub lltv: f64,
    pub distance_to_lltv: f64,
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
    pub total_borrow_usd: f64,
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
pub struct AssistantStatus {
    pub enabled: bool,
    pub model: Option<String>,
    pub summary: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OperatorWalletStatus {
    pub address: Option<String>,
    pub balance_eth: Option<f64>,
    pub executor_address: Option<String>,
    pub summary: String,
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

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MorphoLiquidationCandidate {
    pub market: MarketSnapshot,
    pub position: MarketPositionSnapshot,
    pub confirmation: MorphoPositionConfirmation,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MorphoLiquidationCandidateSearchResult {
    pub found: Option<MorphoLiquidationCandidate>,
    pub closest: Option<MorphoLiquidationCandidate>,
    pub scanned_markets: usize,
    pub scanned_positions: usize,
    pub confirmed_positions: usize,
    pub errors: Vec<String>,
    pub summary: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PrivateExecutionStatus {
    SimulationFailed,
    Submitted,
    Pending,
    Landed,
    Expired,
    Reverted,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PrivateExecutionAttempt {
    pub market_unique_key: String,
    pub borrower: String,
    pub route: String,
    pub relay: String,
    pub executor: String,
    pub attempt_number: u32,
    pub retry_of_tx_hash: Option<String>,
    pub status: PrivateExecutionStatus,
    pub tx_hash: Option<String>,
    pub max_block_number: Option<u64>,
    pub current_block_number: u64,
    pub min_amount_out_raw: String,
    pub min_profit_raw: String,
    pub repay_shares_raw: String,
    pub gas_limit_raw: Option<String>,
    pub max_fee_per_gas_raw: Option<String>,
    pub max_priority_fee_per_gas_raw: Option<String>,
    pub error: Option<String>,
    pub summary: String,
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

// ── Preflight types ──────────────────────────────────────────────────────────

/// Risk flags produced by the preflight engine.
/// Variants that are "blocking" prevent `should_execute` from being true.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum PreflightRiskFlag {
    /// Exact on-chain state shows position is not yet liquidatable.
    PositionNotLiquidatable,
    /// Loan or collateral asset is outside the Phase 4 route (WETH / wstETH-weETH-rETH).
    UnsupportedRoute,
    /// Net profit after costs is below the configured minimum.
    InsufficientNetProfit,
    /// Borrower has zero debt — confirmation is stale or the position was closed.
    ZeroDebtAmount,
    /// Market `lastUpdate` is 0; the market has never been touched on-chain.
    MarketInactive,
    /// Gas price RPC call failed; gas cost estimate is unavailable.
    GasPriceFetchFailed,
    /// Seize estimate was capped by available collateral — profit may be lower than expected.
    CollateralCapExceeded,
    /// Token symbol or decimals are missing; profit figures are estimated.
    MissingTokenDecimals,
    /// Market state has not been updated in over an hour; oracle may be stale.
    StaleMarketState,
}

impl PreflightRiskFlag {
    /// Returns `true` if this flag blocks execution entirely.
    pub fn is_blocking(&self) -> bool {
        matches!(
            self,
            Self::PositionNotLiquidatable
                | Self::UnsupportedRoute
                | Self::InsufficientNetProfit
                | Self::ZeroDebtAmount
                | Self::MarketInactive
        )
    }

    pub fn label(&self) -> &'static str {
        match self {
            Self::PositionNotLiquidatable => "position not liquidatable",
            Self::UnsupportedRoute => "unsupported route",
            Self::InsufficientNetProfit => "insufficient net profit",
            Self::ZeroDebtAmount => "zero debt amount",
            Self::MarketInactive => "market inactive",
            Self::GasPriceFetchFailed => "gas price unavailable",
            Self::CollateralCapExceeded => "collateral cap exceeded",
            Self::MissingTokenDecimals => "missing token decimals",
            Self::StaleMarketState => "stale market state",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PreflightConfidence {
    /// No blocking flags, no warnings, net profit ≥ 3× gas cost.
    High,
    /// No blocking flags, no warnings, net profit < 3× gas cost.
    Medium,
    /// No blocking flags but one or more warnings raised, or profit margin is thin.
    Low,
    /// At least one blocking flag — execution must not proceed.
    Blocked,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PreflightCostBreakdown {
    /// Conservative gas unit estimate for Phase 4 liquidation.
    pub estimated_gas_units: u64,
    /// Max fee per gas used for cost estimation (wei, decimal string).
    pub gas_price_wei: Option<String>,
    /// Total gas cost in wei (gas_units × gas_price_wei, decimal string).
    pub gas_cost_wei: Option<String>,
    /// Gas cost expressed in loan-token units (WETH, float).
    pub gas_cost_loan_assets: Option<f64>,
    /// Morpho flash loan fee in basis points — always 0.
    pub flashloan_fee_bps: u64,
    /// Morpho flash loan fee in loan-token units — always 0.0.
    pub flashloan_fee_loan_assets: f64,
    /// Slippage applied to the collateral→WETH Uniswap V3 swap (bps).
    pub slippage_bps: u64,
    /// Estimated slippage cost in loan-token units.
    pub slippage_cost_loan_assets: Option<f64>,
    /// Sum of all costs in loan-token units.
    pub total_cost_loan_assets: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PreflightResult {
    pub market_unique_key: String,
    pub borrower: String,
    pub block_number: u64,

    // ── Eligibility ────────────────────────────────────────────────────────
    pub liquidatable: bool,
    pub exact_ltv: Option<f64>,
    pub exact_lltv: f64,

    // ── Revenue ────────────────────────────────────────────────────────────
    /// Gross profit from the Morpho seize estimate, in loan-token units (WETH).
    pub gross_profit_loan_assets: Option<f64>,
    pub gross_profit_loan_assets_raw: String,

    // ── Costs ──────────────────────────────────────────────────────────────
    pub costs: PreflightCostBreakdown,

    // ── Net profit ─────────────────────────────────────────────────────────
    pub net_profit_loan_assets: Option<f64>,
    /// Net profit in wei (decimal string) for on-chain min-profit comparison.
    pub net_profit_wei: Option<String>,
    /// Configured `EXECUTION_MIN_PROFIT_WEI` (decimal string).
    pub min_profit_threshold_raw: String,
    pub meets_min_profit: bool,

    // ── Risk flags ─────────────────────────────────────────────────────────
    pub risk_flags: Vec<PreflightRiskFlag>,
    pub blocking_flags: Vec<PreflightRiskFlag>,

    // ── Decision ───────────────────────────────────────────────────────────
    pub confidence: PreflightConfidence,
    pub should_execute: bool,
    pub decision_reason: String,

    pub loan_asset_symbol: Option<String>,
    pub collateral_asset_symbol: Option<String>,
    pub operator_line: String,
}
