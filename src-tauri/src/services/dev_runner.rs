use std::collections::HashMap;
use std::fmt::Write as FmtWrite;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::OnceLock;
use std::time::Instant;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::error::{AppError, AppResult};
use crate::services::config_store;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

const ALLOWED_CHECK_STEPS: &[&str] = &["build", "typecheck", "clippy", "check", "test", "lint"];
const MAX_FAILURE_LINES: usize = 55;
const MAX_FAILURE_CHARS: usize = 3_800;

static MSVC_ENV_CACHE: OnceLock<Option<HashMap<String, String>>> = OnceLock::new();

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CheckStepResult {
    pub id: String,
    pub label: String,
    pub command: String,
    pub passed: bool,
    pub exit_code: i32,
    pub duration_ms: u64,
    pub summary: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub diagnostics: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ProjectCheckReport {
    pub root: String,
    pub passed: bool,
    pub passed_steps: usize,
    pub total_steps: usize,
    pub total_duration_ms: u64,
    pub msvc_loaded: bool,
    pub steps: Vec<CheckStepResult>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SelfDeployReport {
    pub cli_deployed_path: String,
    pub gui_built: bool,
    pub duration_ms: u64,
}

#[derive(Debug, Clone)]
struct PlannedStep {
    id: String,
    label: String,
    program: String,
    args: Vec<String>,
    cwd: PathBuf,
    needs_msvc: bool,
    kind: StepKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum StepKind {
    CargoTest,
    CargoClippy,
    CargoCheck,
    FrontendBuild,
    FrontendTypecheck,
    FrontendTest,
    FrontendLint,
    GoTest,
    PyTest,
}

/// Locates `vcvars64.bat` on Windows using `vswhere.exe` first, then standard VS install paths.
#[cfg(windows)]
pub fn find_vcvars64_bat() -> Option<PathBuf> {
    // 1. Official vswhere.exe lookup
    let vswhere_candidates = [
        std::env::var_os("ProgramFiles(x86)")
            .map(PathBuf::from)
            .map(|p| p.join("Microsoft Visual Studio").join("Installer").join("vswhere.exe")),
        std::env::var_os("ProgramFiles")
            .map(PathBuf::from)
            .map(|p| p.join("Microsoft Visual Studio").join("Installer").join("vswhere.exe")),
    ];

    for candidate in vswhere_candidates.into_iter().flatten() {
        if candidate.is_file() {
            let mut cmd = Command::new(&candidate);
            cmd.args([
                "-latest",
                "-products",
                "*",
                "-requires",
                "Microsoft.VisualStudio.Component.VC.Tools.x86.x64",
                "-property",
                "installationPath",
            ])
            .stdin(Stdio::null());
            {
                use std::os::windows::process::CommandExt;
                cmd.creation_flags(CREATE_NO_WINDOW);
            }
            if let Ok(out) = cmd.output() {
                if out.status.success() {
                    let install_dir = String::from_utf8_lossy(&out.stdout).trim().to_string();
                    if !install_dir.is_empty() {
                        let bat = PathBuf::from(install_dir)
                            .join("VC")
                            .join("Auxiliary")
                            .join("Build")
                            .join("vcvars64.bat");
                        if bat.is_file() {
                            return Some(bat);
                        }
                    }
                }
            }
        }
    }

    // 2. Fallback scan of standard Visual Studio installation roots
    let roots = [
        PathBuf::from(r"C:\Program Files\Microsoft Visual Studio"),
        PathBuf::from(r"C:\Program Files (x86)\Microsoft Visual Studio"),
    ];
    let editions = ["Community", "Professional", "Enterprise", "BuildTools", "Preview"];
    for root in roots {
        if let Ok(entries) = fs::read_dir(&root) {
            let mut years: Vec<PathBuf> = entries
                .filter_map(|e| e.ok())
                .map(|e| e.path())
                .filter(|p| p.is_dir())
                .collect();
            years.sort();
            years.reverse();
            for year_dir in years {
                for ed in editions {
                    let bat = year_dir
                        .join(ed)
                        .join("VC")
                        .join("Auxiliary")
                        .join("Build")
                        .join("vcvars64.bat");
                    if bat.is_file() {
                        return Some(bat);
                    }
                }
            }
        }
    }
    None
}

#[cfg(not(windows))]
pub fn find_vcvars64_bat() -> Option<PathBuf> {
    None
}

/// Loads and caches the MSVC `vcvars64.bat` environment once per process.
fn resolve_msvc_env() -> Option<&'static HashMap<String, String>> {
    MSVC_ENV_CACHE
        .get_or_init(|| {
            let bat = find_vcvars64_bat()?;
            let mut cmd = Command::new("cmd");
            cmd.stdin(Stdio::null());
            #[cfg(windows)]
            {
                use std::os::windows::process::CommandExt;
                cmd.creation_flags(CREATE_NO_WINDOW);
                cmd.raw_arg(format!("/C \"\"{}\" >nul 2>&1 && set\"", bat.display()));
            }
            #[cfg(not(windows))]
            {
                cmd.args(["/C", &format!("\"{}\" >nul 2>&1 && set", bat.display())]);
            }
            let out = cmd.output().ok()?;
            if !out.status.success() {
                return None;
            }
            let stdout = String::from_utf8_lossy(&out.stdout);
            let mut map = HashMap::new();
            for line in stdout.lines() {
                if let Some((k, v)) = line.split_once('=') {
                    if !k.is_empty() {
                        map.insert(k.to_string(), v.to_string());
                    }
                }
            }
            if map.is_empty() {
                None
            } else {
                Some(map)
            }
        })
        .as_ref()
}

/// Returns whether a program typically requires MSVC build tools on Windows.
pub fn program_needs_msvc(program: &str) -> bool {
    let base = Path::new(program)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or(program)
        .to_ascii_lowercase();
    matches!(
        base.as_str(),
        "cargo" | "rustc" | "cl" | "link" | "nmake" | "msbuild" | "cmake" | "ninja" | "tauri"
    )
}

/// Builds a child process environment with Cargo, Vellum managed bins, Scoop shims,
/// and optionally cached MSVC `vcvars64.bat` variables.
pub fn build_dev_env(with_msvc: bool) -> (HashMap<String, String>, bool) {
    let (mut env_map, msvc_loaded) = if with_msvc {
        if let Some(msvc) = resolve_msvc_env() {
            (msvc.clone(), true)
        } else {
            (std::env::vars().collect(), false)
        }
    } else {
        (std::env::vars().collect(), false)
    };

    let mut extra_paths: Vec<PathBuf> = Vec::new();
    if let Some(home) = dirs::home_dir() {
        let cargo_bin = home.join(".cargo").join("bin");
        if cargo_bin.is_dir() {
            extra_paths.push(cargo_bin);
        }
        let vellum_managed = home.join(".config").join("vellum").join("managed").join("bin");
        if vellum_managed.is_dir() {
            extra_paths.push(vellum_managed);
        }
        let vellum_bin = home.join(".config").join("vellum").join("bin");
        if vellum_bin.is_dir() {
            extra_paths.push(vellum_bin);
        }
        let scoop_shims = home.join("scoop").join("shims");
        if scoop_shims.is_dir() {
            extra_paths.push(scoop_shims);
        }
    }

    if !extra_paths.is_empty() {
        let path_key = env_map
            .keys()
            .find(|k| k.eq_ignore_ascii_case("PATH"))
            .cloned()
            .unwrap_or_else(|| "PATH".to_string());
        let existing = env_map.get(&path_key).cloned().unwrap_or_default();
        let existing_lower: Vec<String> = existing
            .split(';')
            .map(|s| s.trim().trim_end_matches(['\\', '/']).to_ascii_lowercase())
            .filter(|s| !s.is_empty())
            .collect();

        let mut prefix = Vec::new();
        for dir in extra_paths {
            let s = dir.to_string_lossy().into_owned();
            let norm = s.trim_end_matches(['\\', '/']).to_ascii_lowercase();
            if !existing_lower.iter().any(|e| e == &norm) {
                prefix.push(s);
            }
        }
        if !prefix.is_empty() {
            let merged = if existing.is_empty() {
                prefix.join(";")
            } else {
                format!("{};{existing}", prefix.join(";"))
            };
            env_map.insert(path_key, merged);
        }
    }

    (env_map, msvc_loaded)
}

fn build_spawn_command(
    program: &str,
    args: &[String],
    cwd: &Path,
    env_map: &HashMap<String, String>,
) -> Command {
    #[cfg(windows)]
    let use_cmd_shim = {
        let lower = program.to_ascii_lowercase();
        matches!(
            lower.as_str(),
            "npm" | "npx" | "pnpm" | "yarn" | "scoop" | "corepack"
        ) || lower.ends_with(".cmd")
            || lower.ends_with(".bat")
    };
    #[cfg(not(windows))]
    let use_cmd_shim = false;

    let mut cmd = if use_cmd_shim {
        let mut c = Command::new("cmd");
        c.arg("/C").arg(program).args(args);
        c
    } else {
        let mut c = Command::new(program);
        c.args(args);
        c
    };

    cmd.current_dir(cwd).env_clear().envs(env_map);
    cmd
}

/// Runs an arbitrary CLI command with auto-configured Windows dev environment (MSVC + Cargo + shims)
/// and inherited terminal stdio, returning the child process exit code.
pub fn run_exec_command(
    cwd: Option<&Path>,
    force_msvc: bool,
    program: &str,
    args: &[String],
) -> AppResult<i32> {
    if program.trim().is_empty() {
        return Err(AppError::Validation(
            "Informe o comando a executar após 'vellum-cli exec [--msvc] -- <comando>'.".into(),
        ));
    }
    let workdir = match cwd {
        Some(p) => p.to_path_buf(),
        None => std::env::current_dir()?,
    };
    if !workdir.is_dir() {
        return Err(AppError::NotFound(format!(
            "Diretório de trabalho não encontrado: {}",
            workdir.display()
        )));
    }

    let with_msvc = force_msvc || program_needs_msvc(program);
    let (env_map, _) = build_dev_env(with_msvc);
    let mut cmd = build_spawn_command(program, args, &workdir, &env_map);

    let status = cmd.status().map_err(|e| {
        AppError::Other(format!(
            "Falha ao executar '{program}': {e}"
        ))
    })?;
    Ok(status.code().unwrap_or(1))
}

/// Extracts a concise 1-line success summary from compiler/test output.
fn extract_success_summary(kind: StepKind, combined: &str) -> String {
    match kind {
        StepKind::CargoTest => {
            let mut passed = 0usize;
            let mut failed = 0usize;
            let mut ignored = 0usize;
            let mut saw_result = false;
            for line in combined.lines() {
                let trimmed = line.trim();
                if let Some(rest) = trimmed.strip_prefix("test result:") {
                    saw_result = true;
                    for part in rest.split(';') {
                        let tokens: Vec<&str> = part.split_whitespace().collect();
                        if tokens.len() >= 2 {
                            if let Ok(n) = tokens[tokens.len() - 2].parse::<usize>() {
                                match tokens[tokens.len() - 1] {
                                    "passed" => passed += n,
                                    "failed" => failed += n,
                                    "ignored" => ignored += n,
                                    _ => {}
                                }
                            }
                        }
                    }
                }
            }
            if saw_result {
                if ignored > 0 {
                    format!("{passed} passed, {failed} failed, {ignored} ignored")
                } else {
                    format!("{passed} passed, {failed} failed")
                }
            } else {
                "ok".to_string()
            }
        }
        StepKind::CargoClippy => "0 warnings".to_string(),
        StepKind::CargoCheck => "check ok".to_string(),
        StepKind::FrontendBuild => {
            if let Some(built) = combined
                .lines()
                .rev()
                .find(|l| l.contains("built in "))
                .map(str::trim)
            {
                built.trim_start_matches('✓').trim().to_string()
            } else {
                "build ok".to_string()
            }
        }
        StepKind::FrontendTypecheck => "0 type errors".to_string(),
        StepKind::FrontendLint => "0 lint errors".to_string(),
        StepKind::FrontendTest | StepKind::GoTest | StepKind::PyTest => combined
            .lines()
            .rev()
            .map(str::trim)
            .find(|l| !l.is_empty())
            .unwrap_or("ok")
            .chars()
            .take(100)
            .collect(),
    }
}

/// Filters noisy compiler/test progress lines and retains only actionable error diagnostics.
pub fn filter_failure_diagnostics(combined: &str) -> String {
    let mut kept: Vec<String> = Vec::new();
    let mut chars_used = 0usize;
    let mut truncated = false;

    for raw_line in combined.lines() {
        let trimmed = raw_line.trim();
        if trimmed.is_empty() {
            continue;
        }
        // Strip progress / passing noise
        if trimmed.starts_with("Compiling ")
            || trimmed.starts_with("Checking ")
            || trimmed.starts_with("Downloading ")
            || trimmed.starts_with("Updating ")
            || trimmed.starts_with("Locking ")
            || trimmed.starts_with("Finished ")
            || trimmed.starts_with("Running unittests ")
            || trimmed.starts_with("Running tests")
            || trimmed.starts_with("Doc-tests ")
            || trimmed.starts_with("running ")
            || (trimmed.starts_with("test ") && trimmed.ends_with("... ok"))
            || trimmed.starts_with("transforming...")
            || trimmed.starts_with("rendering chunks...")
            || trimmed.starts_with("computing gzip size...")
        {
            continue;
        }

        if kept.len() >= MAX_FAILURE_LINES || chars_used + trimmed.len() > MAX_FAILURE_CHARS {
            truncated = true;
            break;
        }
        chars_used += raw_line.len() + 1;
        kept.push(raw_line.trim_end().to_string());
    }

    if kept.is_empty() {
        // Fallback: last 25 non-empty lines
        kept = combined
            .lines()
            .rev()
            .filter(|l| !l.trim().is_empty())
            .take(25)
            .map(|l| l.trim_end().to_string())
            .collect();
        kept.reverse();
    }

    if truncated {
        kept.push("... (diagnostics truncated to stay compact)".to_string());
    }
    kept.join("\n")
}

fn plan_project_steps(root: &Path, requested: &[String]) -> AppResult<Vec<PlannedStep>> {
    let normalized_req: Vec<String> = requested
        .iter()
        .map(|s| s.trim().to_ascii_lowercase())
        .filter(|s| !s.is_empty())
        .collect();

    for step in &normalized_req {
        if !ALLOWED_CHECK_STEPS.contains(&step.as_str()) {
            return Err(AppError::Validation(format!(
                "Etapa inválida em project_check: '{step}'. Permitidas: {}.",
                ALLOWED_CHECK_STEPS.join(", ")
            )));
        }
    }

    let wants = |name: &str| normalized_req.is_empty() || normalized_req.iter().any(|s| s == name);
    let mut steps = Vec::new();

    // 1. Node / TypeScript / Vite project
    let pkg_path = root.join("package.json");
    if pkg_path.is_file() {
        if let Ok(raw) = fs::read_to_string(&pkg_path) {
            if let Ok(pkg) = serde_json::from_str::<Value>(&raw) {
                let scripts = pkg.get("scripts").and_then(Value::as_object);
                let has_build = scripts.and_then(|s| s.get("build")).is_some();
                let has_typecheck = scripts.and_then(|s| s.get("typecheck")).is_some();
                let has_lint = scripts.and_then(|s| s.get("lint")).is_some();
                let has_real_test = scripts
                    .and_then(|s| s.get("test"))
                    .and_then(Value::as_str)
                    .is_some_and(|s| !s.contains("no test specified"));
                let has_tsconfig = root.join("tsconfig.json").is_file();

                if has_build && wants("build") {
                    steps.push(PlannedStep {
                        id: "frontend:build".to_string(),
                        label: "npm run build".to_string(),
                        program: "npm".to_string(),
                        args: vec!["run".into(), "build".into()],
                        cwd: root.to_path_buf(),
                        needs_msvc: false,
                        kind: StepKind::FrontendBuild,
                    });
                }

                // Run explicit typecheck if requested, OR when no build script exists
                let explicit_tc = normalized_req.iter().any(|s| s == "typecheck");
                if explicit_tc || (!has_build && has_tsconfig && normalized_req.is_empty()) {
                    if has_typecheck {
                        steps.push(PlannedStep {
                            id: "frontend:typecheck".to_string(),
                            label: "npm run typecheck".to_string(),
                            program: "npm".to_string(),
                            args: vec!["run".into(), "typecheck".into()],
                            cwd: root.to_path_buf(),
                            needs_msvc: false,
                            kind: StepKind::FrontendTypecheck,
                        });
                    } else if has_tsconfig {
                        steps.push(PlannedStep {
                            id: "frontend:typecheck".to_string(),
                            label: "npx tsc --noEmit".to_string(),
                            program: "npx".to_string(),
                            args: vec!["tsc".into(), "--noEmit".into()],
                            cwd: root.to_path_buf(),
                            needs_msvc: false,
                            kind: StepKind::FrontendTypecheck,
                        });
                    }
                }

                if has_lint && normalized_req.iter().any(|s| s == "lint") {
                    steps.push(PlannedStep {
                        id: "frontend:lint".to_string(),
                        label: "npm run lint".to_string(),
                        program: "npm".to_string(),
                        args: vec!["run".into(), "lint".into()],
                        cwd: root.to_path_buf(),
                        needs_msvc: false,
                        kind: StepKind::FrontendLint,
                    });
                }

                if has_real_test && wants("test") {
                    steps.push(PlannedStep {
                        id: "frontend:test".to_string(),
                        label: "npm test".to_string(),
                        program: "npm".to_string(),
                        args: vec!["test".into()],
                        cwd: root.to_path_buf(),
                        needs_msvc: false,
                        kind: StepKind::FrontendTest,
                    });
                }
            }
        }
    }

    // 2. Rust / Tauri project
    let cargo_manifest = if root.join("Cargo.toml").is_file() {
        Some(root.join("Cargo.toml"))
    } else if root.join("src-tauri").join("Cargo.toml").is_file() {
        Some(root.join("src-tauri").join("Cargo.toml"))
    } else {
        None
    };

    if let Some(manifest) = cargo_manifest {
        let manifest_str = manifest.to_string_lossy().into_owned();
        if normalized_req.iter().any(|s| s == "check") {
            steps.push(PlannedStep {
                id: "rust:check".to_string(),
                label: "cargo check".to_string(),
                program: "cargo".to_string(),
                args: vec![
                    "check".into(),
                    "--manifest-path".into(),
                    manifest_str.clone(),
                    "--all-targets".into(),
                ],
                cwd: root.to_path_buf(),
                needs_msvc: true,
                kind: StepKind::CargoCheck,
            });
        }
        if wants("clippy") {
            steps.push(PlannedStep {
                id: "rust:clippy".to_string(),
                label: "cargo clippy".to_string(),
                program: "cargo".to_string(),
                args: vec![
                    "clippy".into(),
                    "--manifest-path".into(),
                    manifest_str.clone(),
                    "--all-targets".into(),
                    "--".into(),
                    "-D".into(),
                    "warnings".into(),
                ],
                cwd: root.to_path_buf(),
                needs_msvc: true,
                kind: StepKind::CargoClippy,
            });
        }
        if wants("test") {
            steps.push(PlannedStep {
                id: "rust:test".to_string(),
                label: "cargo test".to_string(),
                program: "cargo".to_string(),
                args: vec![
                    "test".into(),
                    "--manifest-path".into(),
                    manifest_str,
                    "--no-fail-fast".into(),
                ],
                cwd: root.to_path_buf(),
                needs_msvc: true,
                kind: StepKind::CargoTest,
            });
        }
    }

    // 3. Go project
    if root.join("go.mod").is_file() && wants("test") {
        steps.push(PlannedStep {
            id: "go:test".to_string(),
            label: "go test ./...".to_string(),
            program: "go".to_string(),
            args: vec!["test".into(), "./...".into()],
            cwd: root.to_path_buf(),
            needs_msvc: false,
            kind: StepKind::GoTest,
        });
    }

    // 4. Python project
    if (root.join("pyproject.toml").is_file() || root.join("pytest.ini").is_file()) && wants("test")
    {
        steps.push(PlannedStep {
            id: "python:test".to_string(),
            label: "pytest -q".to_string(),
            program: "pytest".to_string(),
            args: vec!["-q".into()],
            cwd: root.to_path_buf(),
            needs_msvc: false,
            kind: StepKind::PyTest,
        });
    }

    if steps.is_empty() {
        return Err(AppError::NotFound(format!(
            "Nenhuma etapa de verificação detectada em '{}' (esperado package.json, Cargo.toml, src-tauri/Cargo.toml, go.mod ou pyproject.toml).",
            root.display()
        )));
    }

    Ok(steps)
}

/// Runs safe, whitelisted project checks (`build`, `typecheck`, `clippy`, `check`, `test`, `lint`)
/// with automatic Windows MSVC + Cargo environment setup and compressed diagnostic output.
pub fn run_project_check(
    root: &Path,
    requested_steps: &[String],
    fail_fast: bool,
) -> AppResult<ProjectCheckReport> {
    if !root.is_dir() {
        return Err(AppError::NotFound(format!(
            "Diretório do projeto não encontrado: {}",
            root.display()
        )));
    }

    let planned = plan_project_steps(root, requested_steps)?;
    let any_msvc = planned.iter().any(|s| s.needs_msvc);
    let (env_map, msvc_loaded) = build_dev_env(any_msvc);

    let total_start = Instant::now();
    let mut results = Vec::with_capacity(planned.len());

    for step in planned {
        let step_start = Instant::now();
        let mut cmd = build_spawn_command(&step.program, &step.args, &step.cwd, &env_map);
        cmd.stdin(Stdio::null());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(CREATE_NO_WINDOW);
        }

        let out = cmd.output().map_err(|e| {
            AppError::Other(format!("Falha ao iniciar '{}': {e}", step.label))
        })?;

        let duration_ms = step_start.elapsed().as_millis() as u64;
        let exit_code = out.status.code().unwrap_or(1);
        let passed = out.status.success();

        let mut combined = String::from_utf8_lossy(&out.stdout).into_owned();
        let stderr = String::from_utf8_lossy(&out.stderr);
        if !stderr.is_empty() {
            if !combined.is_empty() && !combined.ends_with('\n') {
                combined.push('\n');
            }
            combined.push_str(&stderr);
        }

        let summary = if passed {
            extract_success_summary(step.kind, &combined)
        } else {
            format!("exit {exit_code}")
        };
        let diagnostics = if passed {
            None
        } else {
            Some(filter_failure_diagnostics(&combined))
        };

        let command_str = format!("{} {}", step.program, step.args.join(" "));
        results.push(CheckStepResult {
            id: step.id,
            label: step.label,
            command: command_str,
            passed,
            exit_code,
            duration_ms,
            summary,
            diagnostics,
        });

        if !passed && fail_fast {
            break;
        }
    }

    let passed_steps = results.iter().filter(|r| r.passed).count();
    let total_steps = results.len();
    let all_passed = passed_steps == total_steps;

    Ok(ProjectCheckReport {
        root: root.to_string_lossy().into_owned(),
        passed: all_passed,
        passed_steps,
        total_steps,
        total_duration_ms: total_start.elapsed().as_millis() as u64,
        msvc_loaded,
        steps: results,
    })
}

/// Formats a `ProjectCheckReport` into ultra-compact plain text suitable for MCP & CLI.
pub fn format_project_check_text(report: &ProjectCheckReport) -> String {
    let mut out = String::new();
    let status_word = if report.passed { "passed" } else { "FAILED" };
    let msvc = if report.msvc_loaded {
        " | msvc: active"
    } else {
        ""
    };
    let _ = writeln!(
        out,
        "# project_check: {} ({}/{} {} in {:.1}s{})",
        report.root,
        report.passed_steps,
        report.total_steps,
        status_word,
        report.total_duration_ms as f64 / 1000.0,
        msvc
    );
    for s in &report.steps {
        let tag = if s.passed { "ok" } else { "FAIL" };
        let _ = writeln!(
            out,
            "[{tag}] {} ({}) — {:.1}s | {}",
            s.id,
            s.label,
            s.duration_ms as f64 / 1000.0,
            s.summary
        );
        if let Some(diag) = &s.diagnostics {
            for line in diag.lines() {
                let _ = writeln!(out, "  {line}");
            }
        }
    }
    out.trim_end().to_string()
}

/// Builds `vellum-cli.exe` (and optionally `vellum.exe`) in release mode using auto-detected
/// MSVC + Cargo env, then rename-swaps `vellum-cli.exe` into `~/.config/vellum/bin/vellum-cli.exe`.
pub fn run_self_deploy(repo_root: &Path, include_gui: bool) -> AppResult<SelfDeployReport> {
    let manifest = repo_root.join("src-tauri").join("Cargo.toml");
    if !manifest.is_file() {
        return Err(AppError::NotFound(format!(
            "src-tauri/Cargo.toml não encontrado em '{}'. Execute na raiz do repositório Vellum.",
            repo_root.display()
        )));
    }

    let start = Instant::now();
    let (env_map, _) = build_dev_env(true);

    if include_gui {
        let mut tauri_cmd = build_spawn_command(
            "npx",
            &["tauri".into(), "build".into(), "--no-bundle".into()],
            repo_root,
            &env_map,
        );
        let status = tauri_cmd.status().map_err(|e| {
            AppError::Other(format!("Falha ao executar npx tauri build: {e}"))
        })?;
        if !status.success() {
            return Err(AppError::Other(format!(
                "npx tauri build --no-bundle falhou com código {}.",
                status.code().unwrap_or(1)
            )));
        }
    }

    let mut cargo_cmd = build_spawn_command(
        "cargo",
        &[
            "build".into(),
            "--manifest-path".into(),
            manifest.to_string_lossy().into_owned(),
            "--release".into(),
            "--bin".into(),
            "vellum-cli".into(),
        ],
        repo_root,
        &env_map,
    );
    let status = cargo_cmd.status().map_err(|e| {
        AppError::Other(format!("Falha ao executar cargo build --release --bin vellum-cli: {e}"))
    })?;
    if !status.success() {
        return Err(AppError::Other(format!(
            "Build release do vellum-cli falhou com código {}.",
            status.code().unwrap_or(1)
        )));
    }

    let built_cli = repo_root
        .join("src-tauri")
        .join("target")
        .join("release")
        .join("vellum-cli.exe");
    if !built_cli.is_file() {
        return Err(AppError::NotFound(format!(
            "Binário compilado não encontrado em '{}'.",
            built_cli.display()
        )));
    }

    let dst_dir = config_store::vellum_dir()?.join("bin");
    fs::create_dir_all(&dst_dir)?;
    let dst = dst_dir.join("vellum-cli.exe");
    // Opportunistically clean previously swapped binaries that are no longer locked
    if let Ok(entries) = fs::read_dir(&dst_dir) {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if name.starts_with("vellum-cli.old") && name.ends_with(".exe") {
                let _ = fs::remove_file(entry.path());
            }
        }
    }
    if dst.exists() {
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis())
            .unwrap_or(0);
        let old = dst_dir.join(format!("vellum-cli.old-{stamp}.exe"));
        let _ = fs::rename(&dst, &old);
    }
    fs::copy(&built_cli, &dst)?;

    Ok(SelfDeployReport {
        cli_deployed_path: dst.to_string_lossy().into_owned(),
        gui_built: include_gui,
        duration_ms: start.elapsed().as_millis() as u64,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn program_needs_msvc_detects_rust_and_cpp_toolchains() {
        assert!(program_needs_msvc("cargo"));
        assert!(program_needs_msvc("cargo.exe"));
        assert!(program_needs_msvc("C:\\Users\\x\\.cargo\\bin\\rustc.exe"));
        assert!(!program_needs_msvc("npm"));
        assert!(!program_needs_msvc("git"));
    }

    #[test]
    fn extract_success_summary_parses_cargo_test_and_vite_output() {
        let cargo_out = concat!(
            "running 75 tests\n",
            "test result: ok. 75 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out\n",
            "running 5 tests\n",
            "test result: ok. 5 passed; 0 failed; 1 ignored; 0 measured; 0 filtered out\n",
        );
        assert_eq!(
            extract_success_summary(StepKind::CargoTest, cargo_out),
            "80 passed, 0 failed, 1 ignored"
        );

        let vite_out = "transforming...\n✓ built in 3.84s\n";
        assert_eq!(
            extract_success_summary(StepKind::FrontendBuild, vite_out),
            "built in 3.84s"
        );
    }

    #[test]
    fn filter_failure_diagnostics_strips_compiling_and_passing_noise() {
        let noisy = concat!(
            "   Compiling vellum v0.9.5-beta.6\n",
            "test a::ok_one ... ok\n",
            "test b::ok_two ... ok\n",
            "error: unused import: `std::fs`\n",
            " --> src/lib.rs:1:5\n",
            "Finished `dev` profile\n",
        );
        let filtered = filter_failure_diagnostics(noisy);
        assert!(!filtered.contains("Compiling vellum"));
        assert!(!filtered.contains("... ok"));
        assert!(filtered.contains("error: unused import"));
        assert!(filtered.contains("--> src/lib.rs:1:5"));
    }

    #[test]
    fn plan_project_steps_detects_tauri_node_stack_and_rejects_unknown_step() {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("vellum-plan-{nanos}"));
        fs::create_dir_all(dir.join("src-tauri")).unwrap();
        fs::write(
            dir.join("package.json"),
            r#"{"scripts":{"build":"tsc && vite build"}}"#,
        )
        .unwrap();
        fs::write(dir.join("src-tauri/Cargo.toml"), "[package]\nname='x'\n").unwrap();

        let steps = plan_project_steps(&dir, &[]).expect("plan ok");
        let ids: Vec<&str> = steps.iter().map(|s| s.id.as_str()).collect();
        assert_eq!(ids, vec!["frontend:build", "rust:clippy", "rust:test"]);

        let err = plan_project_steps(&dir, &["rm -rf /".to_string()]).unwrap_err();
        assert!(matches!(err, AppError::Validation(_)));

        let _ = fs::remove_dir_all(&dir);
    }
}
