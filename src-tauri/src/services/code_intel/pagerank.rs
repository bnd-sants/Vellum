use std::collections::{HashMap, HashSet};
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::error::AppResult;
use crate::services::code_intel::index::{load_or_update_workspace_index, IndexedFile};

const DEFAULT_MAX_TOKENS: usize = 1_500;
const MAX_ALLOWED_TOKENS: usize = 8_000;
const PAGERANK_DAMPING: f64 = 0.85;
const PAGERANK_ITERS: usize = 20;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SmartMapFile {
    pub path: String,
    pub language: String,
    pub score: f64,
    pub symbols: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SmartMapReport {
    pub root: String,
    pub indexed_files: usize,
    pub included_files: usize,
    pub max_tokens: usize,
    pub estimated_tokens: usize,
    pub cache_hits: usize,
    pub reparsed_files: usize,
    pub map: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub top_files: Option<Vec<SmartMapFile>>,
}

fn normalize_focus_path(raw: &str) -> String {
    raw.trim()
        .replace('\\', "/")
        .trim_start_matches("./")
        .to_ascii_lowercase()
}

/// Builds an Aider-inspired architectural RepoMap using:
/// 1. Incremental `tree-sitter` AST symbol + reference index (`mtime + size` cache, excluding JSON/lockfiles),
/// 2. Cross-file directed symbol-dependency graph,
/// 3. Personalized PageRank (optionally biased toward `focus_files`), and
/// 4. Strict token-budget packing (`max_tokens`).
///
/// `top_files` is omitted by default (`include_scores = false`) to avoid duplicating the payload
/// and keep `smart_map` responses compact and inline inside MCP clients.
pub fn smart_map(
    root: &Path,
    focus_files: &[String],
    max_tokens: Option<usize>,
    include_scores: bool,
    extra_excludes: &[String],
) -> AppResult<SmartMapReport> {
    let budget = max_tokens
        .unwrap_or(DEFAULT_MAX_TOKENS)
        .clamp(200, MAX_ALLOWED_TOKENS);

    let stats = load_or_update_workspace_index(root, extra_excludes)?;
    let files: Vec<&IndexedFile> = stats
        .index
        .files
        .values()
        .filter(|f| f.language != "json" && f.language != "css")
        .collect();
    let n = files.len();

    if n == 0 {
        return Ok(SmartMapReport {
            root: root.to_string_lossy().into_owned(),
            indexed_files: 0,
            included_files: 0,
            max_tokens: budget,
            estimated_tokens: 0,
            cache_hits: stats.cache_hits,
            reparsed_files: stats.reparsed_files,
            map: String::new(),
            top_files: include_scores.then(Vec::new),
        });
    }

    // Map defined symbol names -> file indices that define them.
    let mut symbol_definers: HashMap<&str, Vec<(usize, bool)>> = HashMap::new();
    for (idx, file) in files.iter().enumerate() {
        let mut seen = HashSet::new();
        for sym in &file.symbols {
            if sym.name.len() >= 3 && seen.insert(sym.name.as_str()) {
                symbol_definers
                    .entry(sym.name.as_str())
                    .or_default()
                    .push((idx, sym.is_exported));
            }
        }
    }

    // Build weighted directed edges: referencing_file -> defining_file.
    let mut outgoing: Vec<Vec<(usize, f64)>> = vec![Vec::new(); n];
    for (src_idx, file) in files.iter().enumerate() {
        let mut weights: HashMap<usize, f64> = HashMap::new();

        for imp in &file.imports {
            if let Some(definers) = symbol_definers.get(imp.as_str()) {
                if definers.len() > 8 {
                    continue;
                }
                let share = 1.0 / (definers.len() as f64);
                for &(dst_idx, is_exported) in definers {
                    if dst_idx != src_idx {
                        let boost = if is_exported { 2.5 } else { 1.0 };
                        *weights.entry(dst_idx).or_insert(0.0) += boost * share;
                    }
                }
            }
        }

        for r in &file.references {
            if let Some(definers) = symbol_definers.get(r.as_str()) {
                if definers.len() > 8 {
                    continue;
                }
                let share = 1.0 / (definers.len() as f64);
                for &(dst_idx, is_exported) in definers {
                    if dst_idx != src_idx {
                        let boost = if is_exported { 1.2 } else { 0.6 };
                        *weights.entry(dst_idx).or_insert(0.0) += boost * share;
                    }
                }
            }
        }

        let total_w: f64 = weights.values().sum();
        if total_w > 0.0 {
            outgoing[src_idx] = weights
                .into_iter()
                .map(|(dst, w)| (dst, w / total_w))
                .collect();
        }
    }

    // Personalization vector biased toward `focus_files` when supplied.
    let focus_set: Vec<String> = focus_files
        .iter()
        .map(|f| normalize_focus_path(f))
        .filter(|f| !f.is_empty())
        .collect();

    let mut personalization = vec![0.0f64; n];
    if !focus_set.is_empty() {
        let mut matched_focus = 0usize;
        for (idx, file) in files.iter().enumerate() {
            let norm = file.rel_path.to_ascii_lowercase();
            if focus_set
                .iter()
                .any(|f| norm == *f || norm.ends_with(&format!("/{f}")))
            {
                personalization[idx] = 1.0;
                matched_focus += 1;
            }
        }
        if matched_focus > 0 {
            let scale = 1.0 / (matched_focus as f64);
            for p in &mut personalization {
                *p *= scale;
            }
        } else {
            personalization.fill(1.0 / (n as f64));
        }
    } else {
        personalization.fill(1.0 / (n as f64));
    }

    // Run Personalized PageRank power iteration.
    let mut rank = personalization.clone();
    for _ in 0..PAGERANK_ITERS {
        let mut next = vec![0.0f64; n];
        let mut dangling_mass = 0.0f64;

        for src in 0..n {
            if outgoing[src].is_empty() {
                dangling_mass += rank[src];
            } else {
                for &(dst, prob) in &outgoing[src] {
                    next[dst] += PAGERANK_DAMPING * rank[src] * prob;
                }
            }
        }

        let teleport = (1.0 - PAGERANK_DAMPING) + PAGERANK_DAMPING * dangling_mass;
        for i in 0..n {
            next[i] += teleport * personalization[i];
        }
        rank = next;
    }

    // Order files by PageRank score descending, tie-breaking by symbol richness & path.
    let mut order: Vec<usize> = (0..n).collect();
    order.sort_by(|&a, &b| {
        rank[b]
            .partial_cmp(&rank[a])
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| files[b].symbols.len().cmp(&files[a].symbols.len()))
            .then_with(|| files[a].rel_path.cmp(&files[b].rel_path))
    });

    // Pack highest-ranked files + key signatures strictly within `max_tokens` (~chars / 4).
    let max_chars = budget * 4;
    let mut map_buf = String::new();
    let mut included_files = 0usize;
    let mut top_files = Vec::new();

    for idx in order {
        let file = files[idx];
        if file.symbols.is_empty() {
            continue;
        }

        let mut sym_lines = Vec::new();
        let mut ranked_syms: Vec<_> = file.symbols.iter().collect();
        ranked_syms.sort_by(|a, b| {
            b.is_exported
                .cmp(&a.is_exported)
                .then_with(|| a.parent.is_some().cmp(&b.parent.is_some()))
                .then_with(|| a.start_line.cmp(&b.start_line))
        });

        let max_syms_per_file = if included_files < 10 { 12 } else { 6 };
        let mut block = format!("{}:\n", file.rel_path);
        for sym in ranked_syms.into_iter().take(max_syms_per_file) {
            let line = format!(
                "  L{}-{} [{}] {}",
                sym.start_line, sym.end_line, sym.kind, sym.qualified_name
            );
            block.push_str(&line);
            block.push('\n');
            if include_scores {
                sym_lines.push(format!("{} (L{})", sym.qualified_name, sym.start_line));
            }
        }

        if map_buf.len() + block.len() > max_chars && included_files > 0 {
            break;
        }

        map_buf.push_str(&block);
        included_files += 1;
        if include_scores {
            top_files.push(SmartMapFile {
                path: file.rel_path.clone(),
                language: file.language.clone(),
                score: (rank[idx] * 10_000.0).round() / 10_000.0,
                symbols: sym_lines,
            });
        }
    }

    let estimated_tokens = map_buf.len().div_ceil(4);
    Ok(SmartMapReport {
        root: root.to_string_lossy().into_owned(),
        indexed_files: n,
        included_files,
        max_tokens: budget,
        estimated_tokens,
        cache_hits: stats.cache_hits,
        reparsed_files: stats.reparsed_files,
        map: map_buf.trim_end().to_string(),
        top_files: include_scores.then_some(top_files),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn pagerank_excludes_json_lockfiles_and_omits_top_files_by_default() {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("vellum-pr-v2-{nanos}"));
        fs::create_dir_all(dir.join("src")).unwrap();

        fs::write(dir.join("package.json"), r#"{"name":"app","type":"module","version":"1.0"}"#).unwrap();
        fs::write(dir.join("package-lock.json"), r#"{"name":"app","lockfileVersion":3}"#).unwrap();
        fs::write(dir.join("logo.png.asset.json"), r#"{"url":"/logo.png","size":99}"#).unwrap();

        fs::write(
            dir.join("src/core.ts"),
            "export interface CoreEngine { start(): void }\nexport function createCoreEngine(): CoreEngine { return { start() {} }; }\n",
        )
        .unwrap();
        fs::write(
            dir.join("src/a.ts"),
            "import { createCoreEngine } from './core';\nexport const runA = () => createCoreEngine().start();\n",
        )
        .unwrap();
        fs::write(
            dir.join("src/b.ts"),
            "import { createCoreEngine } from './core';\nexport const runB = () => createCoreEngine().start();\n",
        )
        .unwrap();

        // Default compact call: `top_files` omitted, JSON/lockfiles excluded!
        let compact = smart_map(&dir, &[], Some(500), false, &[]).unwrap();
        assert_eq!(compact.indexed_files, 3);
        assert!(compact.top_files.is_none());
        assert!(!compact.map.contains("package.json"));
        assert!(!compact.map.contains("package-lock.json"));
        assert!(!compact.map.contains("asset.json"));

        // Optional `include_scores = true` returns ranked `top_files` with `src/core.ts` #1!
        let detailed = smart_map(&dir, &[], Some(500), true, &[]).unwrap();
        let tf = detailed.top_files.unwrap();
        assert_eq!(tf[0].path, "src/core.ts");

        let _ = fs::remove_dir_all(&dir);
    }
}
