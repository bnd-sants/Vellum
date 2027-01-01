// Prevents additional console window on Windows in release, DO NOT REMOVE!!
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if let Some(exit_code) = vellum_lib::services::cli::try_run_cli(&args) {
        std::process::exit(exit_code);
    }
    vellum_lib::run()
}
