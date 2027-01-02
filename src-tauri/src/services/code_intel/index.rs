use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::error::{AppError, AppResult};
use crate::services::cli::collect_workspace_files;
use crate::services::code_intel::ast_cache_dir;
use crate::services::code_intel::parser::{
    detect_ast_language, extract_ast_symbols, extract_file_tokens, ExtractedSymbol,
};
use crate::services::fs_util::atomic_write_utf8;

const INDEX_SCHEMA_VERSION: u32 = 1;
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
    pub kind: String, // "definition" | "import" | "reference"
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
        let Some(lang) = detect_ast_language(&path) else {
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

    // Persist cache atomically whenever anything changed or cache didn't exist yet.
    if reparsed_files > 0 || !cached_files.is_empty() || cache_path.as_ref().is_some_and(|p| !p.exists()) {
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

fn is_ident_char(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_' || b == b'$'
}

fn line_contains_identifier(line: &str, ident: &str) -> bool {
    let haystack = line.as_bytes();
    let needle = ident.as_bytes();
    if needle.is_empty() || needle.len() > haystack.len() {
        return false;
    }
    let mut start = 0;
    while let Some(pos) = line[start..].find(ident) {
        let abs = start + pos;
        let left_ok = abs == 0 || !is_ident_char(haystack[abs - 1]);
        let right_idx = abs + needle.len();
        let right_ok = right_idx == haystack.len() || !is_ident_char(haystack[right_idx]);
        if left_ok && right_ok {
            return true;
        }
        start = abs + 1;
    }
    false
}

fn is_import_line(trimmed: &str) -> bool {
    trimmed.starts_with("import ")
        || trimmed.starts_with("import{")
        || trimmed.starts_with("use ")
        || trimmed.starts_with("from ")
        || trimmed.starts_with("pub use ")
        || trimmed.starts_with("pub(crate) use ")
}

fn is_comment_line(trimmed: &str) -> bool {
    trimmed.starts_with("//")
        || trimmed.starts_with('#')
        || trimmed.starts_with("/*")
        || trimmed.starts_with('*')
}

/// Finds cross-file occurrences of a symbol across a workspace, classifying each hit
/// cleanly as `definition`, `import`, or `reference` with enclosing symbol context.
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

    // Support both `ClassName.method` and plain `method`.
    let lookup_ident = target.rsplit('.').next().unwrap_or(target);

    let stats = load_or_update_workspace_index(root, extra_excludes)?;
    let mut matches = Vec::new();
    let mut definitions = 0usize;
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
        let Ok(source) = fs::read_to_string(&full_path) else {
            continue;
        };

        let def_lines: HashSet<usize> = indexed
            .symbols
            .iter()
            .filter(|s| s.qualified_name == target || s.name == lookup_ident)
            .map(|s| s.start_line)
            .collect();

        let mut in_import_block = false;

        for (idx, raw_line) in source.lines().enumerate() {
            let line_no = idx + 1;
            let trimmed = raw_line.trim();
            if trimmed.is_empty() || is_comment_line(trimmed) {
                continue;
            }

            let line_is_import = if in_import_block {
                if trimmed.contains("} from") || trimmed.ends_with(';') || trimmed.starts_with('}') {
                    in_import_block = false;
                }
                true
            } else if is_import_line(trimmed) {
                if trimmed.contains('{') && !trimmed.contains('}') {
                    in_import_block = true;
                }
                true
            } else {
                false
            };

            if !line_contains_identifier(raw_line, lookup_ident) {
                continue;
            }

            let kind = if def_lines.contains(&line_no) {
                definitions += 1;
                "definition"
            } else if line_is_import {
                imports += 1;
                "import"
            } else {
                references += 1;
                "reference"
            };

            if matches.len() < max_results {
                // Find innermost enclosing symbol for context.
                let enclosing_symbol = indexed
                    .symbols
                    .iter()
                    .filter(|s| s.start_line <= line_no && line_no <= s.end_line)
                    .min_by_key(|s| s.end_line.saturating_sub(s.start_line))
                    .map(|s| s.qualified_name.clone());

                let text = if trimmed.chars().count() > 130 {
                    let short: String = trimmed.chars().take(127).collect();
                    format!("{short}...")
                } else {
                    trimmed.to_string()
                };

                matches.push(ReferenceMatch {
                    file: rel_path.clone(),
                    line: line_no,
                    kind: kind.to_string(),
                    enclosing_symbol,
                    text,
                });
            } else {
                truncated = true;
            }
        }
    }

    // Sort definitions first, then imports, then references.
    matches.sort_by(|a, b| {
        fn rank(k: &str) -> u8 {
            match k {
                "definition" => 0,
                "import" => 1,
                _ => 2,
            }
        }
        rank(&a.kind)
            .cmp(&rank(&b.kind))
            .then_with(|| a.file.cmp(&b.file))
            .then_with(|| a.line.cmp(&b.line))
    });

    let total_matches = definitions + imports + references;
    Ok(ReferencesReport {
        root: root.to_string_lossy().into_owned(),
        symbol: target.to_string(),
        total_matches,
        definitions,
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
    fn incremental_index_caches_by_mtime_and_classifies_references() {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("vellum-index-test-{nanos}"));
        fs::create_dir_all(dir.join("src")).unwrap();

        fs::write(
            dir.join("src/repo.ts"),
            "export class PlanRepo {\n  async approvePlan(id: string) { return id; }\n}\n",
        )
        .unwrap();
        fs::write(
            dir.join("src/service.ts"),
            "import { PlanRepo } from './repo';\nexport async function runApproval(repo: PlanRepo) {\n  return repo.approvePlan('1');\n}\n",
        )
        .unwrap();

        let first = find_references(&dir, "approvePlan", 50, &[]).unwrap();
        assert_eq!(first.definitions, 1);
        assert_eq!(first.references, 1);
        assert_eq!(first.reparsed_files, 2);

        // Second run should hit incremental disk cache!
        let second = find_references(&dir, "PlanRepo", 50, &[]).unwrap();
        assert_eq!(second.definitions, 1);
        assert_eq!(second.imports, 1);
        assert_eq!(second.references, 1);
        assert_eq!(second.cache_hits, 2);
        assert_eq!(second.reparsed_files, 0);

        let _ = fs::remove_dir_all(&dir);
    }
}
