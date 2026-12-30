use std::fs::{self, File};
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use crate::error::AppResult;

const RENAME_MAX_ATTEMPTS: usize = 4;
const RENAME_BACKOFF_MS: u64 = 25;

static TMP_COUNTER: AtomicU64 = AtomicU64::new(0);

fn is_retryable_rename_error(err: &std::io::Error) -> bool {
    err.kind() == ErrorKind::PermissionDenied
        || matches!(err.raw_os_error(), Some(5 | 32 | 33))
}

/// Atomically writes UTF-8 text (without BOM) to `path` via a unique sibling temp file,
/// `sync_all`, and a short retry loop to tolerate transient Windows file locks.
pub fn atomic_write_utf8(path: &Path, content: &str) -> AppResult<()> {
    let parent = path.parent().unwrap_or_else(|| Path::new(""));
    if !parent.as_os_str().is_empty() {
        fs::create_dir_all(parent)?;
    }

    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let pid = std::process::id();
    let seq = TMP_COUNTER.fetch_add(1, Ordering::Relaxed);
    let file_name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("vellum-output");
    let tmp_name = format!(".{file_name}.{pid}.{nanos}.{seq}.tmp");
    let tmp_path = if parent.as_os_str().is_empty() {
        PathBuf::from(tmp_name)
    } else {
        parent.join(tmp_name)
    };

    let write_res = (|| -> std::io::Result<()> {
        let mut tmp_file = File::create(&tmp_path)?;
        tmp_file.write_all(content.as_bytes())?;
        tmp_file.sync_all()?;
        Ok(())
    })();

    if let Err(err) = write_res {
        let _ = fs::remove_file(&tmp_path);
        return Err(err.into());
    }

    let mut last_err: Option<std::io::Error> = None;
    for attempt in 0..RENAME_MAX_ATTEMPTS {
        match fs::rename(&tmp_path, path) {
            Ok(()) => return Ok(()),
            Err(err) => {
                let retryable = is_retryable_rename_error(&err);
                last_err = Some(err);
                if retryable && attempt + 1 < RENAME_MAX_ATTEMPTS {
                    thread::sleep(Duration::from_millis(RENAME_BACKOFF_MS));
                } else {
                    break;
                }
            }
        }
    }

    let _ = fs::remove_file(&tmp_path);
    Err(last_err
        .unwrap_or_else(|| std::io::Error::other("falha ao renomear arquivo temporário"))
        .into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn atomic_write_overwrites_and_leaves_no_tmp_files() {
        let dir = std::env::temp_dir().join(format!(
            "vellum-fs-util-test-{}-{}",
            std::process::id(),
            TMP_COUNTER.fetch_add(1, Ordering::Relaxed)
        ));
        let target = dir.join("sample.txt");

        atomic_write_utf8(&target, "first").unwrap();
        assert_eq!(fs::read_to_string(&target).unwrap(), "first");

        atomic_write_utf8(&target, "second").unwrap();
        assert_eq!(fs::read_to_string(&target).unwrap(), "second");

        let leftovers: Vec<_> = fs::read_dir(&dir)
            .unwrap()
            .filter_map(|e| e.ok())
            .filter(|e| e.file_name().to_string_lossy().ends_with(".tmp"))
            .collect();
        assert!(leftovers.is_empty());

        let _ = fs::remove_dir_all(&dir);
    }
}
