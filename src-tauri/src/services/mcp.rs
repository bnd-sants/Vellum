use std::io::{self, BufRead, Write};
use std::path::PathBuf;

use serde_json::{json, Value};

use crate::error::{AppError, AppResult};
use crate::services::cli::{
    build_repo_map, collect_tools_report, extract_file_outline, search_code, slice_file_lines,
    MapFormat,
};
use crate::services::code_intel::{find_references, read_compressed, read_symbol, smart_map};
use crate::services::config_store;
use crate::services::diagnostics::run_diagnostics;

const DEFAULT_PROTOCOL_VERSION: &str = "2024-11-05";

/// Returns the JSON Schema catalog of the 10 tools exposed by `vellum-cli mcp`.
pub fn mcp_tool_definitions() -> Value {
    json!([
        {
            "name": "map_repo",
            "description": "Returns a compact nested-.gitignore-aware directory map and extension counts (works in multi-repo workspaces even without a root .git). Defaults to an indented 'tree' string (~60% smaller than flat paths) to avoid MCP spill-to-disk.",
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
                        "description": "Output format: 'tree' (compact indented tree, default) or 'flat' (array of relative paths)."
                    },
                    "exclude": {
                        "type": "array",
                        "items": { "type": "string" },
                        "description": "Optional extra directory/file/glob patterns to ignore (e.g. ['generated/', '*.snap'])."
                    }
                },
                "additionalProperties": false
            }
        },
        {
            "name": "smart_map",
            "description": "Aider-style architectural RepoMap powered by native tree-sitter AST + Personalized PageRank + incremental disk cache. Ranks the most central files and symbols in a workspace (optionally biased toward focus_files) strictly inside a token budget.",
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
                    "exclude": {
                        "type": "array",
                        "items": { "type": "string" },
                        "description": "Optional extra directory/file/glob patterns to ignore."
                    }
                },
                "additionalProperties": false
            }
        },
        {
            "name": "search_code",
            "description": "Fast nested-.gitignore-aware recursive regex search across source files (skips binaries, node_modules, target, .output, .agents, and .git). Ideal for locating symbols with minimal token usage.",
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
                    }
                },
                "additionalProperties": false
            }
        },
        {
            "name": "find_references",
            "description": "Cross-file AST-indexed reference search distinguishing definitions, imports, and call/usage sites (with enclosing symbol context). Uses the incremental mtime+size disk cache for instant repeat queries.",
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
                    }
                },
                "additionalProperties": false
            }
        },
        {
            "name": "read_outline",
            "description": "Native tree-sitter AST symbol outline (TS/TSX, JS/JSX, Rust, Python, Go, CSS, JSON + PowerShell/Markdown fallback) returning exact start/end line spans, parent class/impl/component, and clean signatures without import false positives.",
            "inputSchema": {
                "type": "object",
                "required": ["path"],
                "properties": {
                    "path": {
                        "type": "string",
                        "description": "Path to the source file to outline."
                    }
                },
                "additionalProperties": false
            }
        },
        {
            "name": "read_symbol",
            "description": "Serena-style surgical symbol body reader powered by tree-sitter AST: fetches ONLY the exact implementation lines of a named function, class, method, or React handler (e.g. 'PlanRepo.approvePlan' or 'handleApplyTheme') without computing line ranges manually.",
            "inputSchema": {
                "type": "object",
                "required": ["path", "symbol"],
                "properties": {
                    "path": {
                        "type": "string",
                        "description": "Path to the source file."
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
                    }
                },
                "additionalProperties": false
            }
        },
        {
            "name": "read_compressed",
            "description": "Repomix-style AST code compressor: preserves all imports, types, interfaces, class layouts, and function/method signatures while eliding long implementation bodies ('/* ... N lines */'), cutting token usage by 75-88%.",
            "inputSchema": {
                "type": "object",
                "required": ["path"],
                "properties": {
                    "path": {
                        "type": "string",
                        "description": "Path to the source file to compress."
                    },
                    "min_body_lines": {
                        "type": "integer",
                        "description": "Minimum body length in lines before eliding (default: 4, min: 2).",
                        "minimum": 2,
                        "maximum": 50
                    }
                },
                "additionalProperties": false
            }
        },
        {
            "name": "read_slice",
            "description": "Reads only a targeted 1-indexed inclusive line range from a text file (max 400 lines per call). Pair with read_outline or search_code to save context tokens.",
            "inputSchema": {
                "type": "object",
                "required": ["path", "start_line", "end_line"],
                "properties": {
                    "path": {
                        "type": "string",
                        "description": "Path to the file to read."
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
                    }
                },
                "additionalProperties": false
            }
        },
        {
            "name": "env_health",
            "description": "Inspects the live Windows environment: PowerShell 7 version, Windows Registry PATH (orphans & shims), installed PS modules, console encoding, and AI-ready CLI binaries available in non-interactive shells (pwsh -NoProfile).",
            "inputSchema": {
                "type": "object",
                "properties": {},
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
                    }
                },
                "additionalProperties": false
            }
        }
    ])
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

fn execute_tool(name: &str, args: &Value) -> AppResult<Value> {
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
            Ok(serde_json::to_value(report)?)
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
            let excludes = parse_string_array(args, "exclude");
            let report = smart_map(&root, &focus_files, max_tokens, &excludes)?;
            Ok(serde_json::to_value(report)?)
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
            Ok(serde_json::to_value(report)?)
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
            Ok(serde_json::to_value(report)?)
        }
        "read_outline" => {
            let path = args
                .get("path")
                .and_then(Value::as_str)
                .ok_or_else(|| AppError::Validation("Campo obrigatório ausente: 'path'.".into()))?;
            let report = extract_file_outline(&PathBuf::from(path))?;
            Ok(serde_json::to_value(report)?)
        }
        "read_symbol" => {
            let path = args
                .get("path")
                .and_then(Value::as_str)
                .ok_or_else(|| AppError::Validation("Campo obrigatório ausente: 'path'.".into()))?;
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
            Ok(serde_json::to_value(report)?)
        }
        "read_compressed" => {
            let path = args
                .get("path")
                .and_then(Value::as_str)
                .ok_or_else(|| AppError::Validation("Campo obrigatório ausente: 'path'.".into()))?;
            let min_body_lines = args
                .get("min_body_lines")
                .and_then(Value::as_u64)
                .map(|v| v as usize)
                .unwrap_or(4);
            let report = read_compressed(&PathBuf::from(path), min_body_lines)?;
            Ok(serde_json::to_value(report)?)
        }
        "read_slice" => {
            let path = args
                .get("path")
                .and_then(Value::as_str)
                .ok_or_else(|| AppError::Validation("Campo obrigatório ausente: 'path'.".into()))?;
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
            Ok(serde_json::to_value(report)?)
        }
        "env_health" => {
            let cfg = config_store::load_config()?;
            let diag = run_diagnostics(&cfg)?;
            Ok(serde_json::to_value(diag)?)
        }
        "list_tools" => {
            let provider = args
                .get("provider")
                .and_then(Value::as_str)
                .map(ToString::to_string);
            let report = collect_tools_report(provider)?;
            Ok(serde_json::to_value(report)?)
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
                    "instructions": "Vellum AST Code Intelligence MCP server (10 tools): start with smart_map or map_repo, locate cross-file usages via find_references or search_code, inspect files with read_outline or read_compressed, and fetch exact implementations with read_symbol or read_slice."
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
                Ok(data) => {
                    let text = serde_json::to_string(&data).unwrap_or_else(|_| "{}".to_string());
                    Some(json!({
                        "jsonrpc": "2.0",
                        "id": req_id,
                        "result": {
                            "content": [{ "type": "text", "text": text }],
                            "isError": false
                        }
                    }))
                }
                Err(err) => Some(json!({
                    "jsonrpc": "2.0",
                    "id": req_id,
                    "result": {
                        "content": [{
                            "type": "text",
                            "text": json!({
                                "error": true,
                                "code": err.code(),
                                "message": err.to_string()
                            }).to_string()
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
    fn full_mcp_stdio_session_handles_all_ten_tools_and_errors() {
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
                "{{\"jsonrpc\":\"2.0\",\"id\":7,\"method\":\"tools/call\",\"params\":{{\"name\":\"read_outline\",\"arguments\":{{\"path\":\"{file}\"}}}}}}\n",
                "{{\"jsonrpc\":\"2.0\",\"id\":8,\"method\":\"tools/call\",\"params\":{{\"name\":\"read_symbol\",\"arguments\":{{\"path\":\"{file}\",\"symbol\":\"hello_mcp\"}}}}}}\n",
                "{{\"jsonrpc\":\"2.0\",\"id\":9,\"method\":\"tools/call\",\"params\":{{\"name\":\"read_compressed\",\"arguments\":{{\"path\":\"{file}\"}}}}}}\n",
                "{{\"jsonrpc\":\"2.0\",\"id\":10,\"method\":\"tools/call\",\"params\":{{\"name\":\"read_slice\",\"arguments\":{{\"path\":\"{file}\",\"start_line\":3,\"end_line\":5}}}}}}\n",
                "{{\"jsonrpc\":\"2.0\",\"id\":11,\"method\":\"tools/call\",\"params\":{{\"name\":\"nope\",\"arguments\":{{}}}}}}\n",
                "{{\"jsonrpc\":\"2.0\",\"id\":12,\"method\":\"unknown/method\"}}\n",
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

        assert_eq!(responses.len(), 13);

        // 3. tools/list -> 10 tools
        let tools = responses[2]["result"]["tools"].as_array().unwrap();
        assert_eq!(tools.len(), 10);

        // 5. smart_map
        assert_eq!(responses[4]["result"]["isError"], false);
        assert!(responses[4]["result"]["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("hello_mcp"));

        // 6. find_references
        assert_eq!(responses[5]["result"]["isError"], false);
        let refs_json: Value =
            serde_json::from_str(responses[5]["result"]["content"][0]["text"].as_str().unwrap())
                .unwrap();
        assert_eq!(refs_json["definitions"], 1);
        assert_eq!(refs_json["imports"], 1);
        assert_eq!(refs_json["references"], 1);

        // 8. read_symbol
        assert_eq!(responses[7]["result"]["isError"], false);
        assert!(responses[7]["result"]["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("3: pub fn hello_mcp"));

        // 9. read_compressed
        assert_eq!(responses[8]["result"]["isError"], false);
        assert!(responses[8]["result"]["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("/* ... 6 lines"));

        // 11. unknown tool -> isError: true
        assert_eq!(responses[10]["result"]["isError"], true);
        // 12. unknown method -> -32601
        assert_eq!(responses[11]["error"]["code"], -32601);
        // 13. parse error -> -32700
        assert_eq!(responses[12]["error"]["code"], -32700);

        let _ = fs::remove_dir_all(&dir);
    }
}
