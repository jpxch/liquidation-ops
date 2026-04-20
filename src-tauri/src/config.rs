use std::env;

#[derive(Debug, Clone)]
pub struct AppConfig {
    pub morpho_api_url: String,
    pub morpho_chain_id: i32,
    pub morpho_markets_page_size: i32,
    pub morpho_rpc_url: Option<String>,
    pub morpho_contract_address: String,
    /// None when OPENAI_API_KEY is not set in the environment.
    pub openai_api_key: Option<String>,
    pub openai_model: String,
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

        let morpho_rpc_url = env::var("MORPHO_RPC_URL")
            .or_else(|_| env::var("ETH_RPC_URL"))
            .or_else(|_| env::var("ETHEREUM_RPC_URL"))
            .ok();

        let morpho_contract_address = env::var("MORPHO_CONTRACT_ADDRESS")
            .unwrap_or_else(|_| "0xBBBBBbbBBb9cC5e90e3b3Af64bdAF62C37EEFFCb".to_string());

        let openai_api_key = env::var("OPENAI_API_KEY").ok();

        let openai_model = env::var("OPENAI_MODEL").unwrap_or_else(|_| "gpt-4o".to_string());

        Self {
            morpho_api_url,
            morpho_chain_id,
            morpho_markets_page_size,
            morpho_rpc_url,
            morpho_contract_address,
            openai_api_key,
            openai_model,
        }
    }
}
