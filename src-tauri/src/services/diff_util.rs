use serde::{Deserialize, Serialize};

/// A single line inside a unified diff preview.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct DiffLine {
    /// `"same" | "add" | "remove"`
    pub kind: String,
    pub old_line: Option<usize>,
    pub new_line: Option<usize>,
    pub text: String,
}

/// Complete line-level diff summary returned to the UI.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct FileDiff {
    pub old_label: String,
    pub new_label: String,
    pub lines: Vec<DiffLine>,
    pub added: usize,
    pub removed: usize,
    pub unchanged: usize,
    pub is_identical: bool,
    pub truncated: bool,
}

const MAX_LCS_CELLS: usize = 1_500_000;

fn split_lines(text: &str) -> Vec<&str> {
    let stripped = text.strip_prefix('\u{feff}').unwrap_or(text);
    if stripped.is_empty() {
        Vec::new()
    } else {
        stripped.lines().collect()
    }
}

/// Computes a deterministic unified line diff between `old_text` and `new_text`.
pub fn compute_line_diff(
    old_label: impl Into<String>,
    new_label: impl Into<String>,
    old_text: &str,
    new_text: &str,
) -> FileDiff {
    let old_label = old_label.into();
    let new_label = new_label.into();
    let old_lines = split_lines(old_text);
    let new_lines = split_lines(new_text);

    if old_lines == new_lines {
        let lines: Vec<DiffLine> = old_lines
            .iter()
            .enumerate()
            .map(|(idx, line)| DiffLine {
                kind: "same".to_string(),
                old_line: Some(idx + 1),
                new_line: Some(idx + 1),
                text: (*line).to_string(),
            })
            .collect();
        let unchanged = lines.len();
        return FileDiff {
            old_label,
            new_label,
            lines,
            added: 0,
            removed: 0,
            unchanged,
            is_identical: true,
            truncated: false,
        };
    }

    let n = old_lines.len();
    let m = new_lines.len();

    // Trim common prefix and suffix to keep LCS table tiny and fast.
    let mut prefix = 0;
    while prefix < n && prefix < m && old_lines[prefix] == new_lines[prefix] {
        prefix += 1;
    }

    let mut suffix = 0;
    while suffix < (n - prefix)
        && suffix < (m - prefix)
        && old_lines[n - 1 - suffix] == new_lines[m - 1 - suffix]
    {
        suffix += 1;
    }

    let old_mid = &old_lines[prefix..n - suffix];
    let new_mid = &new_lines[prefix..m - suffix];

    let mut out = Vec::with_capacity(n.max(m) + 16);
    let mut added = 0usize;
    let mut removed = 0usize;
    let mut unchanged = 0usize;
    let mut truncated = false;

    for (idx, line) in old_lines[..prefix].iter().enumerate() {
        out.push(DiffLine {
            kind: "same".to_string(),
            old_line: Some(idx + 1),
            new_line: Some(idx + 1),
            text: (*line).to_string(),
        });
        unchanged += 1;
    }

    let rows = old_mid.len();
    let cols = new_mid.len();

    if rows.saturating_mul(cols) > MAX_LCS_CELLS {
        // Safe fallback for very large files: show full removed block then added block.
        truncated = true;
        for (i, line) in old_mid.iter().enumerate() {
            out.push(DiffLine {
                kind: "remove".to_string(),
                old_line: Some(prefix + i + 1),
                new_line: None,
                text: (*line).to_string(),
            });
            removed += 1;
        }
        for (j, line) in new_mid.iter().enumerate() {
            out.push(DiffLine {
                kind: "add".to_string(),
                old_line: None,
                new_line: Some(prefix + j + 1),
                text: (*line).to_string(),
            });
            added += 1;
        }
    } else {
        // Standard LCS DP on trimmed middle section.
        let stride = cols + 1;
        let mut dp = vec![0u32; (rows + 1) * stride];
        for i in (0..rows).rev() {
            for j in (0..cols).rev() {
                dp[i * stride + j] = if old_mid[i] == new_mid[j] {
                    dp[(i + 1) * stride + (j + 1)] + 1
                } else {
                    dp[(i + 1) * stride + j].max(dp[i * stride + (j + 1)])
                };
            }
        }

        let mut i = 0;
        let mut j = 0;
        while i < rows || j < cols {
            if i < rows && j < cols && old_mid[i] == new_mid[j] {
                out.push(DiffLine {
                    kind: "same".to_string(),
                    old_line: Some(prefix + i + 1),
                    new_line: Some(prefix + j + 1),
                    text: old_mid[i].to_string(),
                });
                unchanged += 1;
                i += 1;
                j += 1;
            } else if i < rows
                && (j == cols || dp[(i + 1) * stride + j] >= dp[i * stride + (j + 1)])
            {
                out.push(DiffLine {
                    kind: "remove".to_string(),
                    old_line: Some(prefix + i + 1),
                    new_line: None,
                    text: old_mid[i].to_string(),
                });
                removed += 1;
                i += 1;
            } else {
                out.push(DiffLine {
                    kind: "add".to_string(),
                    old_line: None,
                    new_line: Some(prefix + j + 1),
                    text: new_mid[j].to_string(),
                });
                added += 1;
                j += 1;
            }
        }
    }

    for k in 0..suffix {
        let old_idx = n - suffix + k;
        let new_idx = m - suffix + k;
        out.push(DiffLine {
            kind: "same".to_string(),
            old_line: Some(old_idx + 1),
            new_line: Some(new_idx + 1),
            text: old_lines[old_idx].to_string(),
        });
        unchanged += 1;
    }

    FileDiff {
        old_label,
        new_label,
        lines: out,
        added,
        removed,
        unchanged,
        is_identical: false,
        truncated,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identical_files_report_zero_changes() {
        let diff = compute_line_diff("a", "b", "one\ntwo\nthree", "one\ntwo\nthree");
        assert!(diff.is_identical);
        assert_eq!(diff.added, 0);
        assert_eq!(diff.removed, 0);
        assert_eq!(diff.unchanged, 3);
    }

    #[test]
    fn detects_added_removed_and_modified_lines() {
        let old = "header\nkeep\nold line\nfooter";
        let new = "header\nkeep\nnew line\nextra\nfooter";
        let diff = compute_line_diff("old", "new", old, new);
        assert!(!diff.is_identical);
        assert_eq!(diff.removed, 1);
        assert_eq!(diff.added, 2);
        assert_eq!(diff.unchanged, 3);
        assert!(diff.lines.iter().any(|l| l.kind == "remove" && l.text == "old line"));
        assert!(diff.lines.iter().any(|l| l.kind == "add" && l.text == "extra"));
    }

    #[test]
    fn handles_empty_old_text_and_bom() {
        let diff = compute_line_diff("empty", "new", "", "\u{feff}line1\nline2");
        assert_eq!(diff.added, 2);
        assert_eq!(diff.removed, 0);
        assert!(!diff.is_identical);
    }
}
