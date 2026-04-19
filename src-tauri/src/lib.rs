mod commands;
mod config;
mod domain;
mod services;

use commands::{
    explain_opportunity, get_dashboard_summary, list_live_markets, list_opportunities,
};

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![
            get_dashboard_summary,
            list_opportunities,
            explain_opportunity,
            list_live_markets
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}