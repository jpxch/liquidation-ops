mod commands;
mod config;
mod domain;
mod services;

use commands::{
    ai_explain_opportunity, ai_explain_position, ai_postmortem, ai_rank_positions,
    ai_spot_anomalies, ai_suggest_escalations, confirm_morpho_position, explain_market_position,
    explain_opportunity, get_dashboard_summary, list_live_markets, list_market_positions,
    list_opportunities,
};

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![
            get_dashboard_summary,
            list_opportunities,
            explain_opportunity,
            list_live_markets,
            list_market_positions,
            explain_market_position,
            confirm_morpho_position,
            ai_explain_opportunity,
            ai_explain_position,
            ai_rank_positions,
            ai_suggest_escalations,
            ai_spot_anomalies,
            ai_postmortem,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
