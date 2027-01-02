use std::fmt::Write as FmtWrite;
use std::io::{self, BufRead, Write};
use std::path::PathBuf;

use serde_json::{json, Value};

use crate::error::{AppError, AppResult};
use crate::services::cli::{
    build_repo_map, collect_tools_report, extract_file_outline, search_code, slice_file_lines,
    CliToolReport, CodeSearchReport, FileOutlineReport, FileSliceReport, MapFormat, RepoMapReport,
};
use crate::services::code_intel::compress::CompressedFileReport;
use crate::services::code_intel::index::ReferencesReport;
use crate::services::code_intel::pagerank::SmartMapReport;
use crate::services::code_intel::symbol::SymbolBodyReport;
use crate::services::code_intel::{find_references, read_compressed, read_symbol, smart_map};
use crate::services::config_store;
use crate::services::dev_runner::{format_project_check_text, run_project_check};
use crate::services::diagnostics::{run_diagnostics, EnvironmentDiagnostics};

const DEFAULT_PROTOCOL_VERSION: &str = "2024-11-05";
const MAX_BATCH_FILES: usize = 15;
const MAX_BATCH_OUTLINES: usize = 20;
const MAX_BATCH_SYMBOLS: usize = 20;
const MAX_BATCH_SLICES: usize = 15;

const MCP_SERVER_INSTRUCTIONS: &str = concat!(
    "Vellum AST Code Intelligence & Dev Runner MCP server (11 tools; default output is compact plain text to avoid spill-to-disk; pass output='json' for raw JSON).\n",
    "Recommended workflow: smart_map -> read_compressed/read_outline (batch) -> read_symbol/read_slice (batch) -> find_references/search_code -> project_check.\n",
    "Tools & key args:\n",
    "- smart_map({ path?, focus_files?, max_tokens?: 1500, include_scores?: false, exclude?, output? }): PageRank AST RepoMap inside token budget.\n",
    "- map_repo({ path?, max_depth?: 4, max_entries?: 300, format?: 'tree'|'flat', exclude?, output? }): nested-.gitignore directory tree.\n",
    "- find_references({ symbol, path?, max_results?: 100, exclude?, output? }): AST cross-file defs/reexports/imports/refs (skips strings/comments).\n",
    "- search_code({ pattern, path?, ignore_case?: false, max_matches?: 100, exclude?, output? }): fast regex search.\n",
    "- read_outline({ path? | paths?: string[], compact?: false, output? }): AST symbol spans for 1 file or batch (up to 20; pass compact=true on big batches to omit signatures).\n",
    "- read_compressed({ path? | paths?: string[], min_body_lines?: 4, output? }): elides long bodies (-75..95% tokens) for 1 file or batch (up to 15).\n",
    "- read_symbol({ (path, symbol, context_lines?) | targets?: [{path, symbol, context_lines?}], output? }): exact AST symbol bodies for 1 or batch (up to 20).\n",
    "- read_slice({ (path, start_line, end_line) | slices?: [{path, start_line, end_line}], output? }): exact line ranges for 1 or batch (up to 15).\n",
    "- project_check({ path?, steps?: ['build'|'typecheck'|'clippy'|'check'|'test'|'lint'], fail_fast?: true, output? }): auto-detects stack, injects Windows MSVC+Cargo env, runs whitelisted checks with noise-filtered compact output.\n",
    "- env_health({ output? }): Windows/pwsh/PATH/AI binaries health.\n",
    "- list_tools({ provider?, output? }): Vellum CLI catalog & installed versions."
);

fn output_schema_prop() -> Value {
    json!({
        "type": "string",
        "enum": ["text", "json"],
        "description": "Response format: 'text' (compact plain text, default, avoids MCP spill-to-disk) or 'json' (raw structured JSON)."
    })
}

/// Returns the JSON Schema catalog of the 10 tools exposed by `vellum-cli mcp`.
pub fn mcp_tool_definitions() -> Value {
    json!([
        {
            "name": "map_repo",
            "description": "Returns a compact nested-.gitignore-aware directory map and extension counts (works in multi-repo workspaces even without a root .git). Defaults to compact plain-text indented tree.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "path": {
                        "type": "string",
                        "description": "Root directory path to map. Defaults to current working directory."
                    },
                    "max_depth": {
                        "type": "integer",
                        "description": "Maximum directory depth (default: 4, max: 12).",
                        "minimum": 1,
                        "maximum": 12
                    },
                    "max_entries": {
                        "type": "integer",
                        "description": "Maximum entries returned (default: 300, max: 2000).",
                        "minimum": 1,
                        "maximum": 2000
                    },
                    "format": {
                        "type": "string",
                        "enum": ["tree", "flat"],
                        "description": "Tree layout: 'tree' (compact indented tree, default) or 'flat' (relative paths)."
                    },
                    "exclude": {
                        "type": "array",
                        "items": { "type": "string" },
                        "description": "Optional extra directory/file/glob patterns to ignore (e.g. ['generated/', '*.snap'])."
                    },
                    "output": output_schema_prop()
                },
                "additionalProperties": false
            }
        },
        {
            "name": "smart_map",
            "description": "Aider-style architectural RepoMap powered by native tree-sitter AST + Personalized PageRank + incremental disk cache. Ranks central code files/symbols (excluding JSON/CSS/lockfiles) inside a strict token budget.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "path": {
                        "type": "string",
                        "description": "Root directory path to map. Defaults to current working directory."
                    },
                    "focus_files": {
                        "type": "array",
                        "items": { "type": "string" },
                        "description": "Optional relative file paths currently being edited or investigated to bias Personalized PageRank."
                    },
                    "max_tokens": {
                        "type": "integer",
                        "description": "Strict token budget for the returned architectural skeleton (default: 1500, range: 200..8000).",
                        "minimum": 200,
                        "maximum": 8000
                    },
                    "include_scores": {
                        "type": "boolean",
                        "description": "Include numeric PageRank file scores (default: false to keep payload compact)."
                    },
                    "exclude": {
                        "type": "array",
                        "items": { "type": "string" },
                        "description": "Optional extra directory/file/glob patterns to ignore."
                    },
                    "output": output_schema_prop()
                },
                "additionalProperties": false
            }
        },
        {
            "name": "search_code",
            "description": "Fast nested-.gitignore-aware recursive regex search across source files (skips binaries, node_modules, target, .output, .agents, and .git). Returns compact file:line: text lines by default.",
            "inputSchema": {
                "type": "object",
                "required": ["pattern"],
                "properties": {
                    "pattern": {
                        "type": "string",
                        "description": "Regular expression or literal string to search for."
                    },
                    "path": {
                        "type": "string",
                        "description": "Directory or file path to search. Defaults to current working directory."
                    },
                    "ignore_case": {
                        "type": "boolean",
                        "description": "Case-insensitive matching (default: false)."
                    },
                    "max_matches": {
                        "type": "integer",
                        "description": "Maximum matches returned (default: 100, max: 500).",
                        "minimum": 1,
                        "maximum": 500
                    },
                    "exclude": {
                        "type": "array",
                        "items": { "type": "string" },
                        "description": "Optional extra directory/file/glob patterns to ignore."
                    },
                    "output": output_schema_prop()
                },
                "additionalProperties": false
            }
        },
        {
            "name": "find_references",
            "description": "Cross-file pure tree-sitter AST reference search distinguishing definitions, reexports, imports, and call/usage sites while skipping strings and comments. Uses the incremental mtime+size disk cache.",
            "inputSchema": {
                "type": "object",
                "required": ["symbol"],
                "properties": {
                    "symbol": {
                        "type": "string",
                        "description": "Symbol name or qualified name (e.g. 'approvePlan' or 'PlanRepo.approvePlan')."
                    },
                    "path": {
                        "type": "string",
                        "description": "Workspace root directory. Defaults to current working directory."
                    },
                    "max_results": {
                        "type": "integer",
                        "description": "Maximum references returned (default: 100, max: 500).",
                        "minimum": 1,
                        "maximum": 500
                    },
                    "exclude": {
                        "type": "array",
                        "items": { "type": "string" },
                        "description": "Optional extra directory/file/glob patterns to ignore."
                    },
                    "output": output_schema_prop()
                },
                "additionalProperties": false
            }
        },
        {
            "name": "read_outline",
            "description": "Native tree-sitter AST symbol outline (TS/TSX, JS/JSX, Rust, Python, Go, CSS, JSON + PowerShell/Markdown fallback) with exact line spans and parent names. Pass 'path' for 1 file or 'paths' for batch (up to 20 files).",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "path": {
                        "type": "string",
                        "description": "Single source file path to outline."
                    },
                    "paths": {
                        "type": "array",
                        "items": { "type": "string" },
                        "description": "Batch list of source file paths to outline in one call (up to 20)."
                    },
                    "compact": {
                        "type": "boolean",
                        "description": "Omit '| signature' column in text output (default: false; recommended for large batches of 10-20 files to stay under 10 KB inline)."
                    },
                    "output": output_schema_prop()
                },
                "additionalProperties": false
            }
        },
        {
            "name": "read_symbol",
            "description": "Surgical tree-sitter AST symbol body reader: fetches ONLY the exact implementation lines of named functions/classes/methods. Pass 'path'+'symbol' for 1 target, or 'targets' array for batch (up to 20 symbols in one call).",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "path": {
                        "type": "string",
                        "description": "Path to the source file (single-target mode)."
                    },
                    "symbol": {
                        "type": "string",
                        "description": "Qualified or simple symbol name (e.g. 'ClassName.methodName' or 'myFunction')."
                    },
                    "context_lines": {
                        "type": "integer",
                        "description": "Optional surrounding context lines before/after the symbol (default: 0, max: 20).",
                        "minimum": 0,
                        "maximum": 20
                    },
                    "targets": {
                        "type": "array",
                        "description": "Batch list of symbols to read in a single call (up to 20).",
                        "items": {
                            "type": "object",
                            "required": ["path", "symbol"],
                            "properties": {
                                "path": { "type": "string" },
                                "symbol": { "type": "string" },
                                "context_lines": {
                                    "type": "integer",
                                    "minimum": 0,
                                    "maximum": 20
                                }
                            },
                            "additionalProperties": false
                        }
                    },
                    "output": output_schema_prop()
                },
                "additionalProperties": false
            }
        },
        {
            "name": "read_compressed",
            "description": "Repomix-style AST code compressor: preserves imports, types, interfaces, class layouts, and signatures while eliding long bodies (-75..95% tokens). Pass 'path' for 1 file or 'paths' for batch (up to 15 files in one call).",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "path": {
                        "type": "string",
                        "description": "Single source file path to compress."
                    },
                    "paths": {
                        "type": "array",
                        "items": { "type": "string" },
                        "description": "Batch list of source file paths to compress in one call (up to 15)."
                    },
                    "min_body_lines": {
                        "type": "integer",
                        "description": "Minimum body length in lines before eliding (default: 4, min: 2).",
                        "minimum": 2,
                        "maximum": 50
                    },
                    "output": output_schema_prop()
                },
                "additionalProperties": false
            }
        },
        {
            "name": "read_slice",
            "description": "Reads targeted 1-indexed inclusive line ranges (max 400 lines per slice). Pass 'path'+'start_line'+'end_line' for 1 slice, or 'slices' array for batch (up to 15 slices in one call).",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "path": {
                        "type": "string",
                        "description": "Path to the file to read (single-slice mode)."
                    },
                    "start_line": {
                        "type": "integer",
                        "description": "First line to read (1-indexed, inclusive).",
                        "minimum": 1
                    },
                    "end_line": {
                        "type": "integer",
                        "description": "Last line to read (1-indexed, inclusive).",
                        "minimum": 1
                    },
                    "slices": {
                        "type": "array",
                        "description": "Batch list of line ranges to read in a single call (up to 15).",
                        "items": {
                            "type": "object",
                            "required": ["path", "start_line", "end_line"],
                            "properties": {
                                "path": { "type": "string" },
                                "start_line": { "type": "integer", "minimum": 1 },
                                "end_line": { "type": "integer", "minimum": 1 }
                            },
                            "additionalProperties": false
                        }
                    },
                    "output": output_schema_prop()
                },
                "additionalProperties": false
            }
        },
        {
            "name": "project_check",
            "description": "Auto-detects project stack (Node/TS/Vite, Rust/Tauri, Go, Python), automatically configures Windows MSVC (vcvars64.bat) + Cargo + Scoop PATH, runs safe whitelisted verification steps (build, typecheck, clippy, check, test, lint), and returns ultra-compact output (1-line summary on pass, noise-filtered errors on fail).",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "path": {
                        "type": "string",
                        "description": "Project root directory. Defaults to current working directory."
                    },
                    "steps": {
                        "type": "array",
                        "items": {
                            "type": "string",
                            "enum": ["build", "typecheck", "clippy", "check", "test", "lint"]
                        },
                        "description": "Optional subset of whitelisted steps to run. Defaults to auto-detected triad (e.g. build, clippy, test)."
                    },
                    "fail_fast": {
                        "type": "boolean",
                        "description": "Stop on first failing step (default: true)."
                    },
                    "output": output_schema_prop()
                },
                "additionalProperties": false
            }
        },
        {
            "name": "env_health",
            "description": "Inspects the live Windows environment: PowerShell 7 version, Windows Registry PATH (orphans & shims), installed PS modules, console encoding, and AI-ready CLI binaries in non-interactive shells.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "output": output_schema_prop()
                },
                "additionalProperties": false
            }
        },
        {
            "name": "list_tools",
            "description": "Lists the Vellum CLI catalog, installed versions, and AI Kit recommendation status for the active or specified provider ('scoop' or 'github').",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "provider": {
                        "type": "string",
                        "description": "Optional provider id ('scoop' or 'github'). Defaults to Vellum's configured active provider."
                    },
                    "output": output_schema_prop()
                },
                "additionalProperties": false
            }
        }
    ])
}

fn wants_json_output(args: &Value) -> bool {
    matches!(args.get("output").and_then(Value::as_str), Some("json"))
}

fn parse_string_array(args: &Value, key: &str) -> Vec<String> {
    args.get(key)
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(Value::as_str)
                .map(ToString::to_string)
                .collect()
        })
        .unwrap_or_default()
}

fn format_repo_map_text(report: &RepoMapReport) -> String {
    let mut out = String::new();
    let trunc = if report.truncated { ", truncated" } else { "" };
    let _ = writeln!(
        out,
        "# map_repo: {} (dirs: {}, files: {}, depth<={}{})",
        report.root, report.total_dirs, report.total_files, report.max_depth, trunc
    );
    if !report.extensions.is_empty() {
        let mut exts: Vec<(&String, &usize)> = report.extensions.iter().collect();
        exts.sort_by(|a, b| b.1.cmp(a.1).then_with(|| a.0.cmp(b.0)));
        let summary: Vec<String> = exts
            .into_iter()
            .take(12)
            .map(|(k, v)| format!("{k}={v}"))
            .collect();
        let _ = writeln!(out, "# ext: {}", summary.join(" "));
    }
    if let Some(tree) = &report.tree {
        out.push_str(tree);
    } else if let Some(entries) = &report.entries {
        out.push_str(&entries.join("\n"));
    }
    out.trim_end().to_string()
}

fn format_smart_map_text(report: &SmartMapReport) -> String {
    let mut out = String::new();
    let _ = writeln!(
        out,
        "# smart_map: {} ({}/{} files | ~{}/{} tok | cache: {} hit, {} parsed)",
        report.root,
        report.included_files,
        report.indexed_files,
        report.estimated_tokens,
        report.max_tokens,
        report.cache_hits,
        report.reparsed_files
    );
    out.push_str(&report.map);
    if let Some(top_files) = &report.top_files {
        if !top_files.is_empty() {
            out.push_str("\n\n## scores\n");
            for f in top_files {
                let _ = writeln!(out, "{:.4} {}", f.score, f.path);
            }
        }
    }
    out.trim_end().to_string()
}

fn format_search_code_text(report: &CodeSearchReport) -> String {
    let mut out = String::new();
    let trunc = if report.truncated { ", truncated" } else { "" };
    let _ = writeln!(
        out,
        "# search_code: \"{}\" in {} ({} matches{})",
        report.pattern, report.root, report.total_matches, trunc
    );
    for m in &report.matches {
        let _ = writeln!(out, "{}:{}: {}", m.file, m.line, m.text);
    }
    out.trim_end().to_string()
}

fn format_references_text(report: &ReferencesReport) -> String {
    let mut out = String::new();
    let trunc = if report.truncated { ", truncated" } else { "" };
    let _ = writeln!(
        out,
        "# find_references: {} in {} ({} total: {} def, {} reexport, {} import, {} ref | cache: {} hit, {} parsed{})",
        report.symbol,
        report.root,
        report.total_matches,
        report.definitions,
        report.reexports,
        report.imports,
        report.references,
        report.cache_hits,
        report.reparsed_files,
        trunc
    );
    for m in &report.matches {
        let tag = match m.kind.as_str() {
            "definition" => "def",
            "reexport" => "reexport",
            "import" => "import",
            _ => "ref",
        };
        if let Some(enc) = &m.enclosing_symbol {
            let _ = writeln!(out, "[{tag}] {}:{} (in {enc}) | {}", m.file, m.line, m.text);
        } else {
            let _ = writeln!(out, "[{tag}] {}:{} | {}", m.file, m.line, m.text);
        }
    }
    out.trim_end().to_string()
}

fn format_outline_text(report: &FileOutlineReport, compact: bool) -> String {
    let mut out = String::new();
    let _ = writeln!(
        out,
        "# outline: {} ({}, {} lines, {} symbols)",
        report.path,
        report.language,
        report.total_lines,
        report.symbols.len()
    );
    for s in &report.symbols {
        let span = match s.end_line {
            Some(end) if end > s.line => format!("L{}-L{end}", s.line),
            _ => format!("L{}", s.line),
        };
        let qname = match &s.parent {
            Some(p) if !p.is_empty() => format!("{p}.{}", s.name),
            _ => s.name.clone(),
        };
        if compact {
            let _ = writeln!(out, "{span} [{}] {qname}", s.kind);
        } else {
            let _ = writeln!(out, "{span} [{}] {qname} | {}", s.kind, s.signature);
        }
    }
    out.trim_end().to_string()
}

fn format_symbol_text(report: &SymbolBodyReport) -> String {
    let mut out = String::new();
    if report.found {
        if let Some(sym) = &report.symbol {
            let trunc = if report.truncated == Some(true) {
                ", truncated"
            } else {
                ""
            };
            let _ = writeln!(
                out,
                "# symbol: {} [{}] ({}:L{}-L{}, {}{})",
                sym.qualified_name,
                sym.kind,
                report.path,
                sym.start_line,
                sym.end_line,
                report.language,
                trunc
            );
        }
        if let Some(lines) = &report.lines {
            out.push_str(&lines.join("\n"));
        }
    } else if report.ambiguous {
        let _ = writeln!(
            out,
            "# symbol: {} ({}, {}) — AMBIGUOUS ({} matches):",
            report.query,
            report.path,
            report.language,
            report.candidates.len()
        );
        for c in &report.candidates {
            let _ = writeln!(
                out,
                "- [{}] {} (L{}-L{})",
                c.kind, c.qualified_name, c.start_line, c.end_line
            );
        }
    } else {
        let _ = writeln!(
            out,
            "# symbol: {} ({}, {}) — NOT FOUND",
            report.query, report.path, report.language
        );
        if !report.candidates.is_empty() {
            out.push_str("Did you mean:\n");
            for c in &report.candidates {
                let _ = writeln!(
                    out,
                    "- [{}] {} (L{}-L{})",
                    c.kind, c.qualified_name, c.start_line, c.end_line
                );
            }
        }
    }
    out.trim_end().to_string()
}

fn format_compressed_text(report: &CompressedFileReport) -> String {
    let mut out = String::new();
    let _ = writeln!(
        out,
        "# compressed: {} ({}, {}->{} lines, -{}%, {} blocks)",
        report.path,
        report.language,
        report.original_lines,
        report.compressed_lines,
        report.saved_pct,
        report.elided_blocks
    );
    out.push_str(&report.content);
    out.trim_end().to_string()
}

fn format_slice_text(report: &FileSliceReport) -> String {
    let mut out = String::new();
    let _ = writeln!(
        out,
        "# slice: {}:L{}-L{} (of {} lines)",
        report.path, report.start_line, report.end_line, report.total_lines
    );
    out.push_str(&report.lines.join("\n"));
    out.trim_end().to_string()
}

fn format_env_health_text(diag: &EnvironmentDiagnostics) -> String {
    let mut out = String::new();
    let pwsh = diag.pwsh_version.as_deref().unwrap_or("missing");
    let ai_total = diag.ai_ready_binaries.len() + diag.ai_missing_binaries.len();
    let _ = writeln!(
        out,
        "# env_health (pwsh {} | console: {} | utf8: {} | ai_ready: {}/{} | path_orphans: {})",
        pwsh,
        diag.console_encoding,
        diag.utf8_output_ready,
        diag.ai_ready_binaries.len(),
        ai_total,
        diag.orphaned_path_entries.len()
    );
    for c in &diag.checks {
        let _ = writeln!(out, "- [{}] {}: {}", c.status, c.label, c.detail);
    }
    if !diag.ai_missing_binaries.is_empty() {
        let _ = writeln!(out, "ai_missing: {}", diag.ai_missing_binaries.join(", "));
    }
    if !diag.orphaned_path_entries.is_empty() {
        let _ = writeln!(
            out,
            "path_orphans: {}",
            diag.orphaned_path_entries.join("; ")
        );
    }
    out.trim_end().to_string()
}

fn format_tools_text(report: &CliToolReport) -> String {
    let mut out = String::new();
    let _ = writeln!(
        out,
        "# tools (provider: {} | {}/{} installed)",
        report.provider, report.installed_count, report.total_catalog
    );
    for t in &report.tools {
        let state = if t.installed { "installed" } else { "missing" };
        let ver = t.version.as_deref().unwrap_or("-");
        let ai = if t.ai_recommended { ", ai" } else { "" };
        let _ = writeln!(out, "[{state}] {} {ver} ({}{ai})", t.id, t.category);
    }
    out.trim_end().to_string()
}

fn execute_tool(name: &str, args: &Value) -> AppResult<String> {
    let json_mode = wants_json_output(args);

    match name {
        "map_repo" => {
            let root = args
                .get("path")
                .and_then(Value::as_str)
                .filter(|s| !s.trim().is_empty())
                .map(PathBuf::from)
                .unwrap_or_else(|| std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")));
            let max_depth = args
                .get("max_depth")
                .and_then(Value::as_u64)
                .map(|v| (v as usize).clamp(1, 12))
                .unwrap_or(4);
            let max_entries = args
                .get("max_entries")
                .and_then(Value::as_u64)
                .map(|v| (v as usize).clamp(1, 2000))
                .unwrap_or(300);
            let format = match args.get("format").and_then(Value::as_str) {
                Some("flat") => MapFormat::Flat,
                _ => MapFormat::Tree,
            };
            let excludes = parse_string_array(args, "exclude");
            let report = build_repo_map(&root, max_depth, max_entries, format, &excludes)?;
            if json_mode {
                Ok(serde_json::to_string(&report)?)
            } else {
                Ok(format_repo_map_text(&report))
            }
        }
        "smart_map" => {
            let root = args
                .get("path")
                .and_then(Value::as_str)
                .filter(|s| !s.trim().is_empty())
                .map(PathBuf::from)
                .unwrap_or_else(|| std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")));
            let focus_files = parse_string_array(args, "focus_files");
            let max_tokens = args
                .get("max_tokens")
                .and_then(Value::as_u64)
                .map(|v| v as usize);
            let include_scores = args
                .get("include_scores")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            let excludes = parse_string_array(args, "exclude");
            let report = smart_map(&root, &focus_files, max_tokens, include_scores, &excludes)?;
            if json_mode {
                Ok(serde_json::to_string(&report)?)
            } else {
                Ok(format_smart_map_text(&report))
            }
        }
        "search_code" => {
            let pattern = args
                .get("pattern")
                .and_then(Value::as_str)
                .ok_or_else(|| AppError::Validation("Campo obrigatório ausente: 'pattern'.".into()))?;
            let root = args
                .get("path")
                .and_then(Value::as_str)
                .filter(|s| !s.trim().is_empty())
                .map(PathBuf::from)
                .unwrap_or_else(|| std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")));
            let ignore_case = args
                .get("ignore_case")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            let max_matches = args
                .get("max_matches")
                .and_then(Value::as_u64)
                .map(|v| (v as usize).clamp(1, 500))
                .unwrap_or(100);
            let excludes = parse_string_array(args, "exclude");
            let report = search_code(&root, pattern, ignore_case, max_matches, &excludes)?;
            if json_mode {
                Ok(serde_json::to_string(&report)?)
            } else {
                Ok(format_search_code_text(&report))
            }
        }
        "find_references" => {
            let symbol = args
                .get("symbol")
                .and_then(Value::as_str)
                .ok_or_else(|| AppError::Validation("Campo obrigatório ausente: 'symbol'.".into()))?;
            let root = args
                .get("path")
                .and_then(Value::as_str)
                .filter(|s| !s.trim().is_empty())
                .map(PathBuf::from)
                .unwrap_or_else(|| std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")));
            let max_results = args
                .get("max_results")
                .and_then(Value::as_u64)
                .map(|v| (v as usize).clamp(1, 500))
                .unwrap_or(100);
            let excludes = parse_string_array(args, "exclude");
            let report = find_references(&root, symbol, max_results, &excludes)?;
            if json_mode {
                Ok(serde_json::to_string(&report)?)
            } else {
                Ok(format_references_text(&report))
            }
        }
        "read_outline" => {
            let compact = args
                .get("compact")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            let batch = parse_string_array(args, "paths");
            if !batch.is_empty() {
                if batch.len() > MAX_BATCH_OUTLINES {
                    return Err(AppError::Validation(format!(
                        "Limite de lote excedido em read_outline: máximo {MAX_BATCH_OUTLINES} arquivos por chamada."
                    )));
                }
                if json_mode {
                    let items: Vec<Value> = batch
                        .iter()
                        .map(|p| match extract_file_outline(&PathBuf::from(p)) {
                            Ok(r) => serde_json::to_value(r).unwrap_or_else(|_| json!({})),
                            Err(e) => json!({ "path": p, "error": e.to_string() }),
                        })
                        .collect();
                    return Ok(serde_json::to_string(&json!({ "items": items }))?);
                }
                let sections: Vec<String> = batch
                    .iter()
                    .map(|p| match extract_file_outline(&PathBuf::from(p)) {
                        Ok(r) => format_outline_text(&r, compact),
                        Err(e) => format!("# outline: {p} — ERROR: {e}"),
                    })
                    .collect();
                return Ok(sections.join("\n\n"));
            }

            let path = args.get("path").and_then(Value::as_str).ok_or_else(|| {
                AppError::Validation("Informe 'path' ou 'paths' em read_outline.".into())
            })?;
            let report = extract_file_outline(&PathBuf::from(path))?;
            if json_mode {
                Ok(serde_json::to_string(&report)?)
            } else {
                Ok(format_outline_text(&report, compact))
            }
        }
        "read_symbol" => {
            if let Some(targets) = args.get("targets").and_then(Value::as_array) {
                if targets.is_empty() {
                    return Err(AppError::Validation(
                        "O array 'targets' em read_symbol não pode estar vazio.".into(),
                    ));
                }
                if targets.len() > MAX_BATCH_SYMBOLS {
                    return Err(AppError::Validation(format!(
                        "Limite de lote excedido em read_symbol: máximo {MAX_BATCH_SYMBOLS} símbolos por chamada."
                    )));
                }
                let default_ctx = args
                    .get("context_lines")
                    .and_then(Value::as_u64)
                    .map(|v| v as usize)
                    .unwrap_or(0);

                if json_mode {
                    let mut items = Vec::with_capacity(targets.len());
                    for t in targets {
                        let p = t.get("path").and_then(Value::as_str).unwrap_or("");
                        let s = t.get("symbol").and_then(Value::as_str).unwrap_or("");
                        let ctx = t
                            .get("context_lines")
                            .and_then(Value::as_u64)
                            .map(|v| v as usize)
                            .unwrap_or(default_ctx);
                        match read_symbol(&PathBuf::from(p), s, ctx) {
                            Ok(r) => items.push(serde_json::to_value(r).unwrap_or_else(|_| json!({}))),
                            Err(e) => items.push(json!({ "path": p, "symbol": s, "error": e.to_string() })),
                        }
                    }
                    return Ok(serde_json::to_string(&json!({ "items": items }))?);
                }

                let mut sections = Vec::with_capacity(targets.len());
                for t in targets {
                    let p = t.get("path").and_then(Value::as_str).unwrap_or("");
                    let s = t.get("symbol").and_then(Value::as_str).unwrap_or("");
                    let ctx = t
                        .get("context_lines")
                        .and_then(Value::as_u64)
                        .map(|v| v as usize)
                        .unwrap_or(default_ctx);
                    match read_symbol(&PathBuf::from(p), s, ctx) {
                        Ok(r) => sections.push(format_symbol_text(&r)),
                        Err(e) => sections.push(format!("# symbol: {s} ({p}) — ERROR: {e}")),
                    }
                }
                return Ok(sections.join("\n\n"));
            }

            let path = args.get("path").and_then(Value::as_str).ok_or_else(|| {
                AppError::Validation("Informe 'path'+'symbol' ou 'targets' em read_symbol.".into())
            })?;
            let symbol = args
                .get("symbol")
                .and_then(Value::as_str)
                .ok_or_else(|| AppError::Validation("Campo obrigatório ausente: 'symbol'.".into()))?;
            let context_lines = args
                .get("context_lines")
                .and_then(Value::as_u64)
                .map(|v| v as usize)
                .unwrap_or(0);
            let report = read_symbol(&PathBuf::from(path), symbol, context_lines)?;
            if json_mode {
                Ok(serde_json::to_string(&report)?)
            } else {
                Ok(format_symbol_text(&report))
            }
        }
        "read_compressed" => {
            let min_body_lines = args
                .get("min_body_lines")
                .and_then(Value::as_u64)
                .map(|v| v as usize)
                .unwrap_or(4);

            let batch = parse_string_array(args, "paths");
            if !batch.is_empty() {
                if batch.len() > MAX_BATCH_FILES {
                    return Err(AppError::Validation(format!(
                        "Limite de lote excedido em read_compressed: máximo {MAX_BATCH_FILES} arquivos por chamada."
                    )));
                }
                if json_mode {
                    let items: Vec<Value> = batch
                        .iter()
                        .map(|p| match read_compressed(&PathBuf::from(p), min_body_lines) {
                            Ok(r) => serde_json::to_value(r).unwrap_or_else(|_| json!({})),
                            Err(e) => json!({ "path": p, "error": e.to_string() }),
                        })
                        .collect();
                    return Ok(serde_json::to_string(&json!({ "items": items }))?);
                }
                let sections: Vec<String> = batch
                    .iter()
                    .map(|p| match read_compressed(&PathBuf::from(p), min_body_lines) {
                        Ok(r) => format_compressed_text(&r),
                        Err(e) => format!("# compressed: {p} — ERROR: {e}"),
                    })
                    .collect();
                return Ok(sections.join("\n\n"));
            }

            let path = args.get("path").and_then(Value::as_str).ok_or_else(|| {
                AppError::Validation("Informe 'path' ou 'paths' em read_compressed.".into())
            })?;
            let report = read_compressed(&PathBuf::from(path), min_body_lines)?;
            if json_mode {
                Ok(serde_json::to_string(&report)?)
            } else {
                Ok(format_compressed_text(&report))
            }
        }
        "read_slice" => {
            if let Some(slices) = args.get("slices").and_then(Value::as_array) {
                if slices.is_empty() {
                    return Err(AppError::Validation(
                        "O array 'slices' em read_slice não pode estar vazio.".into(),
                    ));
                }
                if slices.len() > MAX_BATCH_SLICES {
                    return Err(AppError::Validation(format!(
                        "Limite de lote excedido em read_slice: máximo {MAX_BATCH_SLICES} trechos por chamada."
                    )));
                }
                if json_mode {
                    let mut items = Vec::with_capacity(slices.len());
                    for s in slices {
                        let p = s.get("path").and_then(Value::as_str).unwrap_or("");
                        let start = s.get("start_line").and_then(Value::as_u64).unwrap_or(1) as usize;
                        let end = s.get("end_line").and_then(Value::as_u64).unwrap_or(start as u64) as usize;
                        match slice_file_lines(&PathBuf::from(p), start, end) {
                            Ok(r) => items.push(serde_json::to_value(r).unwrap_or_else(|_| json!({}))),
                            Err(e) => items.push(json!({ "path": p, "start_line": start, "end_line": end, "error": e.to_string() })),
                        }
                    }
                    return Ok(serde_json::to_string(&json!({ "items": items }))?);
                }
                let mut sections = Vec::with_capacity(slices.len());
                for s in slices {
                    let p = s.get("path").and_then(Value::as_str).unwrap_or("");
                    let start = s.get("start_line").and_then(Value::as_u64).unwrap_or(1) as usize;
                    let end = s.get("end_line").and_then(Value::as_u64).unwrap_or(start as u64) as usize;
                    match slice_file_lines(&PathBuf::from(p), start, end) {
                        Ok(r) => sections.push(format_slice_text(&r)),
                        Err(e) => sections.push(format!("# slice: {p}:L{start}-L{end} — ERROR: {e}")),
                    }
                }
                return Ok(sections.join("\n\n"));
            }

            let path = args.get("path").and_then(Value::as_str).ok_or_else(|| {
                AppError::Validation(
                    "Informe 'path'+'start_line'+'end_line' ou 'slices' em read_slice.".into(),
                )
            })?;
            let start_line = args
                .get("start_line")
                .and_then(Value::as_u64)
                .ok_or_else(|| {
                    AppError::Validation("Campo obrigatório ausente: 'start_line'.".into())
                })? as usize;
            let end_line = args
                .get("end_line")
                .and_then(Value::as_u64)
                .ok_or_else(|| {
                    AppError::Validation("Campo obrigatório ausente: 'end_line'.".into())
                })? as usize;
            let report = slice_file_lines(&PathBuf::from(path), start_line, end_line)?;
            if json_mode {
                Ok(serde_json::to_string(&report)?)
            } else {
                Ok(format_slice_text(&report))
            }
        }
        "project_check" => {
            let root = args
                .get("path")
                .and_then(Value::as_str)
                .filter(|s| !s.trim().is_empty())
                .map(PathBuf::from)
                .unwrap_or_else(|| std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")));
            let steps = parse_string_array(args, "steps");
            let fail_fast = args
                .get("fail_fast")
                .and_then(Value::as_bool)
                .unwrap_or(true);
            let report = run_project_check(&root, &steps, fail_fast)?;
            if json_mode {
                Ok(serde_json::to_string(&report)?)
            } else {
                Ok(format_project_check_text(&report))
            }
        }
        "env_health" => {
            let cfg = config_store::load_config()?;
            let diag = run_diagnostics(&cfg)?;
            if json_mode {
                Ok(serde_json::to_string(&diag)?)
            } else {
                Ok(format_env_health_text(&diag))
            }
        }
        "list_tools" => {
            let provider = args
                .get("provider")
                .and_then(Value::as_str)
                .map(ToString::to_string);
            let report = collect_tools_report(provider)?;
            if json_mode {
                Ok(serde_json::to_string(&report)?)
            } else {
                Ok(format_tools_text(&report))
            }
        }
        other => Err(AppError::NotFound(format!(
            "Ferramenta MCP desconhecida: '{other}'."
        ))),
    }
}

/// Handles a single JSON-RPC 2.0 MCP message line.
/// Returns `Some(response)` for requests that expect a reply, or `None` for notifications.
pub fn handle_jsonrpc_message(raw_line: &str) -> Option<Value> {
    let trimmed = raw_line.trim();
    if trimmed.is_empty() {
        return None;
    }

    let req: Value = match serde_json::from_str(trimmed) {
        Ok(v) => v,
        Err(e) => {
            return Some(json!({
                "jsonrpc": "2.0",
                "id": Value::Null,
                "error": {
                    "code": -32700,
                    "message": format!("Parse error: {e}")
                }
            }));
        }
    };

    let id = req.get("id").cloned();
    let method = req.get("method").and_then(Value::as_str).unwrap_or("");
    let params = req.get("params").cloned().unwrap_or_else(|| json!({}));

    // Notifications (no `id`) never produce a JSON-RPC response.
    let req_id = id?;

    match method {
        "initialize" => {
            let client_ver = params
                .get("protocolVersion")
                .and_then(Value::as_str)
                .unwrap_or(DEFAULT_PROTOCOL_VERSION);
            Some(json!({
                "jsonrpc": "2.0",
                "id": req_id,
                "result": {
                    "protocolVersion": client_ver,
                    "capabilities": {
                        "tools": {
                            "listChanged": false
                        }
                    },
                    "serverInfo": {
                        "name": "vellum",
                        "version": env!("CARGO_PKG_VERSION")
                    },
                    "instructions": MCP_SERVER_INSTRUCTIONS
                }
            }))
        }
        "ping" => Some(json!({
            "jsonrpc": "2.0",
            "id": req_id,
            "result": {}
        })),
        "tools/list" => Some(json!({
            "jsonrpc": "2.0",
            "id": req_id,
            "result": {
                "tools": mcp_tool_definitions()
            }
        })),
        "tools/call" => {
            let tool_name = params.get("name").and_then(Value::as_str).unwrap_or("");
            let arguments = params
                .get("arguments")
                .cloned()
                .unwrap_or_else(|| json!({}));

            match execute_tool(tool_name, &arguments) {
                Ok(text) => Some(json!({
                    "jsonrpc": "2.0",
                    "id": req_id,
                    "result": {
                        "content": [{ "type": "text", "text": text }],
                        "isError": false
                    }
                })),
                Err(err) => Some(json!({
                    "jsonrpc": "2.0",
                    "id": req_id,
                    "result": {
                        "content": [{
                            "type": "text",
                            "text": format!("ERROR [{}]: {}", err.code(), err)
                        }],
                        "isError": true
                    }
                })),
            }
        }
        "resources/list" => Some(json!({
            "jsonrpc": "2.0",
            "id": req_id,
            "result": { "resources": [] }
        })),
        "prompts/list" => Some(json!({
            "jsonrpc": "2.0",
            "id": req_id,
            "result": { "prompts": [] }
        })),
        other => Some(json!({
            "jsonrpc": "2.0",
            "id": req_id,
            "error": {
                "code": -32601,
                "message": format!("Method not found: {other}")
            }
        })),
    }
}

/// Runs the MCP server loop over arbitrary `BufRead` / `Write` streams (testable & pure).
pub fn serve_stdio_streams<R: BufRead, W: Write>(reader: R, mut writer: W) -> AppResult<()> {
    for line_res in reader.lines() {
        let line = match line_res {
            Ok(l) => l,
            Err(e) if e.kind() == io::ErrorKind::BrokenPipe => break,
            Err(e) => return Err(AppError::Io(e)),
        };

        if let Some(resp) = handle_jsonrpc_message(&line) {
            let encoded = serde_json::to_string(&resp)?;
            if let Err(e) = writer
                .write_all(encoded.as_bytes())
                .and_then(|()| writer.write_all(b"\n"))
                .and_then(|()| writer.flush())
            {
                if e.kind() == io::ErrorKind::BrokenPipe {
                    break;
                }
                return Err(AppError::Io(e));
            }
        }
    }
    Ok(())
}

/// Starts the Vellum MCP server on process `stdin` / `stdout`.
/// Exits cleanly on EOF so zero background daemon process ever remains alive.
pub fn run_mcp_stdio() -> AppResult<()> {
    let stdin = io::stdin();
    let stdout = io::stdout();
    serve_stdio_streams(stdin.lock(), stdout.lock())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::io::Cursor;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_workspace() -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("vellum-mcp-test-{nanos}"));
        fs::create_dir_all(dir.join("src")).unwrap();
        fs::write(
            dir.join("src/demo.rs"),
            concat!(
                "pub struct Alpha {}\n\n",
                "pub fn hello_mcp() -> &'static str {\n",
                "    let a = 1;\n",
                "    let b = 2;\n",
                "    let _ = a + b;\n",
                "    \"ok\"\n",
                "}\n",
            ),
        )
        .unwrap();
        fs::write(
            dir.join("src/caller.rs"),
            "use crate::demo::hello_mcp;\npub fn call_it() { let _ = hello_mcp(); }\n",
        )
        .unwrap();
        dir
    }

    #[test]
    fn full_mcp_stdio_session_handles_compact_text_json_and_errors() {
        let dir = temp_workspace();
        let dir_str = dir.to_string_lossy().replace('\\', "\\\\");
        let file_str = dir.join("src/demo.rs").to_string_lossy().replace('\\', "\\\\");

        let input = format!(
            concat!(
                "{{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"initialize\",\"params\":{{\"protocolVersion\":\"2024-11-05\"}}}}\n",
                "{{\"jsonrpc\":\"2.0\",\"method\":\"notifications/initialized\"}}\n",
                "{{\"jsonrpc\":\"2.0\",\"id\":2,\"method\":\"ping\"}}\n",
                "{{\"jsonrpc\":\"2.0\",\"id\":3,\"method\":\"tools/list\"}}\n",
                "{{\"jsonrpc\":\"2.0\",\"id\":4,\"method\":\"tools/call\",\"params\":{{\"name\":\"map_repo\",\"arguments\":{{\"path\":\"{dir}\"}}}}}}\n",
                "{{\"jsonrpc\":\"2.0\",\"id\":5,\"method\":\"tools/call\",\"params\":{{\"name\":\"smart_map\",\"arguments\":{{\"path\":\"{dir}\",\"max_tokens\":800}}}}}}\n",
                "{{\"jsonrpc\":\"2.0\",\"id\":6,\"method\":\"tools/call\",\"params\":{{\"name\":\"find_references\",\"arguments\":{{\"symbol\":\"hello_mcp\",\"path\":\"{dir}\"}}}}}}\n",
                "{{\"jsonrpc\":\"2.0\",\"id\":7,\"method\":\"tools/call\",\"params\":{{\"name\":\"find_references\",\"arguments\":{{\"symbol\":\"hello_mcp\",\"path\":\"{dir}\",\"output\":\"json\"}}}}}}\n",
                "{{\"jsonrpc\":\"2.0\",\"id\":8,\"method\":\"tools/call\",\"params\":{{\"name\":\"read_outline\",\"arguments\":{{\"path\":\"{file}\"}}}}}}\n",
                "{{\"jsonrpc\":\"2.0\",\"id\":9,\"method\":\"tools/call\",\"params\":{{\"name\":\"read_symbol\",\"arguments\":{{\"path\":\"{file}\",\"symbol\":\"hello_mcp\"}}}}}}\n",
                "{{\"jsonrpc\":\"2.0\",\"id\":10,\"method\":\"tools/call\",\"params\":{{\"name\":\"read_compressed\",\"arguments\":{{\"path\":\"{file}\"}}}}}}\n",
                "{{\"jsonrpc\":\"2.0\",\"id\":11,\"method\":\"tools/call\",\"params\":{{\"name\":\"read_slice\",\"arguments\":{{\"path\":\"{file}\",\"start_line\":3,\"end_line\":5}}}}}}\n",
                "{{\"jsonrpc\":\"2.0\",\"id\":12,\"method\":\"tools/call\",\"params\":{{\"name\":\"nope\",\"arguments\":{{}}}}}}\n",
                "{{\"jsonrpc\":\"2.0\",\"id\":13,\"method\":\"unknown/method\"}}\n",
                "not valid json\n"
            ),
            dir = dir_str,
            file = file_str
        );

        let mut out_bytes = Vec::new();
        serve_stdio_streams(Cursor::new(input.as_bytes()), &mut out_bytes).unwrap();
        let out_str = String::from_utf8(out_bytes).unwrap();
        let responses: Vec<Value> = out_str
            .lines()
            .map(|l| serde_json::from_str(l).expect("valid jsonrpc line"))
            .collect();

        assert_eq!(responses.len(), 14);

        // 1. initialize includes rich workflow + parameter instructions
        let instructions = responses[0]["result"]["instructions"].as_str().unwrap();
        assert!(instructions.contains("smart_map"));
        assert!(instructions.contains("targets"));
        assert!(instructions.contains("paths"));

        // 3. tools/list -> 11 tools
        let tools = responses[2]["result"]["tools"].as_array().unwrap();
        assert_eq!(tools.len(), 11);

        // 4. map_repo default compact text
        let map_text = responses[3]["result"]["content"][0]["text"].as_str().unwrap();
        assert!(map_text.starts_with("# map_repo:"));
        assert!(map_text.contains("demo.rs"));

        // 5. smart_map default compact text (not JSON-wrapped)
        let smart_text = responses[4]["result"]["content"][0]["text"].as_str().unwrap();
        assert!(smart_text.starts_with("# smart_map:"));
        assert!(smart_text.contains("hello_mcp"));

        // 6. find_references default compact text
        let refs_text = responses[5]["result"]["content"][0]["text"].as_str().unwrap();
        assert!(refs_text.starts_with("# find_references: hello_mcp"));
        assert!(refs_text.contains("[def]"));
        assert!(refs_text.contains("[import]"));
        assert!(refs_text.contains("[ref]"));

        // 7. find_references explicit output='json'
        let refs_json: Value =
            serde_json::from_str(responses[6]["result"]["content"][0]["text"].as_str().unwrap())
                .unwrap();
        assert_eq!(refs_json["definitions"], 1);
        assert_eq!(refs_json["imports"], 1);
        assert_eq!(refs_json["references"], 1);

        // 9. read_symbol compact text
        let sym_text = responses[8]["result"]["content"][0]["text"].as_str().unwrap();
        assert!(sym_text.starts_with("# symbol: hello_mcp"));
        assert!(sym_text.contains("3: pub fn hello_mcp"));

        // 10. read_compressed compact text
        let comp_text = responses[9]["result"]["content"][0]["text"].as_str().unwrap();
        assert!(comp_text.starts_with("# compressed:"));
        assert!(comp_text.contains("/* ... 6 lines"));

        // 11. read_slice compact text
        let slice_text = responses[10]["result"]["content"][0]["text"].as_str().unwrap();
        assert!(slice_text.starts_with("# slice:"));
        assert!(slice_text.contains("3: pub fn hello_mcp"));

        // 12. unknown tool -> isError: true
        assert_eq!(responses[11]["result"]["isError"], true);
        // 13. unknown method -> -32601
        assert_eq!(responses[12]["error"]["code"], -32601);
        // 14. parse error -> -32700
        assert_eq!(responses[13]["error"]["code"], -32700);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn mcp_batch_tools_handle_multiple_targets_and_partial_errors() {
        let dir = temp_workspace();
        let demo = dir.join("src/demo.rs").to_string_lossy().into_owned();
        let caller = dir.join("src/caller.rs").to_string_lossy().into_owned();
        let missing = dir.join("src/missing.rs").to_string_lossy().into_owned();

        // Batch read_outline (2 valid + 1 missing -> partial error kept inline)
        let out_outline = execute_tool(
            "read_outline",
            &json!({ "paths": [demo, caller, missing] }),
        )
        .unwrap();
        assert!(out_outline.contains("hello_mcp | "));
        assert!(out_outline.contains("call_it | "));
        assert!(out_outline.contains("ERROR:"));

        // Batch read_outline compact=true omits '| signature' column
        let out_outline_compact = execute_tool(
            "read_outline",
            &json!({ "paths": [demo, caller], "compact": true }),
        )
        .unwrap();
        assert!(out_outline_compact.contains("hello_mcp"));
        assert!(out_outline_compact.contains("call_it"));
        assert!(!out_outline_compact.contains(" | "));
        assert!(out_outline_compact.len() < out_outline.len());

        // Batch read_compressed
        let out_comp = execute_tool(
            "read_compressed",
            &json!({ "paths": [demo, caller] }),
        )
        .unwrap();
        assert!(out_comp.contains("# compressed:"));
        assert!(out_comp.contains("/* ... 6 lines"));
        assert!(out_comp.contains("pub fn call_it()"));

        // Batch read_symbol
        let out_sym = execute_tool(
            "read_symbol",
            &json!({
                "targets": [
                    { "path": demo, "symbol": "hello_mcp" },
                    { "path": caller, "symbol": "call_it" }
                ]
            }),
        )
        .unwrap();
        assert!(out_sym.contains("# symbol: hello_mcp"));
        assert!(out_sym.contains("# symbol: call_it"));

        // Batch read_slice
        let out_slice = execute_tool(
            "read_slice",
            &json!({
                "slices": [
                    { "path": demo, "start_line": 1, "end_line": 2 },
                    { "path": caller, "start_line": 1, "end_line": 2 }
                ]
            }),
        )
        .unwrap();
        assert!(out_slice.contains("1: pub struct Alpha"));
        assert!(out_slice.contains("1: use crate::demo::hello_mcp;"));

        let _ = fs::remove_dir_all(&dir);
    }
}
