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

/// Official Windows-1252 mapping for byte range `0x80..=0x9F`.
/// Bytes `0x00..=0x7F` and `0xA0..=0xFF` map 1:1 to Unicode codepoints.
const CP1252_HIGH: [char; 32] = [
    '\u{20AC}', '\u{0081}', '\u{201A}', '\u{0192}', '\u{201E}', '\u{2026}', '\u{2020}', '\u{2021}',
    '\u{02C6}', '\u{2030}', '\u{0160}', '\u{2039}', '\u{0152}', '\u{008D}', '\u{017D}', '\u{008F}',
    '\u{0090}', '\u{2018}', '\u{2019}', '\u{201C}', '\u{201D}', '\u{2022}', '\u{2013}', '\u{2014}',
    '\u{02DC}', '\u{2122}', '\u{0161}', '\u{203A}', '\u{0153}', '\u{009D}', '\u{017E}', '\u{0178}',
];

/// Decodes raw bytes from UTF-8 (with or without BOM), UTF-16 LE/BE (with BOM),
/// or legacy Windows-1252 ANSI without failing on non-UTF-8 PowerShell profiles.
/// Returns `(decoded_text, detected_encoding_label)`.
pub fn decode_text_bytes(bytes: &[u8]) -> (String, &'static str) {
    if let Some(rest) = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]) {
        if let Ok(s) = std::str::from_utf8(rest) {
            return (s.to_string(), "utf-8-bom");
        }
    }

    if let Some(rest) = bytes.strip_prefix(&[0xFF, 0xFE]) {
        let units: Vec<u16> = rest
            .as_chunks::<2>()
            .0
            .iter()
            .map(|&c| u16::from_le_bytes(c))
            .collect();
        return (String::from_utf16_lossy(&units), "utf-16-le");
    }

    if let Some(rest) = bytes.strip_prefix(&[0xFE, 0xFF]) {
        let units: Vec<u16> = rest
            .as_chunks::<2>()
            .0
            .iter()
            .map(|&c| u16::from_be_bytes(c))
            .collect();
        return (String::from_utf16_lossy(&units), "utf-16-be");
    }

    if let Ok(s) = std::str::from_utf8(bytes) {
        return (s.to_string(), "utf-8");
    }

    let mut out = String::with_capacity(bytes.len());
    for &b in bytes {
        if (0x80..=0x9F).contains(&b) {
            out.push(CP1252_HIGH[(b - 0x80) as usize]);
        } else {
            out.push(char::from(b));
        }
    }
    (out, "windows-1252")
}

/// Reads a text file supporting UTF-8, UTF-8 BOM, UTF-16 LE/BE BOM, and Windows-1252.
pub fn read_text_lossless_legacy(path: &Path) -> AppResult<(String, &'static str)> {
    let bytes = fs::read(path)?;
    Ok(decode_text_bytes(&bytes))
}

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

    #[test]
    fn decode_text_bytes_handles_utf8_bom_utf16_and_windows1252() {
        let mut utf8_bom = vec![0xEF, 0xBB, 0xBF];
        utf8_bom.extend_from_slice("ação".as_bytes());
        let (s, enc) = decode_text_bytes(&utf8_bom);
        assert_eq!(enc, "utf-8-bom");
        assert_eq!(s, "ação");

        let mut utf16_le = vec![0xFF, 0xFE];
        for u in "Write-Host 'olá'".encode_utf16() {
            utf16_le.extend_from_slice(&u.to_le_bytes());
        }
        let (s, enc) = decode_text_bytes(&utf16_le);
        assert_eq!(enc, "utf-16-le");
        assert_eq!(s, "Write-Host 'olá'");

        let mut utf16_be = vec![0xFE, 0xFF];
        for u in "perfil".encode_utf16() {
            utf16_be.extend_from_slice(&u.to_be_bytes());
        }
        let (s, enc) = decode_text_bytes(&utf16_be);
        assert_eq!(enc, "utf-16-be");
        assert_eq!(s, "perfil");

        let win1252 = [b'a', 0xE7, 0xE3, b'o', b' ', 0x97, b' ', 0x93, b'o', b'k', 0x94, b' ', 0x80];
        let (s, enc) = decode_text_bytes(&win1252);
        assert_eq!(enc, "windows-1252");
        assert_eq!(s, "ação — “ok” €");
    }
}
