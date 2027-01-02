use std::fs;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::error::{AppError, AppResult};
use crate::services::code_intel::parser::{
    detect_ast_language, extract_ast_symbols, ExtractedSymbol,
};

const MAX_SYMBOL_FILE_BYTES: u64 = 2 * 1024 * 1024;
const MAX_SYMBOL_BODY_LINES: usize = 400;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SymbolCandidate {
    pub kind: String,
    pub qualified_name: String,
    pub start_line: usize,
    pub end_line: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SymbolBodyReport {
    pub path: String,
    pub language: String,
    pub query: String,
    pub found: bool,
    pub ambiguous: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub symbol: Option<ExtractedSymbol>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lines: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub truncated: Option<bool>,
    #[serde(skip_serializing_if = "Vec::is_empty", default)]
    pub candidates: Vec<SymbolCandidate>,
}

/// Reads the exact AST span (`start_line..=end_line`) of a named symbol (e.g. `ClassName.method`
/// or `functionName`) without needing to compute line numbers manually.
pub fn read_symbol(path: &Path, query: &str, context_lines: usize) -> AppResult<SymbolBodyReport> {
    let trimmed_query = query.trim();
    if trimmed_query.is_empty() {
        return Err(AppError::Validation(
            "Informe o nome do símbolo para leitura (ex.: 'ClassName.method' ou 'handleApply')."
                .to_string(),
        ));
    }
    if !path.exists() {
        return Err(AppError::NotFound(format!(
            "Arquivo não encontrado: {}",
            path.display()
        )));
    }
    let meta = fs::metadata(path)?;
    if !meta.is_file() {
        return Err(AppError::Validation(format!(
            "O caminho '{}' não é um arquivo.",
            path.display()
        )));
    }
    if meta.len() > MAX_SYMBOL_FILE_BYTES {
        return Err(AppError::Validation(
            "Arquivo excede o limite de 2 MB para read_symbol.".to_string(),
        ));
    }

    let lang = detect_ast_language(path).ok_or_else(|| {
        AppError::Validation(format!(
            "Linguagem não suportada por AST tree-sitter em '{}'. Use read_outline + read_slice.",
            path.display()
        ))
    })?;

    let content = fs::read_to_string(path)?;
    let symbols = extract_ast_symbols(lang, &content)?;

    // Priority 1: exact qualified_name match
    let mut matches: Vec<&ExtractedSymbol> = symbols
        .iter()
        .filter(|s| s.qualified_name == trimmed_query)
        .collect();

    // Priority 2: exact simple name match
    if matches.is_empty() {
        matches = symbols.iter().filter(|s| s.name == trimmed_query).collect();
    }

    // Priority 3: case-insensitive match on qualified_name or name
    if matches.is_empty() {
        let lower = trimmed_query.to_ascii_lowercase();
        matches = symbols
            .iter()
            .filter(|s| {
                s.qualified_name.to_ascii_lowercase() == lower
                    || s.name.to_ascii_lowercase() == lower
            })
            .collect();
    }

    if matches.is_empty() {
        let lower = trimmed_query.to_ascii_lowercase();
        let suggestions: Vec<SymbolCandidate> = symbols
            .iter()
            .filter(|s| s.qualified_name.to_ascii_lowercase().contains(&lower))
            .take(10)
            .map(|s| SymbolCandidate {
                kind: s.kind.clone(),
                qualified_name: s.qualified_name.clone(),
                start_line: s.start_line,
                end_line: s.end_line,
            })
            .collect();

        return Ok(SymbolBodyReport {
            path: path.to_string_lossy().into_owned(),
            language: lang.as_str().to_string(),
            query: trimmed_query.to_string(),
            found: false,
            ambiguous: false,
            symbol: None,
            lines: None,
            truncated: None,
            candidates: suggestions,
        });
    }

    if matches.len() > 1 {
        let candidates = matches
            .iter()
            .map(|s| SymbolCandidate {
                kind: s.kind.clone(),
                qualified_name: s.qualified_name.clone(),
                start_line: s.start_line,
                end_line: s.end_line,
            })
            .collect();
        return Ok(SymbolBodyReport {
            path: path.to_string_lossy().into_owned(),
            language: lang.as_str().to_string(),
            query: trimmed_query.to_string(),
            found: false,
            ambiguous: true,
            symbol: None,
            lines: None,
            truncated: None,
            candidates,
        });
    }

    let sym = matches[0].clone();
    let all_lines: Vec<&str> = content.lines().collect();
    let total = all_lines.len();
    let ctx = context_lines.min(20);
    let start = sym.start_line.saturating_sub(ctx).max(1);
    let raw_end = (sym.end_line + ctx).min(total);
    let capped_end = raw_end.min(start + MAX_SYMBOL_BODY_LINES - 1);
    let truncated = capped_end < raw_end;

    let mut lines = Vec::new();
    if total > 0 && start <= capped_end {
        for (idx, line) in all_lines[start - 1..capped_end].iter().enumerate() {
            lines.push(format!("{}: {line}", start + idx));
        }
    }

    Ok(SymbolBodyReport {
        path: path.to_string_lossy().into_owned(),
        language: lang.as_str().to_string(),
        query: trimmed_query.to_string(),
        found: true,
        ambiguous: false,
        symbol: Some(sym),
        lines: Some(lines),
        truncated: Some(truncated),
        candidates: Vec::new(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn reads_exact_method_body_by_qualified_and_simple_name() {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let file = std::env::temp_dir().join(format!("vellum-sym-{nanos}.ts"));
        fs::write(
            &file,
            concat!(
                "export class PlanRepo {\n",
                "  async approvePlan(id: string) {\n",
                "    const ok = Boolean(id);\n",
                "    return ok;\n",
                "  }\n",
                "  async cancelPlan(id: string) {\n",
                "    return !id;\n",
                "  }\n",
                "}\n",
            ),
        )
        .unwrap();

        let res = read_symbol(&file, "PlanRepo.approvePlan", 0).unwrap();
        assert!(res.found);
        let lines = res.lines.unwrap();
        assert_eq!(lines.len(), 4);
        assert!(lines[0].contains("2:   async approvePlan"));
        assert!(lines[3].contains("5:   }"));

        let by_short = read_symbol(&file, "cancelPlan", 0).unwrap();
        assert!(by_short.found);
        assert_eq!(by_short.symbol.unwrap().start_line, 6);

        let _ = fs::remove_file(&file);
    }
}
