//! Morpho protocol implementation for ProtocolScanner

use super::ProtocolScanner;
use crate::domain::{MarketPositionSnapshot, MarketSnapshot};
use crate::services::morpho::MorphoClient;
use async_trait::async_trait;

pub struct MorphoScanner {
    pub client: MorphoClient,
}

#[async_trait]
impl ProtocolScanner for MorphoScanner {
    async fn fetch_markets(&self) -> Result<Vec<MarketSnapshot>, String> {
        self.client
            .fetch_listed_markets()
            .await
            .map_err(|e| e.to_string())
    }
    async fn fetch_positions(
        &self,
        market: &MarketSnapshot,
    ) -> Result<Vec<MarketPositionSnapshot>, String> {
        self.client
            .fetch_market_positions(&market.unique_key, market.lltv)
            .await
            .map_err(|e| e.to_string())
    }
    fn protocol_name(&self) -> &'static str {
        "Morpho"
    }
}
