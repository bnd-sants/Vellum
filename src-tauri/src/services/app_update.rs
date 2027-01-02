use std::cmp::Ordering;
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::error::{AppError, AppResult};

const RELEASES_API_URL: &str = "https://api.github.com/repos/bnd-sants/Vellum/releases?per_page=15";

/// Result of an on-demand GitHub Releases check for Vellum itself.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AppUpdateReport {
    pub current_version: String,
    pub latest_version: String,
    pub update_available: bool,
    pub is_prerelease: bool,
    pub release_url: String,
    pub release_name: String,
    pub published_at: Option<String>,
    pub notes_excerpt: String,
}

#[derive(Debug, Deserialize)]
struct GitHubReleaseEntry {
    tag_name: String,
    name: Option<String>,
    html_url: String,
    draft: bool,
    prerelease: bool,
    published_at: Option<String>,
    body: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct ParsedSemver {
    major: u64,
    minor: u64,
    patch: u64,
    prerelease: Vec<String>,
}

fn parse_semver(raw: &str) -> ParsedSemver {
    let trimmed = raw.trim().trim_start_matches(['v', 'V']);
    let without_build = trimmed.split('+').next().unwrap_or(trimmed);
    let (core, pre) = match without_build.split_once('-') {
        Some((c, p)) => (c, Some(p)),
        None => (without_build, None),
    };
    let mut nums = core.split('.').map(|s| s.parse::<u64>().unwrap_or(0));
    let major = nums.next().unwrap_or(0);
    let minor = nums.next().unwrap_or(0);
    let patch = nums.next().unwrap_or(0);
    let prerelease = pre
        .map(|p| {
            p.split('.')
                .filter(|seg| !seg.is_empty())
                .map(|seg| seg.to_ascii_lowercase())
                .collect()
        })
        .unwrap_or_default();
    ParsedSemver {
        major,
        minor,
        patch,
        prerelease,
    }
}

/// SemVer 2.0 comparison supporting prerelease tags (`alpha < beta < rc < stable`).
pub fn compare_semver(a: &str, b: &str) -> Ordering {
    let pa = parse_semver(a);
    let pb = parse_semver(b);

    let core_ord = (pa.major, pa.minor, pa.patch).cmp(&(pb.major, pb.minor, pb.patch));
    if core_ord != Ordering::Equal {
        return core_ord;
    }

    match (pa.prerelease.is_empty(), pb.prerelease.is_empty()) {
        (true, true) => Ordering::Equal,
        (true, false) => Ordering::Greater, // stable > prerelease
        (false, true) => Ordering::Less,    // prerelease < stable
        (false, false) => {
            for (sa, sb) in pa.prerelease.iter().zip(pb.prerelease.iter()) {
                let ord = match (sa.parse::<u64>(), sb.parse::<u64>()) {
                    (Ok(na), Ok(nb)) => na.cmp(&nb),
                    (Ok(_), Err(_)) => Ordering::Less,
                    (Err(_), Ok(_)) => Ordering::Greater,
                    (Err(_), Err(_)) => sa.cmp(sb),
                };
                if ord != Ordering::Equal {
                    return ord;
                }
            }
            pa.prerelease.len().cmp(&pb.prerelease.len())
        }
    }
}

fn summarize_notes(body: Option<&str>) -> String {
    let raw = body.unwrap_or("").trim();
    if raw.is_empty() {
        return String::new();
    }
    let lines: Vec<&str> = raw
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .take(4)
        .collect();
    let joined = lines.join(" · ");
    if joined.chars().count() > 260 {
        let short: String = joined.chars().take(257).collect();
        format!("{short}...")
    } else {
        joined
    }
}

/// Checks GitHub Releases on demand (never in background) for a newer Vellum release.
pub async fn check_for_app_update(include_prereleases: bool) -> AppResult<AppUpdateReport> {
    let current = env!("CARGO_PKG_VERSION").to_string();
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(10))
        .user_agent(format!("vellum/{current}"))
        .build()
        .map_err(|e| AppError::Other(format!("Erro ao inicializar cliente HTTP: {e}")))?;

    let resp = client
        .get(RELEASES_API_URL)
        .header("Accept", "application/vnd.github+json")
        .send()
        .await
        .map_err(|e| AppError::Other(format!("Falha ao consultar GitHub Releases: {e}")))?;

    if !resp.status().is_success() {
        return Err(AppError::Other(format!(
            "GitHub Releases respondeu HTTP {}. Tente novamente em alguns instantes.",
            resp.status().as_u16()
        )));
    }

    let releases: Vec<GitHubReleaseEntry> = resp
        .json()
        .await
        .map_err(|e| AppError::Other(format!("Resposta inválida do GitHub Releases: {e}")))?;

    let best = releases
        .into_iter()
        .filter(|r| !r.draft && (include_prereleases || !r.prerelease))
        .max_by(|a, b| compare_semver(&a.tag_name, &b.tag_name))
        .ok_or_else(|| {
            AppError::NotFound("Nenhuma release publicada encontrada no repositório.".to_string())
        })?;

    let latest_clean = best.tag_name.trim_start_matches(['v', 'V']).to_string();
    let update_available = compare_semver(&latest_clean, &current) == Ordering::Greater;

    Ok(AppUpdateReport {
        current_version: current,
        latest_version: latest_clean.clone(),
        update_available,
        is_prerelease: best.prerelease,
        release_url: best.html_url,
        release_name: best.name.unwrap_or_else(|| format!("v{latest_clean}")),
        published_at: best.published_at,
        notes_excerpt: summarize_notes(best.body.as_deref()),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compare_semver_orders_prereleases_and_stable_correctly() {
        assert_eq!(compare_semver("0.9.5-beta.6", "0.9.0-beta.5"), Ordering::Greater);
        assert_eq!(compare_semver("0.9.5-beta.10", "0.9.5-beta.6"), Ordering::Greater);
        assert_eq!(compare_semver("0.9.5-rc.1", "0.9.5-beta.6"), Ordering::Greater);
        assert_eq!(compare_semver("1.0.0", "0.9.5-rc.1"), Ordering::Greater);
        assert_eq!(compare_semver("1.0.0", "1.0.0-beta.1"), Ordering::Greater);
        assert_eq!(compare_semver("v0.9.5-beta.6", "0.9.5-beta.6"), Ordering::Equal);
    }
}
