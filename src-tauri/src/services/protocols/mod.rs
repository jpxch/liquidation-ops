//! Protocol abstraction layer for multi-protocol support

pub mod morpho;
pub use morpho::MorphoScanner;
// Future: pub mod aave;
// Future: pub mod compound;

use crate::domain::{MarketPositionSnapshot, MarketSnapshot};
use async_trait::async_trait;

#[async_trait]
pub trait ProtocolScanner: Send + Sync {
    async fn fetch_markets(&self) -> Result<Vec<MarketSnapshot>, String>;
    async fn fetch_positions(
        &self,
        market: &MarketSnapshot,
    ) -> Result<Vec<MarketPositionSnapshot>, String>;
    fn protocol_name(&self) -> &'static str;
}
