use crate::config::{build_http_client, AppConfig};
use crate::domain::{
    BorrowerCollateralState, BorrowerDebtState, LiquidationEstimate, MorphoPositionConfirmation,
    OnchainMarketParams, OnchainMarketState, OraclePriceInput, TokenInfo,
};
use primitive_types::{U256, U512};
use reqwest::Client;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use thiserror::Error;

const MORPHO_ID_TO_MARKET_PARAMS: [u8; 4] = [0x2c, 0x3c, 0x91, 0x57];
const MORPHO_MARKET: [u8; 4] = [0x5c, 0x60, 0xe3, 0x9a];
const MORPHO_POSITION: [u8; 4] = [0x93, 0xc5, 0x20, 0x62];
const ORACLE_PRICE: [u8; 4] = [0xa0, 0x35, 0xb1, 0xfe];
const ERC20_DECIMALS: [u8; 4] = [0x31, 0x3c, 0xe5, 0x67];
const ERC20_SYMBOL: [u8; 4] = [0x95, 0xd8, 0x9b, 0x41];
const IRM_BORROW_RATE_VIEW: [u8; 4] = [0x8c, 0x00, 0xbf, 0x6b];

const VIRTUAL_SHARES: u64 = 1_000_000;
const VIRTUAL_ASSETS: u64 = 1;

#[derive(Debug, Error)]
pub enum MorphoConfirmError {
    #[error("MORPHO_RPC_URL is not set. Set MORPHO_RPC_URL, ETH_RPC_URL, or ETHEREUM_RPC_URL in .env and restart.")]
    MissingRpcUrl,

    #[error("invalid address `{0}`")]
    InvalidAddress(String),

    #[error("invalid bytes32 `{0}`")]
    InvalidBytes32(String),

    #[error("http error: {0}")]
    Http(#[from] reqwest::Error),

    #[error("rpc error: {0}")]
    Rpc(String),

    #[error("invalid rpc response: {0}")]
    InvalidResponse(String),

    #[error("math overflow while computing {0}")]
    MathOverflow(&'static str),
}

#[derive(Debug, Clone)]
pub struct MorphoConfirmationClient {
    http: Client,
    rpc_url: String,
    morpho: Address,
}

impl MorphoConfirmationClient {
    pub fn new(config: &AppConfig) -> Result<Self, MorphoConfirmError> {
        let rpc_url = config
            .morpho_rpc_url
            .clone()
            .ok_or(MorphoConfirmError::MissingRpcUrl)?;

        Ok(Self {
            http: build_http_client(),
            rpc_url,
            morpho: Address::parse(&config.morpho_contract_address)?,
        })
    }

    pub async fn confirm_position(
        &self,
        market_unique_key: &str,
        borrower: &str,
    ) -> Result<MorphoPositionConfirmation, MorphoConfirmError> {
        let market_id = Bytes32::parse(market_unique_key)?;
        let borrower = Address::parse(borrower)?;
        let block_number = self.block_number().await?;
        let block_tag = format!("0x{block_number:x}");
        let block_timestamp = self.block_timestamp(&block_tag).await?;

        let market_params = self.fetch_market_params(market_id, &block_tag).await?;
        let stored_market = self.fetch_market(market_id, &block_tag).await?;
        let position = self.fetch_position(market_id, borrower, &block_tag).await?;
        let oracle_price = self
            .fetch_oracle_price(market_params.oracle, &block_tag)
            .await?;
        let borrow_rate = self
            .fetch_borrow_rate(market_params, stored_market, &block_tag)
            .await?;

        let accrued_market =
            accrue_market(stored_market, borrow_rate, block_timestamp)?.unwrap_or(stored_market);

        let borrowed_assets = to_assets_up(
            position.borrow_shares,
            accrued_market.total_borrow_assets,
            accrued_market.total_borrow_shares,
        )?;

        let collateral_value = mul_div_down(
            position.collateral,
            oracle_price,
            oracle_price_scale(),
            "collateral value",
        )?;

        let max_borrow = w_mul_down(collateral_value, market_params.lltv, "max borrow")?;
        let liquidatable = borrowed_assets > max_borrow;
        let live_this_block =
            liquidatable && stored_market.last_update != 0 && !borrowed_assets.is_zero();

        let mut estimate = liquidation_estimate(
            position,
            accrued_market,
            market_params.lltv,
            oracle_price,
            liquidatable,
        )?;

        let loan_asset = self
            .fetch_token_info(market_params.loan_token, &block_tag)
            .await;
        let collateral_asset = self
            .fetch_token_info(market_params.collateral_token, &block_tag)
            .await;

        let exact_ltv = ratio_to_f64(
            mul_div_numerator(borrowed_assets, oracle_price_scale(), "ltv numerator")?,
            position
                .collateral
                .checked_mul(oracle_price)
                .ok_or(MorphoConfirmError::MathOverflow("ltv denominator"))?,
        );

        let loan_decimals = loan_asset.decimals;
        let collateral_decimals = collateral_asset.decimals;
        estimate.repay_assets = format_units(
            U256::from_dec_str(&estimate.repay_assets_raw).unwrap_or_else(|_| U256::zero()),
            loan_decimals,
        );
        estimate.seize_collateral_assets = format_units(
            U256::from_dec_str(&estimate.seize_collateral_assets_raw)
                .unwrap_or_else(|_| U256::zero()),
            collateral_decimals,
        );
        estimate.seize_value_loan_assets = format_units(
            U256::from_dec_str(&estimate.seize_value_loan_assets_raw)
                .unwrap_or_else(|_| U256::zero()),
            loan_decimals,
        );
        estimate.gross_profit_loan_assets = format_units(
            U256::from_dec_str(&estimate.gross_profit_loan_assets_raw)
                .unwrap_or_else(|_| U256::zero()),
            loan_decimals,
        );

        let operator_line = format!(
            "block {block_number}: exact LTV {}, LLTV {:.4}%, liquidatable: {}, preliminary profit {} {}",
            exact_ltv
                .map(|value| format!("{:.4}%", value * 100.0))
                .unwrap_or_else(|| "n/a".to_string()),
            wad_to_f64(market_params.lltv) * 100.0,
            if live_this_block { "yes" } else { "no" },
            format_optional_amount(estimate.gross_profit_loan_assets, loan_asset.symbol.as_deref()),
            loan_asset.symbol.as_deref().unwrap_or("loan asset")
        );

        println!("{operator_line}");

        Ok(MorphoPositionConfirmation {
            market_unique_key: market_unique_key.to_string(),
            borrower: borrower.to_hex(),
            morpho: self.morpho.to_hex(),
            block_number,
            block_timestamp,
            loan_asset,
            collateral_asset,
            market_params: OnchainMarketParams {
                loan_token: market_params.loan_token.to_hex(),
                collateral_token: market_params.collateral_token.to_hex(),
                oracle: market_params.oracle.to_hex(),
                irm: market_params.irm.to_hex(),
                lltv_raw: market_params.lltv.to_string(),
                lltv: wad_to_f64(market_params.lltv),
            },
            market_state: OnchainMarketState {
                total_supply_assets_raw: stored_market.total_supply_assets.to_string(),
                total_supply_shares_raw: stored_market.total_supply_shares.to_string(),
                total_borrow_assets_raw: stored_market.total_borrow_assets.to_string(),
                total_borrow_shares_raw: stored_market.total_borrow_shares.to_string(),
                expected_total_borrow_assets_raw: accrued_market.total_borrow_assets.to_string(),
                last_update: stored_market.last_update,
                fee_raw: stored_market.fee.to_string(),
                borrow_rate_raw: borrow_rate.map(|value| value.to_string()),
                elapsed_seconds: block_timestamp.saturating_sub(stored_market.last_update),
            },
            debt_state: BorrowerDebtState {
                borrow_shares_raw: position.borrow_shares.to_string(),
                borrow_assets_raw: borrowed_assets.to_string(),
                borrow_assets: format_units(borrowed_assets, loan_decimals),
            },
            collateral_state: BorrowerCollateralState {
                collateral_assets_raw: position.collateral.to_string(),
                collateral_assets: format_units(position.collateral, collateral_decimals),
                collateral_value_loan_assets_raw: collateral_value.to_string(),
                collateral_value_loan_assets: format_units(collateral_value, loan_decimals),
            },
            oracle_price_input: OraclePriceInput {
                oracle: market_params.oracle.to_hex(),
                price_raw: oracle_price.to_string(),
                price_scale_raw: oracle_price_scale().to_string(),
                collateral_unit_price_in_loan_token: unit_price(
                    oracle_price,
                    loan_decimals,
                    collateral_decimals,
                ),
            },
            exact_ltv,
            exact_lltv: wad_to_f64(market_params.lltv),
            liquidatable,
            liquidation_live_this_block: live_this_block,
            preliminary_seize_profit: estimate,
            operator_line,
        })
    }

    async fn fetch_market_params(
        &self,
        market_id: Bytes32,
        block_tag: &str,
    ) -> Result<MarketParams, MorphoConfirmError> {
        let mut calldata = MORPHO_ID_TO_MARKET_PARAMS.to_vec();
        calldata.extend_from_slice(&market_id.0);
        let words = self
            .eth_call_words(self.morpho, calldata, block_tag)
            .await?;

        if words.len() < 5 {
            return Err(MorphoConfirmError::InvalidResponse(
                "idToMarketParams returned fewer than 5 words".to_string(),
            ));
        }

        Ok(MarketParams {
            loan_token: Address::from_word(words[0]),
            collateral_token: Address::from_word(words[1]),
            oracle: Address::from_word(words[2]),
            irm: Address::from_word(words[3]),
            lltv: word_to_u256(words[4]),
        })
    }

    async fn fetch_market(
        &self,
        market_id: Bytes32,
        block_tag: &str,
    ) -> Result<Market, MorphoConfirmError> {
        let mut calldata = MORPHO_MARKET.to_vec();
        calldata.extend_from_slice(&market_id.0);
        let words = self
            .eth_call_words(self.morpho, calldata, block_tag)
            .await?;

        if words.len() < 6 {
            return Err(MorphoConfirmError::InvalidResponse(
                "market returned fewer than 6 words".to_string(),
            ));
        }

        Ok(Market {
            total_supply_assets: word_to_u256(words[0]),
            total_supply_shares: word_to_u256(words[1]),
            total_borrow_assets: word_to_u256(words[2]),
            total_borrow_shares: word_to_u256(words[3]),
            last_update: word_to_u256(words[4]).as_u64(),
            fee: word_to_u256(words[5]),
        })
    }

    async fn fetch_position(
        &self,
        market_id: Bytes32,
        borrower: Address,
        block_tag: &str,
    ) -> Result<Position, MorphoConfirmError> {
        let mut calldata = MORPHO_POSITION.to_vec();
        calldata.extend_from_slice(&market_id.0);
        calldata.extend_from_slice(&borrower.abi_word());
        let words = self
            .eth_call_words(self.morpho, calldata, block_tag)
            .await?;

        if words.len() < 3 {
            return Err(MorphoConfirmError::InvalidResponse(
                "position returned fewer than 3 words".to_string(),
            ));
        }

        Ok(Position {
            borrow_shares: word_to_u256(words[1]),
            collateral: word_to_u256(words[2]),
        })
    }

    async fn fetch_oracle_price(
        &self,
        oracle: Address,
        block_tag: &str,
    ) -> Result<U256, MorphoConfirmError> {
        let words = self
            .eth_call_words(oracle, ORACLE_PRICE.to_vec(), block_tag)
            .await?;

        words
            .first()
            .copied()
            .map(word_to_u256)
            .ok_or_else(|| MorphoConfirmError::InvalidResponse("oracle price missing".to_string()))
    }

    async fn fetch_borrow_rate(
        &self,
        market_params: MarketParams,
        market: Market,
        block_tag: &str,
    ) -> Result<Option<U256>, MorphoConfirmError> {
        if market_params.irm.is_zero() {
            return Ok(None);
        }

        let mut calldata = IRM_BORROW_RATE_VIEW.to_vec();
        calldata.extend_from_slice(&market_params.abi_words());
        calldata.extend_from_slice(&market.abi_words());

        let words = self
            .eth_call_words(market_params.irm, calldata, block_tag)
            .await?;

        Ok(words.first().copied().map(word_to_u256))
    }

    async fn fetch_token_info(&self, address: Address, block_tag: &str) -> TokenInfo {
        let decimals = self
            .eth_call_words(address, ERC20_DECIMALS.to_vec(), block_tag)
            .await
            .ok()
            .and_then(|words| words.first().copied())
            .map(word_to_u256)
            .and_then(|value| {
                if value <= U256::from(u8::MAX) {
                    Some(value.as_u32() as u8)
                } else {
                    None
                }
            });

        let symbol = self
            .eth_call_raw(address, ERC20_SYMBOL.to_vec(), block_tag)
            .await
            .ok()
            .and_then(|bytes| decode_symbol(&bytes));

        TokenInfo {
            address: address.to_hex(),
            symbol,
            decimals,
        }
    }

    async fn block_number(&self) -> Result<u64, MorphoConfirmError> {
        let number: String = self.rpc("eth_blockNumber", json!([])).await?;
        parse_hex_u64(&number)
    }

    async fn block_timestamp(&self, block_tag: &str) -> Result<u64, MorphoConfirmError> {
        let block: RpcBlock = self
            .rpc("eth_getBlockByNumber", json!([block_tag, false]))
            .await?;
        parse_hex_u64(&block.timestamp)
    }

    async fn eth_call_words(
        &self,
        to: Address,
        data: Vec<u8>,
        block_tag: &str,
    ) -> Result<Vec<[u8; 32]>, MorphoConfirmError> {
        let raw = self.eth_call_raw(to, data, block_tag).await?;
        decode_words(&raw)
    }

    async fn eth_call_raw(
        &self,
        to: Address,
        data: Vec<u8>,
        block_tag: &str,
    ) -> Result<Vec<u8>, MorphoConfirmError> {
        let result: String = self
            .rpc(
                "eth_call",
                json!([
                    {
                        "to": to.to_hex(),
                        "data": bytes_to_hex(&data),
                    },
                    block_tag
                ]),
            )
            .await?;

        hex_to_bytes(&result)
    }

    async fn rpc<T: for<'de> Deserialize<'de>>(
        &self,
        method: &str,
        params: Value,
    ) -> Result<T, MorphoConfirmError> {
        let response = self
            .http
            .post(&self.rpc_url)
            .json(&RpcRequest {
                jsonrpc: "2.0",
                id: 1,
                method,
                params,
            })
            .send()
            .await?
            .error_for_status()?;

        let envelope: RpcResponse<T> = response.json().await?;

        if let Some(error) = envelope.error {
            return Err(MorphoConfirmError::Rpc(format!(
                "{} ({})",
                error.message, error.code
            )));
        }

        envelope
            .result
            .ok_or_else(|| MorphoConfirmError::InvalidResponse("missing rpc result".to_string()))
    }
}

#[derive(Debug, Serialize)]
struct RpcRequest<'a> {
    jsonrpc: &'a str,
    id: u64,
    method: &'a str,
    params: Value,
}

#[derive(Debug, Deserialize)]
struct RpcResponse<T> {
    result: Option<T>,
    error: Option<RpcError>,
}

#[derive(Debug, Deserialize)]
struct RpcError {
    code: i64,
    message: String,
}

#[derive(Debug, Deserialize)]
struct RpcBlock {
    timestamp: String,
}

#[derive(Debug, Clone, Copy)]
struct Address([u8; 20]);

impl Address {
    fn parse(input: &str) -> Result<Self, MorphoConfirmError> {
        let bytes = hex_to_bytes(input)
            .map_err(|_| MorphoConfirmError::InvalidAddress(input.to_string()))?;

        if bytes.len() != 20 {
            return Err(MorphoConfirmError::InvalidAddress(input.to_string()));
        }

        let mut address = [0u8; 20];
        address.copy_from_slice(&bytes);
        Ok(Self(address))
    }

    fn from_word(word: [u8; 32]) -> Self {
        let mut address = [0u8; 20];
        address.copy_from_slice(&word[12..]);
        Self(address)
    }

    fn abi_word(self) -> [u8; 32] {
        let mut word = [0u8; 32];
        word[12..].copy_from_slice(&self.0);
        word
    }

    fn is_zero(self) -> bool {
        self.0 == [0u8; 20]
    }

    fn to_hex(self) -> String {
        bytes_to_hex(&self.0)
    }
}

#[derive(Debug, Clone, Copy)]
struct Bytes32([u8; 32]);

impl Bytes32 {
    fn parse(input: &str) -> Result<Self, MorphoConfirmError> {
        let bytes = hex_to_bytes(input)
            .map_err(|_| MorphoConfirmError::InvalidBytes32(input.to_string()))?;

        if bytes.len() != 32 {
            return Err(MorphoConfirmError::InvalidBytes32(input.to_string()));
        }

        let mut value = [0u8; 32];
        value.copy_from_slice(&bytes);
        Ok(Self(value))
    }
}

#[derive(Debug, Clone, Copy)]
struct MarketParams {
    loan_token: Address,
    collateral_token: Address,
    oracle: Address,
    irm: Address,
    lltv: U256,
}

impl MarketParams {
    fn abi_words(self) -> Vec<u8> {
        let mut out = Vec::with_capacity(5 * 32);
        out.extend_from_slice(&self.loan_token.abi_word());
        out.extend_from_slice(&self.collateral_token.abi_word());
        out.extend_from_slice(&self.oracle.abi_word());
        out.extend_from_slice(&self.irm.abi_word());
        out.extend_from_slice(&u256_word(self.lltv));
        out
    }
}

#[derive(Debug, Clone, Copy)]
struct Market {
    total_supply_assets: U256,
    total_supply_shares: U256,
    total_borrow_assets: U256,
    total_borrow_shares: U256,
    last_update: u64,
    fee: U256,
}

impl Market {
    fn abi_words(self) -> Vec<u8> {
        let mut out = Vec::with_capacity(6 * 32);
        out.extend_from_slice(&u256_word(self.total_supply_assets));
        out.extend_from_slice(&u256_word(self.total_supply_shares));
        out.extend_from_slice(&u256_word(self.total_borrow_assets));
        out.extend_from_slice(&u256_word(self.total_borrow_shares));
        out.extend_from_slice(&u256_word(U256::from(self.last_update)));
        out.extend_from_slice(&u256_word(self.fee));
        out
    }
}

#[derive(Debug, Clone, Copy)]
struct Position {
    borrow_shares: U256,
    collateral: U256,
}

fn accrue_market(
    market: Market,
    borrow_rate: Option<U256>,
    block_timestamp: u64,
) -> Result<Option<Market>, MorphoConfirmError> {
    let elapsed = block_timestamp.saturating_sub(market.last_update);

    if elapsed == 0 {
        return Ok(None);
    }

    let Some(rate) = borrow_rate else {
        return Ok(Some(Market {
            last_update: block_timestamp,
            ..market
        }));
    };

    let compounded = w_taylor_compounded(rate, elapsed)?;
    let interest = w_mul_down(market.total_borrow_assets, compounded, "borrow interest")?;
    let total_borrow_assets = market
        .total_borrow_assets
        .checked_add(interest)
        .ok_or(MorphoConfirmError::MathOverflow("total borrow assets"))?;

    Ok(Some(Market {
        total_borrow_assets,
        last_update: block_timestamp,
        ..market
    }))
}

fn liquidation_estimate(
    position: Position,
    market: Market,
    lltv: U256,
    oracle_price: U256,
    liquidatable: bool,
) -> Result<LiquidationEstimate, MorphoConfirmError> {
    let lif = liquidation_incentive_factor(lltv)?;

    if !liquidatable || position.borrow_shares.is_zero() || position.collateral.is_zero() {
        return Ok(LiquidationEstimate {
            liquidation_incentive_factor: wad_to_f64(lif),
            liquidation_incentive_factor_raw: lif.to_string(),
            repay_shares_raw: "0".to_string(),
            repay_assets_raw: "0".to_string(),
            repay_assets: None,
            seize_collateral_assets_raw: "0".to_string(),
            seize_collateral_assets: None,
            seize_value_loan_assets_raw: "0".to_string(),
            seize_value_loan_assets: None,
            gross_profit_loan_assets_raw: "0".to_string(),
            gross_profit_loan_assets: None,
            capped_by_collateral: false,
        });
    }

    let full_seize = to_assets_down(
        position.borrow_shares,
        market.total_borrow_assets,
        market.total_borrow_shares,
    )
    .and_then(|assets| w_mul_down(assets, lif, "full seize quoted"))
    .and_then(|quoted| {
        mul_div_down(
            quoted,
            oracle_price_scale(),
            oracle_price,
            "full seized collateral",
        )
    })?;

    let capped_by_collateral = full_seize > position.collateral;
    let (repay_shares, seize_assets) = if capped_by_collateral {
        let seized_quoted = mul_div_up(
            position.collateral,
            oracle_price,
            oracle_price_scale(),
            "capped seized quote",
        )?;
        let repay_assets_before_incentive = w_div_up(seized_quoted, lif, "capped repay assets")?;
        (
            to_shares_up(
                repay_assets_before_incentive,
                market.total_borrow_assets,
                market.total_borrow_shares,
            )?,
            position.collateral,
        )
    } else {
        (position.borrow_shares, full_seize)
    };

    let repay_assets = to_assets_up(
        repay_shares,
        market.total_borrow_assets,
        market.total_borrow_shares,
    )?;
    let seize_value = mul_div_down(
        seize_assets,
        oracle_price,
        oracle_price_scale(),
        "seized value",
    )?;
    let gross_profit = if seize_value > repay_assets {
        seize_value - repay_assets
    } else {
        U256::zero()
    };

    Ok(LiquidationEstimate {
        liquidation_incentive_factor: wad_to_f64(lif),
        liquidation_incentive_factor_raw: lif.to_string(),
        repay_shares_raw: repay_shares.to_string(),
        repay_assets_raw: repay_assets.to_string(),
        repay_assets: None,
        seize_collateral_assets_raw: seize_assets.to_string(),
        seize_collateral_assets: None,
        seize_value_loan_assets_raw: seize_value.to_string(),
        seize_value_loan_assets: None,
        gross_profit_loan_assets_raw: gross_profit.to_string(),
        gross_profit_loan_assets: None,
        capped_by_collateral,
    })
}

fn liquidation_incentive_factor(lltv: U256) -> Result<U256, MorphoConfirmError> {
    let denominator = wad()
        .checked_sub(w_mul_down(
            liquidation_cursor(),
            wad()
                .checked_sub(lltv)
                .ok_or(MorphoConfirmError::MathOverflow("liquidation denominator"))?,
            "liquidation cursor",
        )?)
        .ok_or(MorphoConfirmError::MathOverflow("liquidation denominator"))?;

    let incentive = w_div_down(wad(), denominator, "liquidation incentive factor")?;
    Ok(std::cmp::min(incentive, max_liquidation_incentive_factor()))
}

fn to_assets_down(
    shares: U256,
    total_assets: U256,
    total_shares: U256,
) -> Result<U256, MorphoConfirmError> {
    mul_div_down(
        shares,
        total_assets + U256::from(VIRTUAL_ASSETS),
        total_shares + U256::from(VIRTUAL_SHARES),
        "shares to assets down",
    )
}

fn to_assets_up(
    shares: U256,
    total_assets: U256,
    total_shares: U256,
) -> Result<U256, MorphoConfirmError> {
    mul_div_up(
        shares,
        total_assets + U256::from(VIRTUAL_ASSETS),
        total_shares + U256::from(VIRTUAL_SHARES),
        "shares to assets up",
    )
}

fn to_shares_up(
    assets: U256,
    total_assets: U256,
    total_shares: U256,
) -> Result<U256, MorphoConfirmError> {
    mul_div_up(
        assets,
        total_shares + U256::from(VIRTUAL_SHARES),
        total_assets + U256::from(VIRTUAL_ASSETS),
        "assets to shares up",
    )
}

fn w_mul_down(x: U256, y: U256, label: &'static str) -> Result<U256, MorphoConfirmError> {
    mul_div_down(x, y, wad(), label)
}

fn w_div_down(x: U256, y: U256, label: &'static str) -> Result<U256, MorphoConfirmError> {
    mul_div_down(x, wad(), y, label)
}

fn w_div_up(x: U256, y: U256, label: &'static str) -> Result<U256, MorphoConfirmError> {
    mul_div_up(x, wad(), y, label)
}

fn w_taylor_compounded(rate: U256, elapsed: u64) -> Result<U256, MorphoConfirmError> {
    let first = rate
        .checked_mul(U256::from(elapsed))
        .ok_or(MorphoConfirmError::MathOverflow("interest first term"))?;
    let second = mul_div_down(first, first, U256::from(2) * wad(), "interest second term")?;
    let third = mul_div_down(second, first, U256::from(3) * wad(), "interest third term")?;

    first
        .checked_add(second)
        .and_then(|sum| sum.checked_add(third))
        .ok_or(MorphoConfirmError::MathOverflow("interest compounded rate"))
}

fn mul_div_down(
    x: U256,
    y: U256,
    d: U256,
    label: &'static str,
) -> Result<U256, MorphoConfirmError> {
    if d.is_zero() {
        return Err(MorphoConfirmError::MathOverflow(label));
    }

    u512_to_u256(U512::from(x) * U512::from(y) / U512::from(d), label)
}

fn mul_div_up(x: U256, y: U256, d: U256, label: &'static str) -> Result<U256, MorphoConfirmError> {
    if d.is_zero() {
        return Err(MorphoConfirmError::MathOverflow(label));
    }

    let numerator = U512::from(x) * U512::from(y);
    let denominator = U512::from(d);
    let rounded = (numerator + denominator - U512::from(1u8)) / denominator;
    u512_to_u256(rounded, label)
}

fn mul_div_numerator(x: U256, y: U256, label: &'static str) -> Result<U256, MorphoConfirmError> {
    x.checked_mul(y)
        .ok_or(MorphoConfirmError::MathOverflow(label))
}

fn u512_to_u256(value: U512, label: &'static str) -> Result<U256, MorphoConfirmError> {
    let mut bytes = [0u8; 64];
    value.to_big_endian(&mut bytes);

    if bytes[..32].iter().any(|byte| *byte != 0) {
        return Err(MorphoConfirmError::MathOverflow(label));
    }

    Ok(U256::from_big_endian(&bytes[32..]))
}

fn decode_words(bytes: &[u8]) -> Result<Vec<[u8; 32]>, MorphoConfirmError> {
    if !bytes.len().is_multiple_of(32) {
        return Err(MorphoConfirmError::InvalidResponse(format!(
            "ABI payload is {} bytes, not a multiple of 32",
            bytes.len()
        )));
    }

    Ok(bytes
        .chunks_exact(32)
        .map(|chunk| {
            let mut word = [0u8; 32];
            word.copy_from_slice(chunk);
            word
        })
        .collect())
}

fn decode_symbol(bytes: &[u8]) -> Option<String> {
    if bytes.len() >= 64 {
        let offset = word_to_u256(bytes[0..32].try_into().ok()?);
        let len = word_to_u256(bytes[32..64].try_into().ok()?);

        if offset == U256::from(32) && len <= U256::from(128) {
            let len = len.as_usize();
            let start = 64;
            let end = start + len;
            return bytes.get(start..end).and_then(as_printable_string);
        }
    }

    if bytes.len() >= 32 {
        return as_printable_string(bytes[..32].split(|byte| *byte == 0).next()?);
    }

    None
}

fn as_printable_string(bytes: &[u8]) -> Option<String> {
    if bytes.is_empty() {
        return None;
    }

    let text = std::str::from_utf8(bytes).ok()?.trim().to_string();

    if text.chars().all(|ch| !ch.is_control()) {
        Some(text)
    } else {
        None
    }
}

fn word_to_u256(word: [u8; 32]) -> U256 {
    U256::from_big_endian(&word)
}

fn u256_word(value: U256) -> [u8; 32] {
    let mut word = [0u8; 32];
    value.to_big_endian(&mut word);
    word
}

fn hex_to_bytes(input: &str) -> Result<Vec<u8>, MorphoConfirmError> {
    let trimmed = input.strip_prefix("0x").unwrap_or(input);
    hex::decode(trimmed)
        .map_err(|error| MorphoConfirmError::InvalidResponse(format!("invalid hex: {error}")))
}

fn bytes_to_hex(bytes: &[u8]) -> String {
    format!("0x{}", hex::encode(bytes))
}

fn parse_hex_u64(input: &str) -> Result<u64, MorphoConfirmError> {
    u64::from_str_radix(input.strip_prefix("0x").unwrap_or(input), 16)
        .map_err(|error| MorphoConfirmError::InvalidResponse(error.to_string()))
}

fn oracle_price_scale() -> U256 {
    U256::from_dec_str("1000000000000000000000000000000000000").expect("valid scale")
}

fn wad() -> U256 {
    U256::from(1_000_000_000_000_000_000u64)
}

fn liquidation_cursor() -> U256 {
    U256::from(300_000_000_000_000_000u64)
}

fn max_liquidation_incentive_factor() -> U256 {
    U256::from(1_150_000_000_000_000_000u64)
}

fn u256_to_f64(value: U256) -> f64 {
    let mut bytes = [0u8; 32];
    value.to_big_endian(&mut bytes);
    bytes
        .iter()
        .fold(0.0, |acc, byte| (acc * 256.0) + f64::from(*byte))
}

fn ratio_to_f64(numerator: U256, denominator: U256) -> Option<f64> {
    if denominator.is_zero() {
        return None;
    }

    Some(u256_to_f64(numerator) / u256_to_f64(denominator))
}

fn wad_to_f64(value: U256) -> f64 {
    u256_to_f64(value) / 1e18
}

fn format_units(value: U256, decimals: Option<u8>) -> Option<f64> {
    decimals.map(|decimals| u256_to_f64(value) / 10f64.powi(i32::from(decimals)))
}

fn unit_price(
    oracle_price: U256,
    loan_decimals: Option<u8>,
    collateral_decimals: Option<u8>,
) -> Option<f64> {
    Some(
        u256_to_f64(oracle_price) * 10f64.powi(i32::from(collateral_decimals?))
            / 1e36
            / 10f64.powi(i32::from(loan_decimals?)),
    )
}

fn format_optional_amount(value: Option<f64>, _symbol: Option<&str>) -> String {
    value
        .map(|amount| format!("{amount:.6}"))
        .unwrap_or_else(|| "n/a".to_string())
}
