// Prevents additional console window on Windows in release, DO NOT REMOVE!!
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    // Load .env from the project root (next to src-tauri/) if it exists.
    // Silently ignored when the file is absent (e.g. in CI or production).
    let _ = dotenvy::dotenv();
    liquidation_ops_lib::run()
}
