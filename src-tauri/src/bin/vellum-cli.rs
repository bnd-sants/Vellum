/// Native console-subsystem CLI companion for Vellum (`vellum-cli.exe`).
///
/// Unlike the GUI executable (`vellum.exe`, built with `windows_subsystem = "windows"`),
/// `vellum-cli.exe` uses the Windows console subsystem so PowerShell, CMD, Bash, and
/// AI coding agent subprocesses always wait synchronously and receive clean stdout/stderr pipes
/// without initializing Tauri or WebView2.
fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() <= 1 {
        let help_args = vec![args[0].clone(), "--help".to_string()];
        let code = vellum_lib::services::cli::run_cli_console(&help_args);
        std::process::exit(code);
    }
    let code = vellum_lib::services::cli::run_cli_console(&args);
    std::process::exit(code);
}
