use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use tree_sitter::Node;

use crate::error::{AppError, AppResult};
use crate::services::cli::collect_workspace_files;
use crate::services::code_intel::ast_cache_dir;
use crate::services::code_intel::parser::{
    detect_ast_language, extract_ast_symbols, extract_file_tokens, parse_source, AstLanguage,
    ExtractedSymbol,
};
use crate::services::fs_util::atomic_write_utf8;

const INDEX_SCHEMA_VERSION: u32 = 2;
const MAX_INDEXED_FILES: usize = 3_000;
const MAX_INDEX_FILE_BYTES: u64 = 1024 * 1024;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IndexedFile {
    pub rel_path: String,
    pub language: String,
    pub mtime_ms: u128,
    pub size_bytes: u64,
    pub symbols: Vec<ExtractedSymbol>,
    pub imports: Vec<String>,
    pub references: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorkspaceAstIndex {
    pub schema_version: u32,
    pub root: String,
    pub files: BTreeMap<String, IndexedFile>,
}

#[derive(Debug, Clone)]
pub struct IndexLoadStats {
    pub index: WorkspaceAstIndex,
    pub cache_hits: usize,
    pub reparsed_files: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ReferenceMatch {
    pub file: String,
    pub line: usize,
    pub kind: String, // "definition" | "reexport" | "import" | "reference"
    #[serde(skip_serializing_if = "Option::is_none")]
    pub enclosing_symbol: Option<String>,
    pub text: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ReferencesReport {
    pub root: String,
    pub symbol: String,
    pub total_matches: usize,
    pub definitions: usize,
    pub reexports: usize,
    pub imports: usize,
    pub references: usize,
    pub truncated: bool,
    pub cache_hits: usize,
    pub reparsed_files: usize,
    pub matches: Vec<ReferenceMatch>,
}

fn cache_file_path(root: &Path) -> Option<PathBuf> {
    let canonical = fs::canonicalize(root).unwrap_or_else(|_| root.to_path_buf());
    let key = canonical
        .to_string_lossy()
        .replace('\\', "/")
        .to_ascii_lowercase();
    let mut hasher = Sha256::new();
    hasher.update(key.as_bytes());
    let hash = format!("{:x}", hasher.finalize());
    let dir = ast_cache_dir().ok()?;
    Some(dir.join(format!("{}.json", &hash[..16])))
}

fn file_mtime_ms(meta: &fs::Metadata) -> u128 {
    meta.modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_millis())
        .unwrap_or(0)
}

/// Skips lockfiles, minified bundles, and non-code data files (`.json`, `.css`) from
/// the cross-file code dependency index so generic JSON keys (`name`, `type`, `version`,
/// `url`, `size`) or giant lockfiles (`package-lock.json`) never pollute PageRank or
/// symbol reference graphs.
fn should_index_file(path: &Path) -> Option<AstLanguage> {
    let file_name = path
        .file_name()
        .and_then(|n| n.to_str())
        .map(|s| s.to_ascii_lowercase())?;

    if file_name == "package-lock.json"
        || file_name == "yarn.lock"
        || file_name == "pnpm-lock.yaml"
        || file_name == "cargo.lock"
        || file_name == "composer.lock"
        || file_name == "poetry.lock"
        || file_name.ends_with(".lock")
        || file_name.ends_with(".asset.json")
        || file_name.ends_with(".min.js")
        || file_name.ends_with(".min.css")
        || file_name.ends_with(".map")
    {
        return None;
    }

    let lang = detect_ast_language(path)?;
    // Exclude JSON & CSS from code dependency indexing (still supported in read_outline / read_slice).
    if matches!(lang, AstLanguage::Json | AstLanguage::Css) {
        return None;
    }
    Some(lang)
}

/// Loads or incrementally updates the workspace AST index (keyed by `mtime + size`)
/// under `~/.config/vellum/cache/ast-index/`. Zero background daemons.
pub fn load_or_update_workspace_index(
    root: &Path,
    extra_excludes: &[String],
) -> AppResult<IndexLoadStats> {
    if !root.exists() {
        return Err(AppError::NotFound(format!(
            "Diretório não encontrado: {}",
            root.display()
        )));
    }
    if !root.is_dir() {
        return Err(AppError::Validation(format!(
            "O caminho '{}' não é um diretório.",
            root.display()
        )));
    }

    let cache_path = cache_file_path(root);
    let mut cached_files: BTreeMap<String, IndexedFile> = cache_path
        .as_ref()
        .and_then(|p| fs::read_to_string(p).ok())
        .and_then(|raw| serde_json::from_str::<WorkspaceAstIndex>(&raw).ok())
        .filter(|idx| idx.schema_version == INDEX_SCHEMA_VERSION)
        .map(|idx| idx.files)
        .unwrap_or_default();

    let all_files = collect_workspace_files(root, extra_excludes, MAX_INDEXED_FILES)?;
    let mut next_files: BTreeMap<String, IndexedFile> = BTreeMap::new();
    let mut cache_hits = 0usize;
    let mut reparsed_files = 0usize;

    for path in all_files {
        let Some(lang) = should_index_file(&path) else {
            continue;
        };
        let Ok(meta) = fs::metadata(&path) else {
            continue;
        };
        if !meta.is_file() || meta.len() > MAX_INDEX_FILE_BYTES {
            continue;
        }

        let rel_path = path
            .strip_prefix(root)
            .unwrap_or(&path)
            .to_string_lossy()
            .replace('\\', "/");
        let mtime_ms = file_mtime_ms(&meta);
        let size_bytes = meta.len();

        if let Some(existing) = cached_files.remove(&rel_path) {
            if existing.mtime_ms == mtime_ms
                && existing.size_bytes == size_bytes
                && existing.language == lang.as_str()
            {
                cache_hits += 1;
                next_files.insert(rel_path, existing);
                continue;
            }
        }

        let Ok(source) = fs::read_to_string(&path) else {
            continue;
        };
        let Ok(symbols) = extract_ast_symbols(lang, &source) else {
            continue;
        };
        let tokens = extract_file_tokens(lang, &source).unwrap_or_default();

        reparsed_files += 1;
        next_files.insert(
            rel_path.clone(),
            IndexedFile {
                rel_path,
                language: lang.as_str().to_string(),
                mtime_ms,
                size_bytes,
                symbols,
                imports: tokens.imports,
                references: tokens.references,
            },
        );
    }

    let index = WorkspaceAstIndex {
        schema_version: INDEX_SCHEMA_VERSION,
        root: root.to_string_lossy().into_owned(),
        files: next_files,
    };

    if reparsed_files > 0
        || !cached_files.is_empty()
        || cache_path.as_ref().is_some_and(|p| !p.exists())
    {
        if let Some(ref cpath) = cache_path {
            if let Ok(serialized) = serde_json::to_string(&index) {
                let _ = atomic_write_utf8(cpath, &serialized);
            }
        }
    }

    Ok(IndexLoadStats {
        index,
        cache_hits,
        reparsed_files,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum OccurKind {
    Definition,
    Reexport,
    Import,
    Reference,
}

impl OccurKind {
    fn as_str(self) -> &'static str {
        match self {
            Self::Definition => "definition",
            Self::Reexport => "reexport",
            Self::Import => "import",
            Self::Reference => "reference",
        }
    }

    fn priority(self) -> u8 {
        match self {
            Self::Definition => 0,
            Self::Reexport => 1,
            Self::Import => 2,
            Self::Reference => 3,
        }
    }
}

/// Walks the `tree-sitter` AST of a candidate file to collect exact identifier occurrences,
/// completely skipping comments and string literals (e.g. `describe("deriveClinicalAlerts", ...)`),
/// and classifying each line cleanly into `definition`, `reexport`, `import`, or `reference`.
fn collect_ast_line_occurrences(
    lang: AstLanguage,
    source: &str,
    lookup_ident: &str,
    def_lines: &HashSet<usize>,
) -> BTreeMap<usize, OccurKind> {
    let mut per_line: BTreeMap<usize, OccurKind> = BTreeMap::new();
    let Ok(tree) = parse_source(lang, source) else {
        return per_line;
    };

    fn is_rust_pub_use(node: Node<'_>) -> bool {
        if node.kind() != "use_declaration" {
            return false;
        }
        let mut cursor = node.walk();
        let has_vis = node
            .children(&mut cursor)
            .any(|c| c.kind() == "visibility_modifier");
        has_vis
    }

    fn visit(
        node: Node<'_>,
        source: &str,
        lookup_ident: &str,
        def_lines: &HashSet<usize>,
        in_import: bool,
        in_reexport: bool,
        per_line: &mut BTreeMap<usize, OccurKind>,
    ) {
        let kind = node.kind();

        // Skip all comments and string literals so test names/logs never trigger false references!
        if matches!(
            kind,
            "comment"
                | "line_comment"
                | "block_comment"
                | "string"
                | "string_literal"
                | "string_fragment"
                | "raw_string_literal"
                | "template_string"
                | "interpreted_string_literal"
                | "char_literal"
        ) {
            return;
        }

        let now_reexport = in_reexport
            || matches!(kind, "export_clause" | "export_specifier")
            || is_rust_pub_use(node);

        let now_import = !now_reexport
            && (in_import
                || matches!(
                    kind,
                    "import_statement"
                        | "import_declaration"
                        | "import_from_statement"
                        | "use_declaration"
                ));

        if matches!(
            kind,
            "identifier"
                | "type_identifier"
                | "property_identifier"
                | "field_identifier"
                | "shorthand_property_identifier"
                | "shorthand_property_identifier_pattern"
        ) {
            if let Ok(text) = node.utf8_text(source.as_bytes()) {
                if text == lookup_ident {
                    let line_no = node.start_position().row + 1;
                    let occ = if def_lines.contains(&line_no) {
                        OccurKind::Definition
                    } else if now_reexport {
                        OccurKind::Reexport
                    } else if now_import {
                        OccurKind::Import
                    } else {
                        OccurKind::Reference
                    };

                    per_line
                        .entry(line_no)
                        .and_modify(|existing| {
                            if occ.priority() < existing.priority() {
                                *existing = occ;
                            }
                        })
                        .or_insert(occ);
                }
            }
            return;
        }

        let mut cursor = node.walk();
        for child in node.children(&mut cursor) {
            visit(
                child,
                source,
                lookup_ident,
                def_lines,
                now_import,
                now_reexport,
                per_line,
            );
        }
    }

    visit(
        tree.root_node(),
        source,
        lookup_ident,
        def_lines,
        false,
        false,
        &mut per_line,
    );
    per_line
}

/// Finds cross-file occurrences of a symbol across a workspace using real `tree-sitter` AST
/// matching (skipping string literals and comments), classifying each hit cleanly as
/// `definition`, `reexport`, `import`, or `reference` with enclosing symbol context.
pub fn find_references(
    root: &Path,
    symbol: &str,
    max_results: usize,
    extra_excludes: &[String],
) -> AppResult<ReferencesReport> {
    let target = symbol.trim();
    if target.is_empty() {
        return Err(AppError::Validation(
            "Informe o nome do símbolo para buscar referências.".to_string(),
        ));
    }

    let lookup_ident = target.rsplit('.').next().unwrap_or(target);

    let stats = load_or_update_workspace_index(root, extra_excludes)?;
    let mut matches = Vec::new();
    let mut definitions = 0usize;
    let mut reexports = 0usize;
    let mut imports = 0usize;
    let mut references = 0usize;
    let mut truncated = false;

    for (rel_path, indexed) in &stats.index.files {
        let has_def = indexed
            .symbols
            .iter()
            .any(|s| s.qualified_name == target || s.name == lookup_ident);
        let has_import = indexed.imports.iter().any(|i| i == lookup_ident);
        let has_ref = indexed.references.iter().any(|r| r == lookup_ident);

        if !has_def && !has_import && !has_ref {
            continue;
        }

        let full_path = root.join(rel_path);
        let Some(lang) = detect_ast_language(&full_path) else {
            continue;
        };
        let Ok(source) = fs::read_to_string(&full_path) else {
            continue;
        };

        let def_lines: HashSet<usize> = indexed
            .symbols
            .iter()
            .filter(|s| s.qualified_name == target || s.name == lookup_ident)
            .map(|s| s.start_line)
            .collect();

        let occurrences = collect_ast_line_occurrences(lang, &source, lookup_ident, &def_lines);
        if occurrences.is_empty() {
            continue;
        }

        let source_lines: Vec<&str> = source.lines().collect();
        for (line_no, occ_kind) in occurrences {
            match occ_kind {
                OccurKind::Definition => definitions += 1,
                OccurKind::Reexport => reexports += 1,
                OccurKind::Import => imports += 1,
                OccurKind::Reference => references += 1,
            }

            if matches.len() < max_results {
                let raw_line = source_lines.get(line_no.saturating_sub(1)).copied().unwrap_or("");
                let trimmed = raw_line.trim();
                let text = if trimmed.chars().count() > 130 {
                    let short: String = trimmed.chars().take(127).collect();
                    format!("{short}...")
                } else {
                    trimmed.to_string()
                };

                let enclosing_symbol = indexed
                    .symbols
                    .iter()
                    .filter(|s| s.start_line <= line_no && line_no <= s.end_line)
                    .min_by_key(|s| s.end_line.saturating_sub(s.start_line))
                    .map(|s| s.qualified_name.clone());

                matches.push(ReferenceMatch {
                    file: rel_path.clone(),
                    line: line_no,
                    kind: occ_kind.as_str().to_string(),
                    enclosing_symbol,
                    text,
                });
            } else {
                truncated = true;
            }
        }
    }

    matches.sort_by(|a, b| {
        fn rank(k: &str) -> u8 {
            match k {
                "definition" => 0,
                "reexport" => 1,
                "import" => 2,
                _ => 3,
            }
        }
        rank(&a.kind)
            .cmp(&rank(&b.kind))
            .then_with(|| a.file.cmp(&b.file))
            .then_with(|| a.line.cmp(&b.line))
    });

    let total_matches = definitions + reexports + imports + references;
    Ok(ReferencesReport {
        root: root.to_string_lossy().into_owned(),
        symbol: target.to_string(),
        total_matches,
        definitions,
        reexports,
        imports,
        references,
        truncated,
        cache_hits: stats.cache_hits,
        reparsed_files: stats.reparsed_files,
        matches,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::SystemTime;

    #[test]
    fn incremental_index_skips_json_lockfiles_and_ast_refs_ignore_strings_and_classify_reexports() {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("vellum-index-v2-{nanos}"));
        fs::create_dir_all(dir.join("src/clinical")).unwrap();

        fs::write(dir.join("package.json"), r#"{"name":"demo","version":"1.0.0"}"#).unwrap();
        fs::write(dir.join("package-lock.json"), r#"{"lockfileVersion":3}"#).unwrap();
        fs::write(dir.join("logo.png.asset.json"), r#"{"size":123}"#).unwrap();

        fs::write(
            dir.join("src/clinical/alerts.ts"),
            "export function deriveClinicalAlerts(x: number) { return x > 0; }\n",
        )
        .unwrap();
        fs::write(
            dir.join("src/clinical/index.ts"),
            "export { deriveClinicalAlerts } from './alerts';\n",
        )
        .unwrap();
        fs::write(
            dir.join("src/clinical/alerts.test.ts"),
            concat!(
                "import { deriveClinicalAlerts } from './index';\n",
                "describe(\"deriveClinicalAlerts (PR-01 / PR-02)\", () => {\n",
                "  // deriveClinicalAlerts comment should be ignored\n",
                "  expect(deriveClinicalAlerts(1)).toBe(true);\n",
                "});\n",
            ),
        )
        .unwrap();

        let first = find_references(&dir, "deriveClinicalAlerts", 50, &[]).unwrap();
        assert_eq!(first.definitions, 1);
        assert_eq!(first.reexports, 1);
        assert_eq!(first.imports, 1);
        // Only line 4 (`expect(deriveClinicalAlerts(1))`), NOT line 2 (`describe("deriveClinicalAlerts ...")`) or line 3 comment!
        assert_eq!(first.references, 1);
        assert!(!first
            .matches
            .iter()
            .any(|m| m.text.contains("describe(\"deriveClinicalAlerts")));

        // Verify JSON / lockfiles were NOT indexed and cache hits work on 2nd run
        let second = find_references(&dir, "deriveClinicalAlerts", 50, &[]).unwrap();
        assert_eq!(second.cache_hits, 3);
        assert_eq!(second.reparsed_files, 0);

        let _ = fs::remove_dir_all(&dir);
    }
}
