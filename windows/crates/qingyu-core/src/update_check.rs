use std::fmt;
use std::time::Duration;

use chrono::{DateTime, Utc};
use reqwest::redirect::Policy;
use serde::{Deserialize, Serialize};
use thiserror::Error;

pub const RELEASE_REPOSITORY: &str = "cloveric/tarobird-voice";
pub const DEFAULT_GITHUB_API_BASE: &str = "https://api.github.com";
pub const RELEASE_PAGE_URL: &str = "https://github.com/cloveric/tarobird-voice/releases/latest";
pub const AUTO_CHECK_INTERVAL_SECS: i64 = 86_400;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct SemVer {
    pub major: u64,
    pub minor: u64,
    pub patch: u64,
}

impl SemVer {
    pub fn parse(tag: &str) -> Option<Self> {
        let trimmed = tag.trim();
        let raw = trimmed
            .strip_prefix('v')
            .or_else(|| trimmed.strip_prefix('V'))
            .unwrap_or(trimmed);
        let parts: Vec<&str> = raw.split('.').collect();
        if parts.len() != 3 {
            return None;
        }
        let mut nums = [0u64; 3];
        for (i, part) in parts.into_iter().enumerate() {
            if part.is_empty() || !part.bytes().all(|b| b.is_ascii_digit()) {
                return None;
            }
            nums[i] = part.parse::<u64>().ok()?;
        }
        Some(Self {
            major: nums[0],
            minor: nums[1],
            patch: nums[2],
        })
    }
}

impl fmt::Display for SemVer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}.{}", self.major, self.minor, self.patch)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReleaseAsset {
    pub name: String,
    pub browser_download_url: String,
    #[serde(default)]
    pub size: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReleaseInfo {
    pub tag_name: String,
    #[serde(default)]
    pub prerelease: bool,
    #[serde(default)]
    pub draft: bool,
    #[serde(default)]
    pub body: Option<String>,
    #[serde(default)]
    pub html_url: Option<String>,
    #[serde(default)]
    pub assets: Vec<ReleaseAsset>,
}

impl ReleaseInfo {
    pub fn version(&self) -> Option<SemVer> {
        SemVer::parse(&self.tag_name)
    }

    pub fn is_newer_than(&self, current: &str) -> bool {
        if self.draft || self.prerelease {
            return false;
        }
        let (Some(installed), Some(candidate)) = (SemVer::parse(current), self.version()) else {
            return false;
        };
        candidate > installed
    }

    /// Selects the preferred Windows download asset (`setup.exe` / `.exe` first, then `.zip`).
    pub fn preferred_windows_asset(&self) -> Option<&ReleaseAsset> {
        let lower = |a: &&ReleaseAsset| a.name.to_ascii_lowercase();
        self.assets
            .iter()
            .find(|a| {
                let n = lower(a);
                n.ends_with("setup.exe")
            })
            .or_else(|| {
                self.assets.iter().find(|a| {
                    let n = lower(a);
                    n.ends_with(".exe") && (n.contains("win") || n.contains("x64") || n.contains("setup"))
                })
            })
            .or_else(|| self.assets.iter().find(|a| lower(a).ends_with(".exe")))
            .or_else(|| {
                self.assets.iter().find(|a| {
                    let n = lower(a);
                    n.ends_with(".zip") && (n.contains("win") || n.contains("x64"))
                })
            })
            .or_else(|| self.assets.iter().find(|a| lower(a).ends_with(".zip")))
    }

    pub fn page_url(&self) -> &str {
        self.html_url
            .as_deref()
            .filter(|u| u.starts_with("https://"))
            .unwrap_or(RELEASE_PAGE_URL)
    }
}

#[derive(Debug, Error)]
pub enum UpdateCheckError {
    #[error("network error: {0}")]
    Network(String),
    #[error("unexpected HTTP status {0}")]
    HttpStatus(u16),
    #[error("invalid release response: {0}")]
    InvalidResponse(String),
}

pub fn should_auto_check(last_check: Option<DateTime<Utc>>, now: DateTime<Utc>) -> bool {
    let Some(last) = last_check else {
        return true;
    };
    let elapsed = (now - last).num_seconds();
    !(0..AUTO_CHECK_INTERVAL_SECS).contains(&elapsed)
}

/// Checks GitHub Releases API for the latest non-draft, non-prerelease release.
/// Pass `None` for `api_base_url` to query `https://api.github.com`.
/// Returns `Ok(None)` if the latest release is a draft or prerelease.
pub async fn check_latest_release(
    api_base_url: Option<&str>,
) -> Result<Option<ReleaseInfo>, UpdateCheckError> {
    let base = api_base_url
        .unwrap_or(DEFAULT_GITHUB_API_BASE)
        .trim_end_matches('/');
    let endpoint = format!("{base}/repos/{RELEASE_REPOSITORY}/releases/latest");

    let mut builder = reqwest::Client::builder()
        .timeout(Duration::from_secs(12))
        .redirect(Policy::none());
    if base.starts_with("http://127.0.0.1")
        || base.starts_with("http://localhost")
        || base.starts_with("http://[::1]")
    {
        builder = builder.no_proxy();
    }
    let client = builder
        .build()
        .map_err(|e| UpdateCheckError::Network(e.to_string()))?;

    let response = client
        .get(&endpoint)
        .header("User-Agent", "QingYu")
        .header("Accept", "application/vnd.github+json")
        .send()
        .await
        .map_err(|e| UpdateCheckError::Network(e.to_string()))?;

    let status = response.status().as_u16();
    if status != 200 {
        return Err(UpdateCheckError::HttpStatus(status));
    }

    let bytes = response
        .bytes()
        .await
        .map_err(|e| UpdateCheckError::Network(e.to_string()))?;
    let release: ReleaseInfo = serde_json::from_slice(&bytes)
        .map_err(|e| UpdateCheckError::InvalidResponse(e.to_string()))?;
    if release.draft || release.prerelease {
        return Ok(None);
    }
    if release.version().is_none() {
        return Err(UpdateCheckError::InvalidResponse(format!(
            "unparseable tag_name: {}",
            release.tag_name
        )));
    }
    Ok(Some(release))
}
