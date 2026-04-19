use crate::config::AppConfig;
use crate::domain::MarketSnapshot;
use reqwest::Client;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use thiserror::Error;

const GET_MARKETS_QUERY: &str = r#"
query GetMarkets($first: Int!, $chainIds: [Int!]) {
  markets(
    first: $first
    orderBy: SupplyAssetsUsd
    orderDirection: Desc
    where: { listed: true, chainId_in: $chainIds }
  ) {
    items {
      uniqueKey
      loanAsset {
        symbol
      }
      collateralAsset {
        symbol
      }
      state {
        borrowAssetsUsd
        supplyAssetsUsd
        liquidityAssetsUsd
        utilization
      }
    }
  }
}
"#;

#[derive(Debug, Error)]
pub enum MorphoError {
    #[error("http error: {0}")]
    Http(#[from] reqwest::Error),

    #[error("graphql error: {0}")]
    GraphQl(String),

    #[error("invalid response: {0}")]
    InvalidResponse(String),
}

#[derive(Debug, Clone)]
pub struct MorphoClient {
    http: Client,
    endpoint: String,
    chain_id: i32,
    page_size: i32,
}

impl MorphoClient {
    pub fn new(config: &AppConfig) -> Self {
        Self {
            http: Client::new(),
            endpoint: config.morpho_api_url.clone(),
            chain_id: config.morpho_chain_id,
            page_size: config.morpho_markets_page_size,
        }
    }

    pub async fn fetch_listed_markets(&self) -> Result<Vec<MarketSnapshot>, MorphoError> {
        let payload = GraphQlRequest {
            query: GET_MARKETS_QUERY,
            variables: GetMarketsVariables {
                first: self.page_size,
                chain_ids: vec![self.chain_id],
            },
        };

        let response = self
            .http
            .post(&self.endpoint)
            .json(&payload)
            .send()
            .await?
            .error_for_status()?;

        let envelope: GraphQlEnvelope<GetMarketsData> = response.json().await?;

        if let Some(errors) = envelope.errors {
            let joined = errors
                .into_iter()
                .map(|item| item.message)
                .collect::<Vec<_>>()
                .join(" | ");

            return Err(MorphoError::GraphQl(joined));
        }

        let data = envelope
            .data
            .ok_or_else(|| MorphoError::InvalidResponse("missing data field".to_string()))?;

        let snapshots = data
            .markets
            .items
            .into_iter()
            .map(|item| MarketSnapshot {
                unique_key: item.unique_key,
                market: format!(
                    "{} / {}",
                    item.collateral_asset.symbol, item.loan_asset.symbol
                ),
                loan_asset_symbol: item.loan_asset.symbol,
                collateral_asset_symbol: item.collateral_asset.symbol,
                borrow_assets_usd: parse_number(&item.state.borrow_assets_usd),
                supply_assets_usd: parse_number(&item.state.supply_assets_usd),
                liquidity_assets_usd: parse_number(&item.state.liquidity_assets_usd),
                utilization: parse_number(&item.state.utilization),
            })
            .collect();

        Ok(snapshots)
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct GraphQlRequest<'a, T> {
    query: &'a str,
    variables: T,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct GetMarketsVariables {
    first: i32,
    chain_ids: Vec<i32>,
}

#[derive(Debug, Deserialize)]
struct GraphQlEnvelope<T> {
    data: Option<T>,
    errors: Option<Vec<GraphQlError>>,
}

#[derive(Debug, Deserialize)]
struct GraphQlError {
    message: String,
}

#[derive(Debug, Deserialize)]
struct GetMarketsData {
    markets: MarketsConnection,
}

#[derive(Debug, Deserialize)]
struct MarketsConnection {
    items: Vec<MarketItem>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct MarketItem {
    unique_key: String,
    loan_asset: AssetRef,
    collateral_asset: AssetRef,
    state: MarketState,
}

#[derive(Debug, Deserialize)]
struct AssetRef {
    symbol: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct MarketState {
    borrow_assets_usd: Value,
    supply_assets_usd: Value,
    liquidity_assets_usd: Value,
    utilization: Value,
}

fn parse_number(value: &Value) -> f64 {
    match value {
        Value::Number(number) => number.as_f64().unwrap_or(0.0),
        Value::String(text) => text.parse::<f64>().unwrap_or(0.0),
        _ => 0.0,
    }
}
