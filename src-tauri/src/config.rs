use std::env;

#[derive(Debug, Clone)]
pub struct AppConfig {
    pub morpho_api_url: String,
    pub morpho_chain_id: i32,
    pub morpho_markets_page_size: i32,
}

impl AppConfig {
    pub fn from_env() -> Self {
        let morpho_api_url = env::var("MORPHO_API_URL")
            .unwrap_or_else(|_| "https://api.morpho.org/graphql".to_string());

        let morpho_chain_id = env::var("MORPHO_CHAIN_ID")
            .ok()
            .and_then(|value| value.parse::<i32>().ok())
            .unwrap_or(1);

        let morpho_markets_page_size = env::var("MORPHO_MARKETS_PAGE_SIZE")
            .ok()
            .and_then(|value| value.parse::<i32>().ok())
            .unwrap_or(8);

        Self {
            morpho_api_url,
            morpho_chain_id,
            morpho_markets_page_size,
        }
    }
}
