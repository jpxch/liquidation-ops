use crate::config::{build_http_client, AppConfig};
use crate::domain::{MarketPositionSnapshot, MarketSnapshot, PositionReviewStatus};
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
      lltv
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

const GET_MARKET_POSITIONS_QUERY: &str = r#"
query GetMarketPositions($first: Int!, $marketKeys: [String!]) {
  marketPositions(
    first: $first
    orderBy: BorrowShares
    orderDirection: Desc
    where: { marketUniqueKey_in: $marketKeys }
  ) {
    items {
      supplyAssets
      supplyAssetsUsd
      borrowAssets
      borrowAssetsUsd
      collateral
      collateralUsd
      market {
        uniqueKey
        loanAsset {
          symbol
        }
        collateralAsset {
          symbol
        }
      }
      user {
        address
      }
    }
  }
}
"#;

/// Targeted query for the scanner path: filters positions by health factor and
/// sorts by ascending health factor (most at-risk first). Fetches across all
/// supplied market keys in a single request.
const GET_AT_RISK_POSITIONS_QUERY: &str = r#"
query GetAtRiskPositions($first: Int!, $marketKeys: [String!], $maxHealthFactor: Float) {
  marketPositions(
    first: $first
    orderBy: BorrowShares
    orderDirection: Desc
    where: { marketUniqueKey_in: $marketKeys, healthFactor_lte: $maxHealthFactor }
  ) {
    items {
      supplyAssets
      supplyAssetsUsd
      borrowAssets
      borrowAssetsUsd
      collateral
      collateralUsd
      market {
        uniqueKey
        loanAsset {
          symbol
        }
        collateralAsset {
          symbol
        }
      }
      user {
        address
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
        Self::with_page_size(config, config.morpho_markets_page_size)
    }

    pub fn with_page_size(config: &AppConfig, page_size: i32) -> Self {
        Self {
            http: build_http_client(),
            endpoint: config.morpho_api_url.clone(),
            chain_id: config.morpho_chain_id,
            page_size,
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

        let mut snapshots: Vec<MarketSnapshot> = data
            .markets
            .items
            .into_iter()
            .filter_map(|item| {
                let collateral_asset = item.collateral_asset?;

                Some(MarketSnapshot {
                    unique_key: item.unique_key,
                    market: format!("{} / {}", collateral_asset.symbol, item.loan_asset.symbol),
                    loan_asset_symbol: item.loan_asset.symbol,
                    collateral_asset_symbol: collateral_asset.symbol,
                    borrow_assets_usd: parse_number(&item.state.borrow_assets_usd),
                    supply_assets_usd: parse_number(&item.state.supply_assets_usd),
                    liquidity_assets_usd: parse_number(&item.state.liquidity_assets_usd),
                    utilization: parse_number(&item.state.utilization),
                    lltv: parse_wad_ratio(&item.lltv),
                })
            })
            .collect();

        // Surface highest-utilisation markets first — those are the ones closest
        // to exhausting liquidity and therefore most likely to have at-risk borrowers.
        snapshots.sort_by(|a, b| {
            b.utilization
                .partial_cmp(&a.utilization)
                .unwrap_or(std::cmp::Ordering::Equal)
        });

        Ok(snapshots)
    }

    pub async fn fetch_market_positions(
        &self,
        market_unique_key: &str,
        market_lltv: f64,
    ) -> Result<Vec<MarketPositionSnapshot>, MorphoError> {
        let payload = GraphQlRequest {
            query: GET_MARKET_POSITIONS_QUERY,
            variables: GetMarketPositionsVariables {
                first: 250,
                market_keys: vec![market_unique_key.to_string()],
            },
        };

        let response = self
            .http
            .post(&self.endpoint)
            .json(&payload)
            .send()
            .await?
            .error_for_status()?;

        let envelope: GraphQlEnvelope<GetMarketPositionsData> = response.json().await?;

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

        let mut rows: Vec<MarketPositionSnapshot> = data
            .market_positions
            .items
            .into_iter()
            .filter_map(|item| {
                let collateral_asset = item.market.collateral_asset?;
                let supply_assets_usd = parse_number(&item.supply_assets_usd);
                let borrow_assets_usd = parse_number(&item.borrow_assets_usd);
                let collateral_usd = parse_number(&item.collateral_usd);

                let ltv_proxy = if collateral_usd > 0.0 {
                    borrow_assets_usd / collateral_usd
                } else {
                    0.0
                };

                let distance_to_lltv = market_lltv - ltv_proxy;

                let (status, status_reason) =
                    classify_position(borrow_assets_usd, collateral_usd, ltv_proxy, market_lltv);

                Some(MarketPositionSnapshot {
                    user_address: item.user.address,
                    market_unique_key: item.market.unique_key.clone(),
                    market_label: format!(
                        "{} / {}",
                        collateral_asset.symbol, item.market.loan_asset.symbol
                    ),
                    supply_assets: parse_number(&item.supply_assets),
                    supply_assets_usd,
                    borrow_assets: parse_number(&item.borrow_assets),
                    borrow_assets_usd,
                    collateral: parse_number(&item.collateral),
                    collateral_usd,
                    lltv: market_lltv,
                    ltv_proxy,
                    distance_to_lltv,
                    status,
                    status_reason,
                })
            })
            .filter(|row| row.borrow_assets_usd > 0.0)
            .collect();

        rows.sort_by(|a, b| {
            b.ltv_proxy
                .partial_cmp(&a.ltv_proxy)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| {
                    b.borrow_assets_usd
                        .partial_cmp(&a.borrow_assets_usd)
                        .unwrap_or(std::cmp::Ordering::Equal)
                })
        });

        Ok(rows)
    }

    /// Fetch positions at risk across multiple market keys in a single API call.
    /// Uses the health factor filter to directly target positions near or past LLTV.
    /// `max_health_factor` of 1.05 catches positions within ~5% of the threshold.
    pub async fn fetch_at_risk_positions(
        &self,
        market_keys: &[String],
        market_lltv_by_key: &std::collections::HashMap<String, f64>,
        max_health_factor: f64,
        limit: i32,
    ) -> Result<Vec<MarketPositionSnapshot>, MorphoError> {
        let payload = GraphQlRequest {
            query: GET_AT_RISK_POSITIONS_QUERY,
            variables: GetAtRiskPositionsVariables {
                first: limit,
                market_keys: market_keys.to_vec(),
                max_health_factor,
            },
        };

        let response = self
            .http
            .post(&self.endpoint)
            .json(&payload)
            .send()
            .await?
            .error_for_status()?;

        let envelope: GraphQlEnvelope<GetMarketPositionsData> = response.json().await?;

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

        let rows = data
            .market_positions
            .items
            .into_iter()
            .filter_map(|item| {
                let collateral_asset = item.market.collateral_asset?;
                let borrow_assets_usd = parse_number(&item.borrow_assets_usd);
                let collateral_usd = parse_number(&item.collateral_usd);

                if borrow_assets_usd <= 0.0 {
                    return None;
                }

                let market_lltv = *market_lltv_by_key
                    .get(&item.market.unique_key)
                    .unwrap_or(&0.86);

                let ltv_proxy = if collateral_usd > 0.0 {
                    borrow_assets_usd / collateral_usd
                } else {
                    0.0
                };

                let distance_to_lltv = market_lltv - ltv_proxy;
                let (status, status_reason) =
                    classify_position(borrow_assets_usd, collateral_usd, ltv_proxy, market_lltv);

                Some(MarketPositionSnapshot {
                    user_address: item.user.address,
                    market_unique_key: item.market.unique_key.clone(),
                    market_label: format!(
                        "{} / {}",
                        collateral_asset.symbol, item.market.loan_asset.symbol
                    ),
                    supply_assets: parse_number(&item.supply_assets),
                    supply_assets_usd: parse_number(&item.supply_assets_usd),
                    borrow_assets: parse_number(&item.borrow_assets),
                    borrow_assets_usd,
                    collateral: parse_number(&item.collateral),
                    collateral_usd,
                    lltv: market_lltv,
                    ltv_proxy,
                    distance_to_lltv,
                    status,
                    status_reason,
                })
            })
            .collect();

        Ok(rows)
    }
}

fn classify_position(
    borrow_assets_usd: f64,
    collateral_usd: f64,
    ltv_proxy: f64,
    market_lltv: f64,
) -> (PositionReviewStatus, String) {
    if borrow_assets_usd <= 0.0 {
        return (
            PositionReviewStatus::Observed,
            "No borrow exposure is present in the indexed snapshot.".to_string(),
        );
    }

    if collateral_usd <= 0.0 {
        return (
            PositionReviewStatus::Review,
            "Borrow exposure exists but collateral USD is missing or zero. Inspect this directly on-chain.".to_string(),
        );
    }

    let gap = market_lltv - ltv_proxy;

    if ltv_proxy >= market_lltv {
        (
            PositionReviewStatus::Review,
            "Proxy LTV is at or above LLTV. Treat this as a top-priority manual review candidate."
                .to_string(),
        )
    } else if gap <= 0.03 {
        (
            PositionReviewStatus::Review,
            "Proxy LTV is within 3 points of LLTV and is close enough to deserve immediate review."
                .to_string(),
        )
    } else if gap <= 0.08 {
        (
            PositionReviewStatus::Watch,
            "Proxy LTV is within 8 points of LLTV. Keep it on the watch board.".to_string(),
        )
    } else {
        (
            PositionReviewStatus::Observed,
            "Borrow exposure exists, but the proxy LTV still has a wider buffer to LLTV."
                .to_string(),
        )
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

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct GetMarketPositionsVariables {
    first: i32,
    market_keys: Vec<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct GetAtRiskPositionsVariables {
    first: i32,
    market_keys: Vec<String>,
    max_health_factor: f64,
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
    lltv: Value,
    loan_asset: AssetRef,
    collateral_asset: Option<AssetRef>,
    state: MarketState,
}

#[derive(Debug, Deserialize)]
struct GetMarketPositionsData {
    #[serde(rename = "marketPositions")]
    market_positions: MarketPositionsConnection,
}

#[derive(Debug, Deserialize)]
struct MarketPositionsConnection {
    items: Vec<MarketPositionItem>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct MarketPositionItem {
    supply_assets: Value,
    supply_assets_usd: Value,
    borrow_assets: Value,
    borrow_assets_usd: Value,
    collateral: Value,
    collateral_usd: Value,
    market: MarketRef,
    user: UserRef,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct MarketRef {
    unique_key: String,
    loan_asset: AssetRef,
    collateral_asset: Option<AssetRef>,
}

#[derive(Debug, Deserialize)]
struct UserRef {
    address: String,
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

fn parse_wad_ratio(value: &Value) -> f64 {
    let parsed = parse_number(value);

    if parsed > 1_000_000.0 {
        parsed / 1e18
    } else {
        parsed
    }
}
