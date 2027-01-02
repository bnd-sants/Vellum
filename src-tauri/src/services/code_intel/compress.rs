use std::fs;
use std::path::Path;

use serde::{Deserialize, Serialize};
use tree_sitter::Node;

use crate::error::{AppError, AppResult};
use crate::services::code_intel::parser::{detect_ast_language, parse_source, AstLanguage};

const MAX_COMPRESS_BYTES: u64 = 2 * 1024 * 1024;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CompressedFileReport {
    pub path: String,
    pub language: String,
    pub original_lines: usize,
    pub compressed_lines: usize,
    pub elided_blocks: usize,
    pub saved_pct: u8,
    pub content: String,
}

#[derive(Debug, Clone)]
struct ReplacementSpan {
    start_byte: usize,
    end_byte: usize,
    replacement: String,
}

fn collect_body_spans(
    node: Node<'_>,
    lang: AstLanguage,
    min_body_lines: usize,
    spans: &mut Vec<ReplacementSpan>,
) {
    let kind = node.kind();

    let body_node: Option<Node<'_>> = match lang {
        AstLanguage::TypeScript | AstLanguage::Tsx | AstLanguage::JavaScript => {
            if matches!(
                kind,
                "function_declaration"
                    | "generator_function_declaration"
                    | "method_definition"
                    | "arrow_function"
                    | "function_expression"
            ) {
                node.child_by_field_name("body")
                    .filter(|b| b.kind() == "statement_block")
            } else {
                None
            }
        }
        AstLanguage::Rust => {
            if kind == "function_item" {
                node.child_by_field_name("body")
                    .filter(|b| b.kind() == "block")
            } else {
                None
            }
        }
        AstLanguage::Python => {
            if kind == "function_definition" {
                node.child_by_field_name("body")
                    .filter(|b| b.kind() == "block")
            } else {
                None
            }
        }
        AstLanguage::Go => {
            if matches!(kind, "function_declaration" | "method_declaration") {
                node.child_by_field_name("body")
                    .filter(|b| b.kind() == "block")
            } else {
                None
            }
        }
        AstLanguage::Css | AstLanguage::Json => None,
    };

    if let Some(body) = body_node {
        let start_line = body.start_position().row + 1;
        let end_line = body.end_position().row + 1;
        let line_span = end_line.saturating_sub(start_line) + 1;
        if line_span >= min_body_lines {
            let replacement = match lang {
                AstLanguage::Python => {
                    let col = body.start_position().column;
                    let indent = " ".repeat(col);
                    format!("{indent}# ... {line_span} lines (L{start_line}-L{end_line})")
                }
                _ => format!("{{ /* ... {line_span} lines (L{start_line}-L{end_line}) */ }}"),
            };
            spans.push(ReplacementSpan {
                start_byte: body.start_byte(),
                end_byte: body.end_byte(),
                replacement,
            });
            // Do not recurse inside an already-elided body to keep spans non-overlapping.
            return;
        }
    }

    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        collect_body_spans(child, lang, min_body_lines, spans);
    }
}

/// Returns a Repomix-style AST-compressed skeleton of a source file, preserving imports,
/// types, interfaces, class layouts, and function/method signatures while collapsing long bodies.
pub fn read_compressed(path: &Path, min_body_lines: usize) -> AppResult<CompressedFileReport> {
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
    if meta.len() > MAX_COMPRESS_BYTES {
        return Err(AppError::Validation(
            "Arquivo excede o limite de 2 MB para compressão AST.".to_string(),
        ));
    }

    let lang = detect_ast_language(path).ok_or_else(|| {
        AppError::Validation(format!(
            "Linguagem não suportada para compressão AST em '{}'.",
            path.display()
        ))
    })?;

    let source = fs::read_to_string(path)?;
    let original_lines = source.lines().count();
    let tree = parse_source(lang, &source)?;

    let mut spans = Vec::new();
    collect_body_spans(tree.root_node(), lang, min_body_lines.max(2), &mut spans);

    // Sort descending by start_byte and skip any accidental overlap.
    spans.sort_by_key(|a| std::cmp::Reverse(a.start_byte));

    let mut compressed = source.clone();
    let mut last_start = usize::MAX;
    let mut applied = 0usize;
    for sp in spans {
        if sp.end_byte <= last_start && sp.start_byte <= sp.end_byte && sp.end_byte <= compressed.len() {
            compressed.replace_range(sp.start_byte..sp.end_byte, &sp.replacement);
            last_start = sp.start_byte;
            applied += 1;
        }
    }

    let compressed_lines = compressed.lines().count();
    let saved_pct = if original_lines > 0 && compressed_lines < original_lines {
        (((original_lines - compressed_lines) * 100) / original_lines).min(99) as u8
    } else {
        0
    };

    Ok(CompressedFileReport {
        path: path.to_string_lossy().into_owned(),
        language: lang.as_str().to_string(),
        original_lines,
        compressed_lines,
        elided_blocks: applied,
        saved_pct,
        content: compressed,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn compresses_long_bodies_while_preserving_imports_types_and_signatures() {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let file = std::env::temp_dir().join(format!("vellum-compress-{nanos}.ts"));
        fs::write(
            &file,
            concat!(
                "import { type Plan } from './types';\n",
                "export interface Service {\n",
                "  run(id: string): Promise<void>;\n",
                "}\n",
                "export async function processPlan(plan: Plan): Promise<boolean> {\n",
                "  const step1 = plan.id;\n",
                "  const step2 = step1.trim();\n",
                "  const step3 = step2.length > 0;\n",
                "  console.log(step3);\n",
                "  return step3;\n",
                "}\n",
            ),
        )
        .unwrap();

        let report = read_compressed(&file, 4).unwrap();
        assert_eq!(report.elided_blocks, 1);
        assert!(report.compressed_lines < report.original_lines);
        assert!(report.content.contains("import { type Plan } from './types';"));
        assert!(report.content.contains("export interface Service"));
        assert!(report.content.contains("export async function processPlan(plan: Plan): Promise<boolean>"));
        assert!(report.content.contains("/* ... 7 lines (L5-L11) */"));
        assert!(!report.content.contains("console.log"));

        let _ = fs::remove_file(&file);
    }
}
