pub mod compress;
pub mod index;
pub mod pagerank;
pub mod parser;
pub mod symbol;

use std::fs;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::error::AppResult;
use crate::services::config_store;

pub use compress::{read_compressed, CompressedFileReport};
pub use index::{find_references, ReferenceMatch, ReferencesReport};
pub use pagerank::{smart_map, SmartMapFile, SmartMapReport};
pub use parser::{
    detect_ast_language, extract_ast_symbols, extract_file_tokens, AstLanguage, ExtractedSymbol,
};
pub use symbol::{read_symbol, SymbolBodyReport, SymbolCandidate};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AstCacheStats {
    pub cache_dir: String,
    pub workspace_files: usize,
    pub total_bytes: u64,
}

/// Directory storing incremental AST workspace indexes (`~/.config/vellum/cache/ast-index/`).
pub fn ast_cache_dir() -> AppResult<PathBuf> {
    let dir = config_store::vellum_dir()?.join("cache").join("ast-index");
    Ok(dir)
}

/// Returns current disk usage of the incremental AST index cache.
pub fn get_ast_cache_stats() -> AppResult<AstCacheStats> {
    let dir = ast_cache_dir()?;
    let mut workspace_files = 0usize;
    let mut total_bytes = 0u64;

    if let Ok(read_dir) = fs::read_dir(&dir) {
        for entry in read_dir.flatten() {
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) == Some("json") {
                if let Ok(meta) = entry.metadata() {
                    if meta.is_file() {
                        workspace_files += 1;
                        total_bytes += meta.len();
                    }
                }
            }
        }
    }

    Ok(AstCacheStats {
        cache_dir: dir.to_string_lossy().into_owned(),
        workspace_files,
        total_bytes,
    })
}

/// Clears all `.json` index files inside `~/.config/vellum/cache/ast-index/`.
pub fn clear_ast_cache() -> AppResult<usize> {
    let dir = ast_cache_dir()?;
    if !dir.exists() {
        return Ok(0);
    }
    let mut removed = 0usize;
    for entry in fs::read_dir(&dir)?.flatten() {
        let path = entry.path();
        if path.is_file()
            && path.extension().and_then(|e| e.to_str()) == Some("json")
            && fs::remove_file(&path).is_ok()
        {
            removed += 1;
        }
    }
    Ok(removed)
}
