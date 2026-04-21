use ethers_core::types::{Address, U256};
use ethers_signers::LocalWallet;
use reqwest::{Client, Url};
use std::{env, str::FromStr, time::Duration};

const DEFAULT_MORPHO_API_URL: &str = "https://api.morpho.org/graphql";
const DEFAULT_MORPHO_CHAIN_ID: i32 = 1;
const DEFAULT_MORPHO_MARKETS_PAGE_SIZE: i32 = 8;
const DEFAULT_MORPHO_CONTRACT_ADDRESS: &str = "0xBBBBBbbBBb9cC5e90e3b3Af64bdAF62C37EEFFCb";
const DEFAULT_FLASHBOTS_RELAY_URL: &str = "https://relay.flashbots.net";
const DEFAULT_PRIVATE_TX_MAX_BLOCKS: u64 = 5;
const DEFAULT_EXECUTION_PRIORITY_FEE_GWEI: u64 = 3;
const DEFAULT_OPENAI_MODEL: &str = "gpt-5.4";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConfigArea {
    Scan,
    Assistant,
    PrivateExecution,
}

#[derive(Debug, Clone)]
pub struct ConfigIssue {
    pub area: ConfigArea,
    pub summary: String,
}

#[derive(Debug, Clone)]
pub struct AppConfig {
    pub morpho_api_url: String,
    pub morpho_chain_id: i32,
    pub morpho_markets_page_size: i32,
    pub morpho_rpc_url: Option<String>,
    pub morpho_contract_address: String,
    pub phase4_executor_address: Option<String>,
    pub operator_private_key: Option<String>,
    pub flashbots_auth_private_key: Option<String>,
    pub flashbots_relay_url: String,
    pub private_tx_max_blocks: u64,
    pub execution_priority_fee_gwei: u64,
    pub execution_min_profit_wei: Option<String>,
    /// None when OPENAI_API_KEY is not set in the environment.
    pub openai_api_key: Option<String>,
    pub openai_model: String,
    pub config_issues: Vec<ConfigIssue>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConfigStatus {
    Ready,
    NeedsSetup,
}

impl AppConfig {
    pub fn from_env() -> Self {
        let mut config_issues = Vec::new();

        let morpho_api_url = match env::var("MORPHO_API_URL") {
            Ok(value) => {
                let trimmed = value.trim();
                if trimmed.is_empty() {
                    config_issues.push(ConfigIssue {
                        area: ConfigArea::Scan,
                        summary:
                            "MORPHO_API_URL is blank, so the default Morpho API URL is in use."
                                .to_string(),
                    });
                    DEFAULT_MORPHO_API_URL.to_string()
                } else if Url::parse(trimmed).is_err() {
                    config_issues.push(ConfigIssue {
                        area: ConfigArea::Scan,
                        summary:
                            "MORPHO_API_URL is invalid, so the default Morpho API URL is in use."
                                .to_string(),
                    });
                    DEFAULT_MORPHO_API_URL.to_string()
                } else {
                    trimmed.to_string()
                }
            }
            Err(_) => DEFAULT_MORPHO_API_URL.to_string(),
        };

        let morpho_chain_id = match env::var("MORPHO_CHAIN_ID") {
            Ok(value) => match value.trim().parse::<i32>() {
                Ok(parsed) if parsed > 0 => parsed,
                _ => {
                    config_issues.push(ConfigIssue {
                        area: ConfigArea::Scan,
                        summary: "MORPHO_CHAIN_ID is invalid, so chain id 1 is being used."
                            .to_string(),
                    });
                    DEFAULT_MORPHO_CHAIN_ID
                }
            },
            Err(_) => DEFAULT_MORPHO_CHAIN_ID,
        };

        let morpho_markets_page_size = match env::var("MORPHO_MARKETS_PAGE_SIZE") {
            Ok(value) => match value.trim().parse::<i32>() {
                Ok(parsed) if parsed > 0 => parsed,
                _ => {
                    config_issues.push(ConfigIssue {
                        area: ConfigArea::Scan,
                        summary: "MORPHO_MARKETS_PAGE_SIZE is invalid, so the default page size of 8 is being used."
                            .to_string(),
                    });
                    DEFAULT_MORPHO_MARKETS_PAGE_SIZE
                }
            },
            Err(_) => DEFAULT_MORPHO_MARKETS_PAGE_SIZE,
        };

        let morpho_rpc_url = read_optional_rpc_env().and_then(|(name, value)| {
            if Url::parse(&value).is_ok() {
                Some(value)
            } else {
                config_issues.push(ConfigIssue {
                    area: ConfigArea::PrivateExecution,
                    summary: format!(
                        "{name} is invalid, so live RPC-backed execution features stay disabled."
                    ),
                });
                None
            }
        });

        let morpho_contract_address = match env::var("MORPHO_CONTRACT_ADDRESS") {
            Ok(value) => {
                let trimmed = value.trim();
                if trimmed.is_empty() {
                    config_issues.push(ConfigIssue {
                        area: ConfigArea::Scan,
                        summary: "MORPHO_CONTRACT_ADDRESS is blank, so the default Morpho core address is in use."
                            .to_string(),
                    });
                    DEFAULT_MORPHO_CONTRACT_ADDRESS.to_string()
                } else if Address::from_str(trimmed).is_err() {
                    config_issues.push(ConfigIssue {
                        area: ConfigArea::Scan,
                        summary: "MORPHO_CONTRACT_ADDRESS is invalid, so the default Morpho core address is in use."
                            .to_string(),
                    });
                    DEFAULT_MORPHO_CONTRACT_ADDRESS.to_string()
                } else {
                    trimmed.to_string()
                }
            }
            Err(_) => DEFAULT_MORPHO_CONTRACT_ADDRESS.to_string(),
        };

        let phase4_executor_address =
            read_optional_env(&["PHASE4_EXECUTOR_ADDRESS", "MORPHO_EXECUTOR_ADDRESS"]).and_then(
                |(name, value)| {
                    if Address::from_str(&value).is_ok() {
                        Some(value)
                    } else {
                        config_issues.push(ConfigIssue {
                            area: ConfigArea::PrivateExecution,
                            summary: format!(
                                "{name} is invalid, so private execution remains disabled until it is fixed."
                            ),
                        });
                        None
                    }
                },
            );

        let operator_private_key =
            read_optional_env(&["OPERATOR_PRIVATE_KEY", "EXECUTOR_PRIVATE_KEY"]).and_then(
                |(name, value)| {
                    if value.parse::<LocalWallet>().is_ok() {
                        Some(value)
                    } else {
                        config_issues.push(ConfigIssue {
                            area: ConfigArea::PrivateExecution,
                            summary: format!(
                                "{name} is invalid, so private execution remains disabled until it is fixed."
                            ),
                        });
                        None
                    }
                },
            );

        let flashbots_auth_private_key =
            read_optional_env(&["FLASHBOTS_AUTH_PRIVATE_KEY"]).and_then(|(name, value)| {
                if value.parse::<LocalWallet>().is_ok() {
                    Some(value)
                } else {
                    config_issues.push(ConfigIssue {
                        area: ConfigArea::PrivateExecution,
                        summary: format!(
                            "{name} is invalid, so the app will generate an ephemeral auth signer instead."
                        ),
                    });
                    None
                }
            });

        let flashbots_relay_url = match env::var("FLASHBOTS_RELAY_URL") {
            Ok(value) => {
                let trimmed = value.trim();
                if trimmed.is_empty() {
                    config_issues.push(ConfigIssue {
                        area: ConfigArea::PrivateExecution,
                        summary: "FLASHBOTS_RELAY_URL is blank, so the default Flashbots relay URL is in use."
                            .to_string(),
                    });
                    DEFAULT_FLASHBOTS_RELAY_URL.to_string()
                } else if Url::parse(trimmed).is_err() {
                    config_issues.push(ConfigIssue {
                        area: ConfigArea::PrivateExecution,
                        summary: "FLASHBOTS_RELAY_URL is invalid, so the default Flashbots relay URL is in use."
                            .to_string(),
                    });
                    DEFAULT_FLASHBOTS_RELAY_URL.to_string()
                } else {
                    trimmed.to_string()
                }
            }
            Err(_) => DEFAULT_FLASHBOTS_RELAY_URL.to_string(),
        };

        let private_tx_max_blocks = match env::var("PRIVATE_TX_MAX_BLOCKS") {
            Ok(value) => match value.trim().parse::<u64>() {
                Ok(parsed) if parsed > 0 => parsed,
                _ => {
                    config_issues.push(ConfigIssue {
                        area: ConfigArea::PrivateExecution,
                        summary: "PRIVATE_TX_MAX_BLOCKS is invalid, so the default value of 5 is being used."
                            .to_string(),
                    });
                    DEFAULT_PRIVATE_TX_MAX_BLOCKS
                }
            },
            Err(_) => DEFAULT_PRIVATE_TX_MAX_BLOCKS,
        };

        let execution_priority_fee_gwei = match env::var("EXECUTION_PRIORITY_FEE_GWEI") {
            Ok(value) => match value.trim().parse::<u64>() {
                Ok(parsed) => parsed,
                _ => {
                    config_issues.push(ConfigIssue {
                        area: ConfigArea::PrivateExecution,
                        summary: "EXECUTION_PRIORITY_FEE_GWEI is invalid, so the default value of 3 gwei is being used."
                            .to_string(),
                    });
                    DEFAULT_EXECUTION_PRIORITY_FEE_GWEI
                }
            },
            Err(_) => DEFAULT_EXECUTION_PRIORITY_FEE_GWEI,
        };

        let execution_min_profit_wei =
            read_optional_env(&["EXECUTION_MIN_PROFIT_WEI"]).and_then(|(name, value)| {
                if U256::from_dec_str(&value).is_ok() {
                    Some(value)
                } else {
                    config_issues.push(ConfigIssue {
                        area: ConfigArea::PrivateExecution,
                        summary: format!(
                            "{name} is invalid, so no extra minimum-profit floor is applied."
                        ),
                    });
                    None
                }
            });

        let openai_api_key = env::var("OPENAI_API_KEY")
            .ok()
            .map(|value| value.trim().to_string())
            .filter(|value| !value.is_empty());

        let openai_model = match env::var("OPENAI_MODEL") {
            Ok(value) => {
                let trimmed = value.trim();
                if trimmed.is_empty() {
                    config_issues.push(ConfigIssue {
                        area: ConfigArea::Assistant,
                        summary: "OPENAI_MODEL is blank, so the default model gpt-5.4 is in use."
                            .to_string(),
                    });
                    DEFAULT_OPENAI_MODEL.to_string()
                } else {
                    trimmed.to_string()
                }
            }
            Err(_) => DEFAULT_OPENAI_MODEL.to_string(),
        };

        Self {
            morpho_api_url,
            morpho_chain_id,
            morpho_markets_page_size,
            morpho_rpc_url,
            morpho_contract_address,
            phase4_executor_address,
            operator_private_key,
            flashbots_auth_private_key,
            flashbots_relay_url,
            private_tx_max_blocks,
            execution_priority_fee_gwei,
            execution_min_profit_wei,
            openai_api_key,
            openai_model,
            config_issues,
        }
    }

    pub fn operator_key_configured(&self) -> bool {
        self.operator_private_key
            .as_deref()
            .map(|value| !value.trim().is_empty())
            .unwrap_or(false)
    }

    pub fn executor_configured(&self) -> bool {
        self.phase4_executor_address
            .as_deref()
            .map(|value| !value.trim().is_empty())
            .unwrap_or(false)
    }

    pub fn rpc_configured(&self) -> bool {
        self.morpho_rpc_url
            .as_deref()
            .map(|value| !value.trim().is_empty())
            .unwrap_or(false)
    }

    pub fn assistant_status(&self) -> ConfigStatus {
        if self.openai_api_key.is_some() {
            ConfigStatus::Ready
        } else {
            ConfigStatus::NeedsSetup
        }
    }

    pub fn private_execution_missing_vars(&self) -> Vec<&'static str> {
        let mut missing = Vec::new();

        if !self.rpc_configured() {
            missing.push("MORPHO_RPC_URL");
        }
        if !self.executor_configured() {
            missing.push("PHASE4_EXECUTOR_ADDRESS");
        }
        if !self.operator_key_configured() {
            missing.push("OPERATOR_PRIVATE_KEY");
        }

        missing
    }

    pub fn private_execution_status(&self) -> ConfigStatus {
        if self.private_execution_missing_vars().is_empty() {
            ConfigStatus::Ready
        } else {
            ConfigStatus::NeedsSetup
        }
    }

    pub fn scan_warning_messages(&self) -> Vec<String> {
        self.warning_messages(ConfigArea::Scan)
    }

    pub fn assistant_warning_messages(&self) -> Vec<String> {
        self.warning_messages(ConfigArea::Assistant)
    }

    pub fn private_execution_warning_messages(&self) -> Vec<String> {
        self.warning_messages(ConfigArea::PrivateExecution)
    }

    fn warning_messages(&self, area: ConfigArea) -> Vec<String> {
        self.config_issues
            .iter()
            .filter(|issue| issue.area == area)
            .map(|issue| issue.summary.clone())
            .collect()
    }
}

fn read_optional_env<const N: usize>(names: &[&'static str; N]) -> Option<(&'static str, String)> {
    for name in names {
        if let Ok(value) = env::var(name) {
            let trimmed = value.trim();
            if !trimmed.is_empty() {
                return Some((name, trimmed.to_string()));
            }
        }
    }

    None
}

fn read_optional_rpc_env() -> Option<(&'static str, String)> {
    read_optional_env(&["MORPHO_RPC_URL", "ETH_RPC_URL", "ETHEREUM_RPC_URL"])
}

pub fn build_http_client() -> Client {
    Client::builder()
        .connect_timeout(Duration::from_secs(5))
        .timeout(Duration::from_secs(20))
        .user_agent("liquidation-ops/0.1.0")
        .build()
        .unwrap_or_else(|_| Client::new())
}
