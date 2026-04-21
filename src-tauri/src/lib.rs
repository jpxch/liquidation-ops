mod commands;
mod config;
mod domain;
mod services;

use commands::{
    ai_explain_opportunity, ai_explain_position, ai_postmortem, ai_rank_positions,
    ai_spot_anomalies, ai_suggest_escalations, check_private_morpho_execution,
    confirm_morpho_position, explain_market_position, explain_opportunity,
    find_morpho_liquidation_candidate, get_assistant_status, get_dashboard_summary,
    get_operator_wallet_status, list_live_markets, list_market_positions, list_opportunities,
    retry_private_morpho_execution, run_preflight, submit_private_morpho_execution,
};

/// Background scanner: polls Phase 4 markets every `SCAN_INTERVAL_SECS` seconds.
/// Emits a `liquidation-alert` Tauri event when a live liquidatable position is found.
async fn background_scanner(handle: tauri::AppHandle) {
    use crate::config::AppConfig;
    use crate::domain::LiquidationAlertPayload;
    use crate::services::morpho::MorphoClient;
    use crate::services::morpho_confirm::MorphoConfirmationClient;
    use tauri::Emitter;

    const SCAN_INTERVAL_SECS: u64 = 30;
    const MAX_HEALTH_FACTOR: f64 = 1.05;
    const MAX_MARKETS: usize = 64;
    const MAX_CONFIRMATIONS: usize = 64;
    const AT_RISK_FETCH_LIMIT: i32 = 500;

    loop {
        tokio::time::sleep(std::time::Duration::from_secs(SCAN_INTERVAL_SECS)).await;

        let config = AppConfig::from_env();
        let market_client = MorphoClient::with_page_size(&config, 64);
        let confirmation_client = match MorphoConfirmationClient::new(&config) {
            Ok(c) => c,
            Err(error) => {
                eprintln!("background scanner disabled until RPC is configured: {error}");
                continue;
            } // RPC not configured yet
        };

        let markets = match market_client.fetch_listed_markets().await {
            Ok(m) => m,
            Err(error) => {
                eprintln!("background scanner failed to fetch markets: {error}");
                continue;
            }
        };

        let phase4_markets: Vec<_> = markets
            .into_iter()
            .filter(|m| {
                m.loan_asset_symbol == "WETH"
                    && matches!(
                        m.collateral_asset_symbol.as_str(),
                        "wstETH" | "weETH" | "rETH"
                    )
            })
            .take(MAX_MARKETS)
            .collect();

        let market_lltv_by_key: std::collections::HashMap<String, f64> = phase4_markets
            .iter()
            .map(|m| (m.unique_key.clone(), m.lltv))
            .collect();
        let market_keys: Vec<String> = phase4_markets
            .iter()
            .map(|m| m.unique_key.clone())
            .collect();

        let positions = match market_client
            .fetch_at_risk_positions(
                &market_keys,
                &market_lltv_by_key,
                MAX_HEALTH_FACTOR,
                AT_RISK_FETCH_LIMIT,
            )
            .await
        {
            Ok(p) => p,
            Err(error) => {
                eprintln!("background scanner failed to fetch at-risk positions: {error}");
                continue;
            }
        };

        // Sort closest-to-LLTV first
        let mut sorted = positions;
        sorted.sort_by(|a, b| {
            a.distance_to_lltv
                .partial_cmp(&b.distance_to_lltv)
                .unwrap_or(std::cmp::Ordering::Equal)
        });

        for (index, position) in sorted.into_iter().take(MAX_CONFIRMATIONS).enumerate() {
            let confirmed = index + 1;
            let market = match phase4_markets
                .iter()
                .find(|m| m.unique_key == position.market_unique_key)
            {
                Some(m) => m,
                None => continue,
            };

            let confirmation = match confirmation_client
                .confirm_position(&market.unique_key, &position.user_address)
                .await
            {
                Ok(c) => c,
                Err(error) => {
                    eprintln!(
                        "background scanner failed to confirm {} in {}: {error}",
                        position.user_address, market.market
                    );
                    continue;
                }
            };

            if confirmation.liquidation_live_this_block {
                let payload = LiquidationAlertPayload {
                    market_unique_key: market.unique_key.clone(),
                    market_label: market.market.clone(),
                    borrower: position.user_address.clone(),
                    borrow_usd: position.borrow_assets_usd,
                    exact_ltv: confirmation.exact_ltv,
                    exact_lltv: confirmation.exact_lltv,
                    gross_profit_loan_assets: confirmation
                        .preliminary_seize_profit
                        .gross_profit_loan_assets,
                    loan_asset_symbol: confirmation.loan_asset.symbol.clone(),
                    block_number: confirmation.block_number,
                    scanned_markets: phase4_markets.len(),
                    confirmed_positions: confirmed,
                };

                let _ = handle.emit("liquidation-alert", &payload);
                // Keep scanning — there may be more live positions
            }
        }
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .setup(|app| {
            let handle = app.handle().clone();
            tauri::async_runtime::spawn(async move {
                background_scanner(handle).await;
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_dashboard_summary,
            list_opportunities,
            explain_opportunity,
            list_live_markets,
            list_market_positions,
            explain_market_position,
            confirm_morpho_position,
            find_morpho_liquidation_candidate,
            submit_private_morpho_execution,
            check_private_morpho_execution,
            retry_private_morpho_execution,
            ai_explain_opportunity,
            ai_explain_position,
            ai_rank_positions,
            ai_suggest_escalations,
            ai_spot_anomalies,
            ai_postmortem,
            get_assistant_status,
            get_operator_wallet_status,
            run_preflight,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
