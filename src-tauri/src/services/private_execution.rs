use crate::config::{build_http_client, AppConfig};
use crate::domain::{MorphoPositionConfirmation, PrivateExecutionAttempt, PrivateExecutionStatus};
use ethers_core::abi::{encode, Token};
use ethers_core::types::{
    transaction::eip2718::TypedTransaction, Address, Bytes, Eip1559TransactionRequest,
    NameOrAddress, Signature, H256, U256,
};
use ethers_core::utils::{id, keccak256};
use ethers_signers::{LocalWallet, Signer};
use reqwest::Client;
use serde::de::DeserializeOwned;
use serde::Deserialize;
use serde_json::{json, Value};
use thiserror::Error;

const WETH_SYMBOL: &str = "WETH";
const SUPPORTED_COLLATERAL_SYMBOLS: [&str; 3] = ["wstETH", "weETH", "rETH"];
const DEFAULT_PRIORITY_FEE_GWEI: u64 = 3;

#[derive(Debug, Error)]
pub enum PrivateExecutionError {
    #[error("MORPHO_RPC_URL is not set. Set MORPHO_RPC_URL, ETH_RPC_URL, or ETHEREUM_RPC_URL in .env and restart.")]
    MissingRpcUrl,

    #[error(
        "PHASE4_EXECUTOR_ADDRESS is not set. Set PHASE4_EXECUTOR_ADDRESS in .env and restart."
    )]
    MissingExecutorAddress,

    #[error("OPERATOR_PRIVATE_KEY is not set. Set OPERATOR_PRIVATE_KEY in .env and restart.")]
    MissingOperatorPrivateKey,

    #[error("invalid address `{0}`")]
    InvalidAddress(String),

    #[error("invalid private key")]
    InvalidPrivateKey,

    #[error(
        "unsupported route: loan asset must be WETH and collateral must be wstETH, weETH, or rETH"
    )]
    UnsupportedRoute,

    #[error("missing repay shares for liquidation execution")]
    MissingRepayShares,

    #[error("http error: {0}")]
    Http(#[from] reqwest::Error),

    #[error("rpc error: {0}")]
    Rpc(String),

    #[error("serde error: {0}")]
    Serde(#[from] serde_json::Error),
}

#[derive(Debug, Clone)]
pub struct PrivateExecutionClient {
    http: Client,
    rpc_url: String,
    flashbots_relay_url: String,
    chain_id: u64,
    operator_wallet: LocalWallet,
    auth_wallet: LocalWallet,
    executor_address: Address,
    private_tx_max_blocks: u64,
    priority_fee_gwei: u64,
    execution_min_profit_wei: Option<U256>,
}

impl PrivateExecutionClient {
    pub fn new(config: &AppConfig) -> Result<Self, PrivateExecutionError> {
        let rpc_url = config
            .morpho_rpc_url
            .clone()
            .ok_or(PrivateExecutionError::MissingRpcUrl)?;

        let executor_address = parse_address(
            config
                .phase4_executor_address
                .as_deref()
                .ok_or(PrivateExecutionError::MissingExecutorAddress)?,
        )?;

        let operator_wallet = parse_wallet(
            config
                .operator_private_key
                .as_deref()
                .ok_or(PrivateExecutionError::MissingOperatorPrivateKey)?,
            config.morpho_chain_id as u64,
        )?;

        let auth_wallet = parse_wallet(
            config
                .flashbots_auth_private_key
                .as_deref()
                .or(config.operator_private_key.as_deref())
                .ok_or(PrivateExecutionError::MissingOperatorPrivateKey)?,
            config.morpho_chain_id as u64,
        )?;

        let execution_min_profit_wei = config
            .execution_min_profit_wei
            .as_deref()
            .map(parse_u256_dec)
            .transpose()?;

        Ok(Self {
            http: build_http_client(),
            rpc_url,
            flashbots_relay_url: config.flashbots_relay_url.clone(),
            chain_id: config.morpho_chain_id as u64,
            operator_wallet,
            auth_wallet,
            executor_address,
            private_tx_max_blocks: config.private_tx_max_blocks.max(1),
            priority_fee_gwei: config
                .execution_priority_fee_gwei
                .max(DEFAULT_PRIORITY_FEE_GWEI),
            execution_min_profit_wei,
        })
    }

    pub async fn submit(
        &self,
        confirmation: &MorphoPositionConfirmation,
    ) -> Result<PrivateExecutionAttempt, PrivateExecutionError> {
        self.submit_with_attempt(confirmation, 1, None).await
    }

    pub async fn retry(
        &self,
        confirmation: &MorphoPositionConfirmation,
        previous_attempt_number: u32,
        previous_tx_hash: Option<&str>,
    ) -> Result<PrivateExecutionAttempt, PrivateExecutionError> {
        self.submit_with_attempt(
            confirmation,
            previous_attempt_number.saturating_add(1),
            previous_tx_hash.map(ToOwned::to_owned),
        )
        .await
    }

    async fn submit_with_attempt(
        &self,
        confirmation: &MorphoPositionConfirmation,
        attempt_number: u32,
        retry_of_tx_hash: Option<String>,
    ) -> Result<PrivateExecutionAttempt, PrivateExecutionError> {
        if !is_supported_route(confirmation) {
            return Err(PrivateExecutionError::UnsupportedRoute);
        }

        if !confirmation.liquidation_live_this_block {
            return Ok(self.simulation_failed_attempt(
                confirmation,
                attempt_number,
                retry_of_tx_hash.clone(),
                "Position is not live-liquidatable on the current block.".to_string(),
                current_block_number(
                    &self
                        .rpc_call::<HexQuantity>(&self.rpc_url, "eth_blockNumber", json!([]))
                        .await?,
                ),
            ));
        }

        let plan = ExecutionPlan::from_confirmation(confirmation, self.execution_min_profit_wei)?;
        let current_block = current_block_number(
            &self
                .rpc_call::<HexQuantity>(&self.rpc_url, "eth_blockNumber", json!([]))
                .await?,
        );

        let nonce = parse_hex_u256(
            self.rpc_call::<String>(
                &self.rpc_url,
                "eth_getTransactionCount",
                json!([format!("{:#x}", self.operator_wallet.address()), "latest"]),
            )
            .await?,
        )?;

        let latest_block = self
            .rpc_call::<RpcBlock>(
                &self.rpc_url,
                "eth_getBlockByNumber",
                json!(["latest", false]),
            )
            .await?;
        let base_fee_per_gas = parse_hex_u256(latest_block.base_fee_per_gas.unwrap_or_default())?;
        let max_priority_fee_per_gas = gwei_to_wei(bumped_priority_fee_gwei(
            self.priority_fee_gwei,
            attempt_number,
        ));
        let max_fee_per_gas = base_fee_per_gas
            .saturating_mul(U256::from(2u64))
            .saturating_add(max_priority_fee_per_gas);

        let calldata = build_execute_calldata(confirmation, &plan)?;
        let call_object = json!({
            "from": format!("{:#x}", self.operator_wallet.address()),
            "to": format!("{:#x}", self.executor_address),
            "data": format!("0x{}", hex::encode(calldata.as_ref())),
        });

        let gas_estimate = match self
            .rpc_call::<String>(
                &self.rpc_url,
                "eth_estimateGas",
                json!([call_object.clone()]),
            )
            .await
        {
            Ok(value) => parse_hex_u256(value)?,
            Err(error) => {
                return Ok(self.simulation_failed_attempt(
                    confirmation,
                    attempt_number,
                    retry_of_tx_hash.clone(),
                    error.to_string(),
                    current_block,
                ))
            }
        };

        if let Err(error) = self
            .rpc_call::<String>(&self.rpc_url, "eth_call", json!([call_object, "latest"]))
            .await
        {
            return Ok(self.simulation_failed_attempt(
                confirmation,
                attempt_number,
                retry_of_tx_hash.clone(),
                error.to_string(),
                current_block,
            ));
        }

        let gas_limit = gas_estimate
            .saturating_mul(U256::from(120u64))
            .checked_div(U256::from(100u64))
            .unwrap_or(gas_estimate);

        let tx = Eip1559TransactionRequest::new()
            .to(NameOrAddress::Address(self.executor_address))
            .from(self.operator_wallet.address())
            .data(calldata.clone())
            .chain_id(self.chain_id)
            .nonce(nonce)
            .gas(gas_limit)
            .max_fee_per_gas(max_fee_per_gas)
            .max_priority_fee_per_gas(max_priority_fee_per_gas);

        let typed_tx: TypedTransaction = tx.into();
        let signature = self.operator_wallet.sign_transaction(&typed_tx).await;
        let signature: Signature =
            signature.map_err(|_| PrivateExecutionError::InvalidPrivateKey)?;
        let raw_tx = typed_tx.rlp_signed(&signature);
        let tx_hash = H256::from(keccak256(raw_tx.as_ref()));
        let max_block_number = current_block + self.private_tx_max_blocks;

        let params = json!([{
            "tx": format!("0x{}", hex::encode(raw_tx.as_ref())),
            "maxBlockNumber": format!("0x{max_block_number:x}")
        }]);
        self.flashbots_request::<Value>("eth_sendPrivateTransaction", params)
            .await?;

        Ok(PrivateExecutionAttempt {
            market_unique_key: confirmation.market_unique_key.clone(),
            borrower: confirmation.borrower.clone(),
            route: route_label(confirmation),
            relay: self.flashbots_relay_url.clone(),
            executor: format!("{:#x}", self.executor_address),
            attempt_number,
            retry_of_tx_hash,
            status: PrivateExecutionStatus::Submitted,
            tx_hash: Some(format!("{:#x}", tx_hash)),
            max_block_number: Some(max_block_number),
            current_block_number: current_block,
            min_amount_out_raw: plan.min_amount_out.to_string(),
            min_profit_raw: plan.min_profit.to_string(),
            repay_shares_raw: plan.repay_shares.to_string(),
            gas_limit_raw: Some(gas_limit.to_string()),
            max_fee_per_gas_raw: Some(max_fee_per_gas.to_string()),
            max_priority_fee_per_gas_raw: Some(max_priority_fee_per_gas.to_string()),
            error: None,
            summary: format!(
                "Submitted private executor attempt #{attempt_number} to Flashbots relay targeting blocks up to {max_block_number}."
            ),
        })
    }

    pub async fn check_status(
        &self,
        tx_hash: &str,
        max_block_number: u64,
    ) -> Result<PrivateExecutionAttempt, PrivateExecutionError> {
        let tx_hash = parse_h256(tx_hash)?;
        let current_block = current_block_number(
            &self
                .rpc_call::<HexQuantity>(&self.rpc_url, "eth_blockNumber", json!([]))
                .await?,
        );

        let receipt = self
            .rpc_call::<Option<RpcReceipt>>(
                &self.rpc_url,
                "eth_getTransactionReceipt",
                json!([format!("{:#x}", tx_hash)]),
            )
            .await?;

        let (status, summary) = if let Some(receipt) = &receipt {
            match receipt.status.as_deref() {
                Some("0x1") | Some("0x01") => (
                    PrivateExecutionStatus::Landed,
                    format!(
                        "Private execution landed in block {}.",
                        current_block_number(&receipt.block_number)
                    ),
                ),
                Some("0x0") | Some("0x00") => (
                    PrivateExecutionStatus::Reverted,
                    format!(
                        "Execution transaction was included but reverted in block {}.",
                        current_block_number(&receipt.block_number)
                    ),
                ),
                _ => (
                    PrivateExecutionStatus::Pending,
                    "Private execution receipt is incomplete; still treating it as pending."
                        .to_string(),
                ),
            }
        } else if current_block > max_block_number {
            (
                PrivateExecutionStatus::Expired,
                format!(
                    "Private execution expired after block {max_block_number} without inclusion."
                ),
            )
        } else {
            (
                PrivateExecutionStatus::Pending,
                format!(
                    "Private execution is still pending; current block is {current_block}, expiry is {max_block_number}."
                ),
            )
        };

        Ok(PrivateExecutionAttempt {
            market_unique_key: String::new(),
            borrower: String::new(),
            route: "single Uniswap V3 direct pool into WETH".to_string(),
            relay: self.flashbots_relay_url.clone(),
            executor: format!("{:#x}", self.executor_address),
            attempt_number: 0,
            retry_of_tx_hash: None,
            status,
            tx_hash: Some(format!("{:#x}", tx_hash)),
            max_block_number: Some(max_block_number),
            current_block_number: current_block,
            min_amount_out_raw: "0".to_string(),
            min_profit_raw: "0".to_string(),
            repay_shares_raw: "0".to_string(),
            gas_limit_raw: receipt.as_ref().and_then(|item| item.gas_used.clone()),
            max_fee_per_gas_raw: None,
            max_priority_fee_per_gas_raw: None,
            error: None,
            summary,
        })
    }

    fn simulation_failed_attempt(
        &self,
        confirmation: &MorphoPositionConfirmation,
        attempt_number: u32,
        retry_of_tx_hash: Option<String>,
        error: String,
        current_block: u64,
    ) -> PrivateExecutionAttempt {
        PrivateExecutionAttempt {
            market_unique_key: confirmation.market_unique_key.clone(),
            borrower: confirmation.borrower.clone(),
            route: route_label(confirmation),
            relay: self.flashbots_relay_url.clone(),
            executor: format!("{:#x}", self.executor_address),
            attempt_number,
            retry_of_tx_hash,
            status: PrivateExecutionStatus::SimulationFailed,
            tx_hash: None,
            max_block_number: None,
            current_block_number: current_block,
            min_amount_out_raw: "0".to_string(),
            min_profit_raw: "0".to_string(),
            repay_shares_raw: confirmation
                .preliminary_seize_profit
                .repay_shares_raw
                .clone(),
            gas_limit_raw: None,
            max_fee_per_gas_raw: None,
            max_priority_fee_per_gas_raw: None,
            error: Some(error.clone()),
            summary: format!(
                "Simulation failed for private executor attempt #{attempt_number}; transaction was not privately submitted. {error}"
            ),
        }
    }

    async fn flashbots_request<T: DeserializeOwned>(
        &self,
        method: &str,
        params: Value,
    ) -> Result<T, PrivateExecutionError> {
        let body = json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": method,
            "params": params,
        });
        let request = body.to_string();
        let signature = flashbots_signature(&self.auth_wallet, &request).await?;

        let response = self
            .http
            .post(&self.flashbots_relay_url)
            .header("Content-Type", "application/json")
            .header("X-Flashbots-Signature", signature)
            .body(request)
            .send()
            .await?
            .error_for_status()?;

        let envelope: RpcEnvelope<T> = response.json().await?;
        envelope.into_result()
    }

    async fn rpc_call<T: DeserializeOwned>(
        &self,
        url: &str,
        method: &str,
        params: Value,
    ) -> Result<T, PrivateExecutionError> {
        let body = json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": method,
            "params": params,
        });

        let response = self
            .http
            .post(url)
            .json(&body)
            .send()
            .await?
            .error_for_status()?;

        let envelope: RpcEnvelope<T> = response.json().await?;
        envelope.into_result()
    }
}

#[derive(Debug)]
struct ExecutionPlan {
    min_amount_out: U256,
    min_profit: U256,
    repay_shares: U256,
}

impl ExecutionPlan {
    fn from_confirmation(
        confirmation: &MorphoPositionConfirmation,
        configured_min_profit: Option<U256>,
    ) -> Result<Self, PrivateExecutionError> {
        let repay_shares = parse_u256_dec(&confirmation.preliminary_seize_profit.repay_shares_raw)?;
        if repay_shares.is_zero() {
            return Err(PrivateExecutionError::MissingRepayShares);
        }

        let repay_assets = parse_u256_dec(&confirmation.preliminary_seize_profit.repay_assets_raw)?;
        let estimated_profit = parse_u256_dec(
            &confirmation
                .preliminary_seize_profit
                .gross_profit_loan_assets_raw,
        )?;

        let min_profit = configured_min_profit.unwrap_or_else(|| {
            if estimated_profit.is_zero() {
                U256::zero()
            } else {
                estimated_profit / U256::from(2u64)
            }
        });

        Ok(Self {
            min_amount_out: repay_assets.saturating_add(min_profit),
            min_profit,
            repay_shares,
        })
    }
}

#[derive(Debug, Deserialize)]
struct RpcEnvelope<T> {
    result: Option<T>,
    error: Option<RpcError>,
}

impl<T> RpcEnvelope<T> {
    fn into_result(self) -> Result<T, PrivateExecutionError> {
        if let Some(error) = self.error {
            return Err(PrivateExecutionError::Rpc(error.message));
        }

        self.result
            .ok_or_else(|| PrivateExecutionError::Rpc("missing result field".to_string()))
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

#[derive(Debug, Deserialize)]
struct RpcReceipt {
    #[serde(rename = "blockNumber")]
    block_number: HexQuantity,
    status: Option<String>,
    #[serde(rename = "gasUsed")]
    gas_used: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(transparent)]
struct HexQuantity(String);

fn is_supported_route(confirmation: &MorphoPositionConfirmation) -> bool {
    confirmation.loan_asset.symbol.as_deref() == Some(WETH_SYMBOL)
        && confirmation
            .collateral_asset
            .symbol
            .as_deref()
            .map(|symbol| SUPPORTED_COLLATERAL_SYMBOLS.contains(&symbol))
            .unwrap_or(false)
}

fn route_label(confirmation: &MorphoPositionConfirmation) -> String {
    format!(
        "{} -> WETH via single Uniswap V3 direct pool",
        confirmation
            .collateral_asset
            .symbol
            .as_deref()
            .unwrap_or("supported collateral")
    )
}

fn build_execute_calldata(
    confirmation: &MorphoPositionConfirmation,
    plan: &ExecutionPlan,
) -> Result<Bytes, PrivateExecutionError> {
    let selector = &id("execute(((address,address,address,address,uint256),address,uint256,uint256,uint256,uint256,uint256))")[..4];

    let market_params = Token::Tuple(vec![
        Token::Address(parse_address(&confirmation.market_params.loan_token)?),
        Token::Address(parse_address(&confirmation.market_params.collateral_token)?),
        Token::Address(parse_address(&confirmation.market_params.oracle)?),
        Token::Address(parse_address(&confirmation.market_params.irm)?),
        Token::Uint(parse_u256_dec(&confirmation.market_params.lltv_raw)?),
    ]);

    let execute_params = Token::Tuple(vec![
        market_params,
        Token::Address(parse_address(&confirmation.borrower)?),
        Token::Uint(U256::zero()),
        Token::Uint(plan.repay_shares),
        Token::Uint(plan.min_amount_out),
        Token::Uint(plan.min_profit),
        Token::Uint(U256::from(confirmation.block_timestamp + 120)),
    ]);

    let mut encoded = selector.to_vec();
    encoded.extend_from_slice(&encode(&[execute_params]));

    Ok(Bytes::from(encoded))
}

async fn flashbots_signature(
    auth_wallet: &LocalWallet,
    request: &str,
) -> Result<String, PrivateExecutionError> {
    let request_hash = keccak256(request.as_bytes());
    let signature = auth_wallet
        .sign_message(Bytes::from(request_hash.to_vec()))
        .await
        .map_err(|_| PrivateExecutionError::InvalidPrivateKey)?;

    Ok(format!("{:#x}:{}", auth_wallet.address(), signature))
}

fn parse_address(value: &str) -> Result<Address, PrivateExecutionError> {
    value
        .parse::<Address>()
        .map_err(|_| PrivateExecutionError::InvalidAddress(value.to_string()))
}

fn parse_wallet(value: &str, chain_id: u64) -> Result<LocalWallet, PrivateExecutionError> {
    let normalized = value.strip_prefix("0x").unwrap_or(value);
    let wallet = normalized
        .parse::<LocalWallet>()
        .map_err(|_| PrivateExecutionError::InvalidPrivateKey)?;
    Ok(wallet.with_chain_id(chain_id))
}

fn parse_h256(value: &str) -> Result<H256, PrivateExecutionError> {
    value
        .parse::<H256>()
        .map_err(|_| PrivateExecutionError::Rpc(format!("invalid tx hash `{value}`")))
}

fn parse_u256_dec(value: &str) -> Result<U256, PrivateExecutionError> {
    U256::from_dec_str(value)
        .map_err(|_| PrivateExecutionError::Rpc(format!("invalid decimal quantity `{value}`")))
}

fn parse_hex_u256(value: String) -> Result<U256, PrivateExecutionError> {
    U256::from_str_radix(value.trim_start_matches("0x"), 16)
        .map_err(|_| PrivateExecutionError::Rpc(format!("invalid hex quantity `{value}`")))
}

fn current_block_number(quantity: &HexQuantity) -> u64 {
    u64::from_str_radix(quantity.0.trim_start_matches("0x"), 16).unwrap_or_default()
}

fn gwei_to_wei(value: u64) -> U256 {
    U256::from(value) * U256::exp10(9)
}

fn bumped_priority_fee_gwei(base: u64, attempt_number: u32) -> u64 {
    base.saturating_add(u64::from(attempt_number.saturating_sub(1)) * 2)
}
