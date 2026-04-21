use crate::config::{build_http_client, AppConfig};
use crate::domain::{
    MorphoPositionConfirmation, PreflightConfidence, PreflightCostBreakdown, PreflightResult,
    PreflightRiskFlag,
};
use ethers_core::types::U256;
use reqwest::Client;
use serde::de::DeserializeOwned;
use serde::Deserialize;
use serde_json::{json, Value};
use thiserror::Error;

// ── Constants ────────────────────────────────────────────────────────────────

/// Conservative gas estimate for a Phase 4 Morpho liquidation (Morpho flashloan
/// + single-pool UniswapV3 swap). `eth_estimateGas` is not called here to keep
///   preflight lightweight; actual gas is measured during `submit_private_execution`.
const PHASE4_GAS_ESTIMATE: u64 = 420_000;

const WETH_SYMBOL: &str = "WETH";
const SUPPORTED_COLLATERAL_SYMBOLS: [&str; 3] = ["wstETH", "weETH", "rETH"];

/// Default slippage applied to the collateral→WETH Uniswap V3 swap (basis points).
const DEFAULT_SLIPPAGE_BPS: u64 = 50; // 0.5 %

/// Morpho protocol flash loan fee — currently 0 bps.
const MORPHO_FLASHLOAN_FEE_BPS: u64 = 0;

/// Minimum profitable borrow size expressed in gross profit wei (≈ 0.001 WETH).
/// Positions with tiny borrows often produce profits that don't cover gas variance.
const MIN_GROSS_PROFIT_WEI_FOR_SIZE_CHECK: u64 = 1_000_000_000_000_000; // 1e15

/// Market state older than this many seconds is flagged as stale.
const STALE_MARKET_THRESHOLD_SECS: u64 = 3_600;

// ── Error ────────────────────────────────────────────────────────────────────

#[derive(Debug, Error)]
pub enum PreflightError {
    #[error(
        "MORPHO_RPC_URL is not set. Set MORPHO_RPC_URL, ETH_RPC_URL, or ETHEREUM_RPC_URL in .env and restart."
    )]
    MissingRpcUrl,

    #[error("http error: {0}")]
    Http(#[from] reqwest::Error),

    #[error("rpc error: {0}")]
    Rpc(String),
}

// ── Engine ───────────────────────────────────────────────────────────────────

pub struct PreflightEngine {
    http: Client,
    rpc_url: String,
    priority_fee_gwei: u64,
    min_profit_wei: Option<U256>,
}

impl PreflightEngine {
    pub fn new(config: &AppConfig) -> Result<Self, PreflightError> {
        let rpc_url = config
            .morpho_rpc_url
            .clone()
            .ok_or(PreflightError::MissingRpcUrl)?;

        let min_profit_wei = config
            .execution_min_profit_wei
            .as_deref()
            .and_then(|s| U256::from_dec_str(s).ok());

        Ok(Self {
            http: build_http_client(),
            rpc_url,
            priority_fee_gwei: config.execution_priority_fee_gwei.max(1),
            min_profit_wei,
        })
    }

    /// Core evaluation. Accepts a freshly-fetched `MorphoPositionConfirmation`
    /// and returns a `PreflightResult` with all cost estimates, risk flags, and
    /// the binary `should_execute` decision.
    pub async fn evaluate(&self, confirmation: &MorphoPositionConfirmation) -> PreflightResult {
        let mut risk_flags: Vec<PreflightRiskFlag> = Vec::new();

        // ── 1. Route ────────────────────────────────────────────────────────
        if !is_supported_route(confirmation) {
            risk_flags.push(PreflightRiskFlag::UnsupportedRoute);
        }

        // ── 2. Eligibility ───────────────────────────────────────────────────
        if !confirmation.liquidatable {
            risk_flags.push(PreflightRiskFlag::PositionNotLiquidatable);
        }

        let borrow_assets_raw =
            U256::from_dec_str(&confirmation.debt_state.borrow_assets_raw).unwrap_or_default();
        if borrow_assets_raw.is_zero() {
            risk_flags.push(PreflightRiskFlag::ZeroDebtAmount);
        }

        // ── 3. Market state ──────────────────────────────────────────────────
        if confirmation.market_state.last_update == 0 {
            risk_flags.push(PreflightRiskFlag::MarketInactive);
        } else if confirmation.market_state.elapsed_seconds > STALE_MARKET_THRESHOLD_SECS {
            risk_flags.push(PreflightRiskFlag::StaleMarketState);
        }

        // ── 4. Data quality ──────────────────────────────────────────────────
        if confirmation.loan_asset.decimals.is_none()
            || confirmation.collateral_asset.decimals.is_none()
        {
            risk_flags.push(PreflightRiskFlag::MissingTokenDecimals);
        }

        if confirmation.preliminary_seize_profit.capped_by_collateral {
            risk_flags.push(PreflightRiskFlag::CollateralCapExceeded);
        }

        // ── 5. Gas cost ──────────────────────────────────────────────────────
        //
        // Loan asset = WETH (Phase 4). ETH and WETH are 1:1, so
        //   gas_cost_in_loan_assets = gas_cost_wei / 1e18
        //
        let (gas_price_wei, gas_price_fetch_failed) = match self.fetch_max_fee_per_gas().await {
            Ok(price) => (Some(price), false),
            Err(_) => {
                risk_flags.push(PreflightRiskFlag::GasPriceFetchFailed);
                (None, true)
            }
        };

        let gas_cost_wei =
            gas_price_wei.map(|price| price.saturating_mul(U256::from(PHASE4_GAS_ESTIMATE)));

        let gas_cost_loan_assets = gas_cost_wei.and_then(u256_to_f64_18dec);

        // ── 6. Gross profit (from Morpho seize estimate) ─────────────────────
        let gross_profit_raw_str = confirmation
            .preliminary_seize_profit
            .gross_profit_loan_assets_raw
            .clone();
        let gross_profit_raw = U256::from_dec_str(&gross_profit_raw_str).unwrap_or_default();
        let gross_profit = confirmation
            .preliminary_seize_profit
            .gross_profit_loan_assets;

        // Size sanity: if gross profit is tiny even before costs, flag it.
        if gross_profit_raw < U256::from(MIN_GROSS_PROFIT_WEI_FOR_SIZE_CHECK)
            && !gross_profit_raw.is_zero()
        {
            risk_flags.push(PreflightRiskFlag::CollateralCapExceeded);
        }

        // ── 7. Slippage cost ─────────────────────────────────────────────────
        //
        // Applied to `seize_value_loan_assets_raw` — the WETH-equivalent value
        // of the collateral that will be swapped via Uniswap V3.
        //
        let seize_value_raw = U256::from_dec_str(
            &confirmation
                .preliminary_seize_profit
                .seize_value_loan_assets_raw,
        )
        .unwrap_or_default();

        let slippage_bps = DEFAULT_SLIPPAGE_BPS;
        let slippage_cost_wei = seize_value_raw
            .saturating_mul(U256::from(slippage_bps))
            .checked_div(U256::from(10_000u64))
            .unwrap_or_default();
        let slippage_cost_loan_assets = u256_to_f64_18dec(slippage_cost_wei);

        // ── 8. Flash loan fee (Morpho = 0) ───────────────────────────────────
        let flashloan_fee_loan_assets: f64 = 0.0;

        // ── 9. Total cost + net profit ───────────────────────────────────────
        let total_cost_loan_assets = match (gas_cost_loan_assets, slippage_cost_loan_assets) {
            (Some(g), Some(s)) => Some(g + s + flashloan_fee_loan_assets),
            (Some(g), None) => Some(g + flashloan_fee_loan_assets),
            (None, Some(s)) => Some(s + flashloan_fee_loan_assets),
            (None, None) => None,
        };

        let net_profit_loan_assets = match (gross_profit, total_cost_loan_assets) {
            (Some(gp), Some(tc)) => Some(gp - tc),
            _ => None,
        };

        // Net profit in wei (for min-profit threshold comparison).
        let total_cost_wei = gas_cost_wei
            .unwrap_or_default()
            .saturating_add(slippage_cost_wei);
        let net_profit_wei_value = if gross_profit_raw > total_cost_wei {
            gross_profit_raw - total_cost_wei
        } else {
            U256::zero()
        };

        let min_profit_threshold_raw = self
            .min_profit_wei
            .as_ref()
            .map(|v| v.to_string())
            .unwrap_or_else(|| "0".to_string());

        let meets_min_profit = if gas_price_fetch_failed {
            // If gas price was unavailable compare gross profit against threshold
            // as the best-effort check.
            self.min_profit_wei
                .map(|threshold| gross_profit_raw >= threshold)
                .unwrap_or(true)
        } else {
            let threshold = self.min_profit_wei.unwrap_or_default();
            net_profit_wei_value >= threshold
        };

        if !meets_min_profit {
            risk_flags.push(PreflightRiskFlag::InsufficientNetProfit);
        }

        // ── 10. Classify blocking vs warning flags ───────────────────────────
        let blocking_flags: Vec<PreflightRiskFlag> = risk_flags
            .iter()
            .filter(|f| f.is_blocking())
            .cloned()
            .collect();

        let has_blocking = !blocking_flags.is_empty();
        let has_warnings = risk_flags.len() > blocking_flags.len();

        // ── 11. Confidence ───────────────────────────────────────────────────
        let profit_to_gas_ratio = match (net_profit_loan_assets, gas_cost_loan_assets) {
            (Some(np), Some(gc)) if gc > 0.0 => np / gc,
            _ => 0.0,
        };

        let confidence = if has_blocking {
            PreflightConfidence::Blocked
        } else if has_warnings || profit_to_gas_ratio < 2.0 {
            PreflightConfidence::Low
        } else if profit_to_gas_ratio < 3.0 {
            PreflightConfidence::Medium
        } else {
            PreflightConfidence::High
        };

        // ── 12. Should execute ───────────────────────────────────────────────
        let should_execute = !has_blocking
            && confirmation.liquidation_live_this_block
            && matches!(
                confidence,
                PreflightConfidence::Medium | PreflightConfidence::High
            );

        // ── 13. Decision reason ──────────────────────────────────────────────
        let decision_reason = build_decision_reason(
            &blocking_flags,
            &risk_flags,
            confirmation.liquidation_live_this_block,
            &confidence,
            net_profit_loan_assets,
            profit_to_gas_ratio,
        );

        let operator_line = format!(
            "preflight block {block}: liquidatable={liq}, gross={gross} WETH, \
             gas={gas} WETH ({gas_units}k units), slip={slip} WETH ({slip_bps} bps), \
             net={net} WETH, flags=[{flags}], confidence={conf}, should_execute={exec}",
            block = confirmation.block_number,
            liq = confirmation.liquidatable,
            gross = fmt_opt(gross_profit),
            gas = fmt_opt(gas_cost_loan_assets),
            gas_units = PHASE4_GAS_ESTIMATE / 1_000,
            slip = fmt_opt(slippage_cost_loan_assets),
            slip_bps = slippage_bps,
            net = fmt_opt(net_profit_loan_assets),
            flags = risk_flags
                .iter()
                .map(|f| f.label())
                .collect::<Vec<_>>()
                .join(", "),
            conf = match &confidence {
                PreflightConfidence::High => "high",
                PreflightConfidence::Medium => "medium",
                PreflightConfidence::Low => "low",
                PreflightConfidence::Blocked => "blocked",
            },
            exec = should_execute,
        );

        println!("{operator_line}");

        PreflightResult {
            market_unique_key: confirmation.market_unique_key.clone(),
            borrower: confirmation.borrower.clone(),
            block_number: confirmation.block_number,
            liquidatable: confirmation.liquidatable,
            exact_ltv: confirmation.exact_ltv,
            exact_lltv: confirmation.exact_lltv,
            gross_profit_loan_assets: gross_profit,
            gross_profit_loan_assets_raw: gross_profit_raw_str,
            costs: PreflightCostBreakdown {
                estimated_gas_units: PHASE4_GAS_ESTIMATE,
                gas_price_wei: gas_price_wei.map(|v| v.to_string()),
                gas_cost_wei: gas_cost_wei.map(|v| v.to_string()),
                gas_cost_loan_assets,
                flashloan_fee_bps: MORPHO_FLASHLOAN_FEE_BPS,
                flashloan_fee_loan_assets,
                slippage_bps,
                slippage_cost_loan_assets,
                total_cost_loan_assets,
            },
            net_profit_loan_assets,
            net_profit_wei: Some(net_profit_wei_value.to_string()),
            min_profit_threshold_raw,
            meets_min_profit,
            risk_flags,
            blocking_flags,
            confidence,
            should_execute,
            decision_reason,
            loan_asset_symbol: confirmation.loan_asset.symbol.clone(),
            collateral_asset_symbol: confirmation.collateral_asset.symbol.clone(),
            operator_line,
        }
    }

    // ── Internal RPC helpers ─────────────────────────────────────────────────

    /// Returns the effective max fee per gas: `2 × base_fee + priority_fee`.
    /// This matches the formula used in `private_execution.rs`.
    async fn fetch_max_fee_per_gas(&self) -> Result<U256, PreflightError> {
        let block = self
            .rpc_call::<RpcBlock>("eth_getBlockByNumber", json!(["latest", false]))
            .await?;

        let base_fee = block
            .base_fee_per_gas
            .as_deref()
            .map(parse_hex_u256)
            .transpose()?
            .unwrap_or_default();

        let priority_fee = gwei_to_wei(self.priority_fee_gwei);

        Ok(base_fee
            .saturating_mul(U256::from(2u64))
            .saturating_add(priority_fee))
    }

    async fn rpc_call<T: DeserializeOwned>(
        &self,
        method: &str,
        params: Value,
    ) -> Result<T, PreflightError> {
        let body = json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": method,
            "params": params,
        });

        let response = self
            .http
            .post(&self.rpc_url)
            .json(&body)
            .send()
            .await?
            .error_for_status()?;

        let envelope: RpcEnvelope<T> = response.json().await?;
        envelope.into_result()
    }
}

// ── Helper: route check ──────────────────────────────────────────────────────

fn is_supported_route(confirmation: &MorphoPositionConfirmation) -> bool {
    confirmation.loan_asset.symbol.as_deref() == Some(WETH_SYMBOL)
        && confirmation
            .collateral_asset
            .symbol
            .as_deref()
            .map(|s| SUPPORTED_COLLATERAL_SYMBOLS.contains(&s))
            .unwrap_or(false)
}

// ── Helper: decision reason ──────────────────────────────────────────────────

fn build_decision_reason(
    blocking_flags: &[PreflightRiskFlag],
    all_flags: &[PreflightRiskFlag],
    live_this_block: bool,
    confidence: &PreflightConfidence,
    net_profit: Option<f64>,
    profit_to_gas: f64,
) -> String {
    if !blocking_flags.is_empty() {
        let labels = blocking_flags
            .iter()
            .map(|f| f.label())
            .collect::<Vec<_>>()
            .join("; ");
        return format!("Blocked — {labels}.");
    }

    if !live_this_block {
        return "Position is not yet liquidatable on the current block. Hold and re-run preflight \
                when LTV crosses LLTV."
            .to_string();
    }

    let warning_labels: Vec<&str> = all_flags
        .iter()
        .filter(|f| !f.is_blocking())
        .map(|f| f.label())
        .collect();

    match confidence {
        PreflightConfidence::High => format!(
            "Go — net profit ~{} WETH, {:.1}× gas cover, no blocking flags.",
            net_profit
                .map(|v| format!("{:.5}", v))
                .unwrap_or_else(|| "n/a".to_string()),
            profit_to_gas,
        ),
        PreflightConfidence::Medium => format!(
            "Go (medium confidence) — net profit ~{} WETH, {:.1}× gas cover. {}",
            net_profit
                .map(|v| format!("{:.5}", v))
                .unwrap_or_else(|| "n/a".to_string()),
            profit_to_gas,
            if warning_labels.is_empty() {
                "Proceed with caution.".to_string()
            } else {
                format!("Warnings: {}.", warning_labels.join("; "))
            }
        ),
        PreflightConfidence::Low => {
            if warning_labels.is_empty() {
                format!(
                    "Hold — net profit margin is thin ({:.1}× gas cover). Consider waiting for a \
                     better entry.",
                    profit_to_gas
                )
            } else {
                format!(
                    "Hold — low confidence. Warnings: {}.",
                    warning_labels.join("; ")
                )
            }
        }
        PreflightConfidence::Blocked => "Blocked.".to_string(),
    }
}

// ── RPC types ────────────────────────────────────────────────────────────────

#[derive(Debug, Deserialize)]
struct RpcEnvelope<T> {
    result: Option<T>,
    error: Option<RpcError>,
}

impl<T> RpcEnvelope<T> {
    fn into_result(self) -> Result<T, PreflightError> {
        if let Some(e) = self.error {
            return Err(PreflightError::Rpc(e.message));
        }
        self.result
            .ok_or_else(|| PreflightError::Rpc("missing result field".to_string()))
    }
}

#[derive(Debug, Deserialize)]
struct RpcError {
    message: String,
}

#[derive(Debug, Deserialize)]
struct RpcBlock {
    #[serde(rename = "baseFeePerGas")]
    base_fee_per_gas: Option<String>,
}

// ── Math helpers ─────────────────────────────────────────────────────────────

/// Parses a `0x`-prefixed hex string into a `U256`.
fn parse_hex_u256(value: &str) -> Result<U256, PreflightError> {
    U256::from_str_radix(value.trim_start_matches("0x"), 16)
        .map_err(|_| PreflightError::Rpc(format!("invalid hex quantity `{value}`")))
}

/// Converts gwei to wei.
fn gwei_to_wei(gwei: u64) -> U256 {
    U256::from(gwei).saturating_mul(U256::from(1_000_000_000u64))
}

/// Converts a raw 18-decimal U256 amount to f64.
/// Splits at the 10^18 boundary to avoid floating-point overflow.
fn u256_to_f64_18dec(v: U256) -> Option<f64> {
    let divisor = U256::from(10u64).pow(U256::from(18u64));
    let whole = (v / divisor).low_u128() as f64;
    let frac = (v % divisor).low_u128() as f64 / 1e18_f64;
    Some(whole + frac)
}

/// Formats an optional f64 to 6 decimal places, or "n/a".
fn fmt_opt(v: Option<f64>) -> String {
    v.map(|x| format!("{:.6}", x))
        .unwrap_or_else(|| "n/a".to_string())
}
