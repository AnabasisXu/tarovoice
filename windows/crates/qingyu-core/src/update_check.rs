use std::fmt;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use chrono::{DateTime, Utc};
use reqwest::redirect::Policy;
use serde::{Deserialize, Serialize};
use thiserror::Error;
use tokio::io::AsyncWriteExt;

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

    /// Selects the Windows NSIS installer asset (`.exe` only; excludes portable `.zip`).
    pub fn preferred_windows_setup_asset(&self) -> Option<&ReleaseAsset> {
        let lower = |a: &&ReleaseAsset| a.name.to_ascii_lowercase();
        self.assets
            .iter()
            .find(|a| lower(a).ends_with("setup.exe"))
            .or_else(|| {
                self.assets.iter().find(|a| {
                    let n = lower(a);
                    n.ends_with(".exe")
                        && (n.contains("win") || n.contains("x64") || n.contains("setup"))
                })
            })
            .or_else(|| self.assets.iter().find(|a| lower(a).ends_with(".exe")))
    }

    /// Selects the `SHA256SUMS.txt` checksum manifest if attached to the release.
    pub fn checksums_asset(&self) -> Option<&ReleaseAsset> {
        self.assets
            .iter()
            .find(|a| a.name.eq_ignore_ascii_case("SHA256SUMS.txt"))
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
    #[error("invalid update URL")]
    InvalidUrl,
    #[error("missing SHA-256 entry for {0}")]
    MissingChecksum(String),
    #[error("SHA-256 checksum mismatch")]
    ChecksumMismatch,
    #[error("download exceeded size limit")]
    FileTooLarge,
    #[error("file I/O error: {0}")]
    Io(String),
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

const MAX_CHECKSUMS_BYTES: u64 = 1024 * 1024;
const MAX_INSTALLER_BYTES: u64 = 512 * 1024 * 1024;

pub fn is_loopback_http(url: &str) -> bool {
    let lower = url.to_ascii_lowercase();
    lower.starts_with("http://127.0.0.1:")
        || lower.starts_with("http://127.0.0.1/")
        || lower.starts_with("http://localhost:")
        || lower.starts_with("http://localhost/")
        || lower.starts_with("http://[::1]:")
        || lower.starts_with("http://[::1]/")
}

fn is_allowed_download_url(url: &str, allow_loopback_http: bool) -> bool {
    let lower = url.to_ascii_lowercase();
    lower.starts_with("https://") || (allow_loopback_http && is_loopback_http(&lower))
}

/// Optional loopback override for local update-flow verification (`QINGYU_UPDATE_API_BASE`).
/// Non-loopback values are ignored so standard traffic always uses `api.github.com`.
pub fn env_update_api_base() -> Option<String> {
    let raw = std::env::var("QINGYU_UPDATE_API_BASE").ok()?;
    let trimmed = raw.trim().trim_end_matches('/');
    if is_loopback_http(&format!("{trimmed}/")) {
        Some(trimmed.to_string())
    } else {
        None
    }
}

/// Parses a `sha256sum` / `shasum -a 256` manifest and returns the lowercase 64-hex digest
/// matching `filename` (case-insensitive basename, stripping optional `*` or `./`).
pub fn parse_sha256_sums(content: &str, filename: &str) -> Option<String> {
    let target = filename.trim().trim_start_matches("./");
    if target.is_empty() {
        return None;
    }
    for line in content.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let mut parts = trimmed.splitn(2, |c: char| c.is_ascii_whitespace());
        let hash = parts.next()?.trim();
        let rest = parts.next()?.trim();
        if hash.len() != 64 || !hash.bytes().all(|b| b.is_ascii_hexdigit()) {
            continue;
        }
        let entry_name = rest
            .strip_prefix('*')
            .unwrap_or(rest)
            .trim()
            .trim_start_matches("./");
        let base = entry_name.rsplit(['/', '\\']).next().unwrap_or(entry_name);
        if base.eq_ignore_ascii_case(target) {
            return Some(hash.to_ascii_lowercase());
        }
    }
    None
}

pub fn format_byte_size(bytes: u64) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = 1024.0 * 1024.0;
    if bytes as f64 >= MB {
        format!("{:.1} MB", bytes as f64 / MB)
    } else if bytes as f64 >= KB {
        format!("{:.0} KB", bytes as f64 / KB)
    } else {
        format!("{bytes} B")
    }
}

struct PartFileGuard(Option<PathBuf>);

impl Drop for PartFileGuard {
    fn drop(&mut self) {
        if let Some(path) = self.0.take() {
            let _ = std::fs::remove_file(path);
        }
    }
}

/// Downloads `checksums_url` and `asset_url`, streaming to a sibling `.part` file, verifies
/// its SHA-256 digest against the entry for `asset_name`, and atomically renames to `dest_path`.
/// If the returned future is dropped/aborted mid-download, the `.part` file is removed.
pub async fn download_and_verify_asset<F>(
    asset_url: &str,
    asset_name: &str,
    checksums_url: &str,
    dest_path: &Path,
    allow_loopback_http: bool,
    mut on_progress: F,
) -> Result<(), UpdateCheckError>
where
    F: FnMut(u64, u64) + Send,
{
    if !is_allowed_download_url(asset_url, allow_loopback_http)
        || !is_allowed_download_url(checksums_url, allow_loopback_http)
    {
        return Err(UpdateCheckError::InvalidUrl);
    }

    let mut builder = reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(15))
        .timeout(Duration::from_secs(1800))
        .redirect(Policy::limited(10));
    if allow_loopback_http && (is_loopback_http(asset_url) || is_loopback_http(checksums_url)) {
        builder = builder.no_proxy();
    }
    let client = builder
        .build()
        .map_err(|e| UpdateCheckError::Network(e.to_string()))?;

    // 1. Fetch and parse SHA256SUMS.txt
    let mut sum_resp = client
        .get(checksums_url)
        .header("User-Agent", "QingYu")
        .send()
        .await
        .map_err(|e| UpdateCheckError::Network(e.to_string()))?;
    if !is_allowed_download_url(sum_resp.url().as_str(), allow_loopback_http) {
        return Err(UpdateCheckError::InvalidUrl);
    }
    let sum_status = sum_resp.status().as_u16();
    if sum_status != 200 {
        return Err(UpdateCheckError::HttpStatus(sum_status));
    }
    let mut sum_bytes = Vec::new();
    while let Some(chunk) = sum_resp
        .chunk()
        .await
        .map_err(|e| UpdateCheckError::Network(e.to_string()))?
    {
        if (sum_bytes.len() as u64).saturating_add(chunk.len() as u64) > MAX_CHECKSUMS_BYTES {
            return Err(UpdateCheckError::FileTooLarge);
        }
        sum_bytes.extend_from_slice(&chunk);
    }
    let sum_text = String::from_utf8(sum_bytes)
        .map_err(|e| UpdateCheckError::InvalidResponse(e.to_string()))?;
    let expected = parse_sha256_sums(&sum_text, asset_name)
        .ok_or_else(|| UpdateCheckError::MissingChecksum(asset_name.to_string()))?;

    // 2. Stream installer into `.part` file while hashing
    if let Some(parent) = dest_path.parent() {
        tokio::fs::create_dir_all(parent)
            .await
            .map_err(|e| UpdateCheckError::Io(e.to_string()))?;
    }
    let mut part_name = dest_path
        .file_name()
        .ok_or_else(|| UpdateCheckError::Io("invalid destination filename".to_string()))?
        .to_os_string();
    part_name.push(".part");
    let part_path = dest_path.with_file_name(part_name);
    let mut guard = PartFileGuard(Some(part_path.clone()));

    let mut resp = client
        .get(asset_url)
        .header("User-Agent", "QingYu")
        .send()
        .await
        .map_err(|e| UpdateCheckError::Network(e.to_string()))?;
    if !is_allowed_download_url(resp.url().as_str(), allow_loopback_http) {
        return Err(UpdateCheckError::InvalidUrl);
    }
    let status = resp.status().as_u16();
    if status != 200 {
        return Err(UpdateCheckError::HttpStatus(status));
    }
    let total = resp.content_length().unwrap_or(0);
    if total > MAX_INSTALLER_BYTES {
        return Err(UpdateCheckError::FileTooLarge);
    }

    let mut hasher = Sha256Hasher::new();
    let mut downloaded: u64 = 0;
    let mut last_reported: u64 = 0;
    let mut last_tick = Instant::now();
    on_progress(0, total);

    {
        let mut file = tokio::fs::File::create(&part_path)
            .await
            .map_err(|e| UpdateCheckError::Io(e.to_string()))?;
        while let Some(chunk) = resp
            .chunk()
            .await
            .map_err(|e| UpdateCheckError::Network(e.to_string()))?
        {
            downloaded = downloaded.saturating_add(chunk.len() as u64);
            if downloaded > MAX_INSTALLER_BYTES {
                return Err(UpdateCheckError::FileTooLarge);
            }
            file.write_all(&chunk)
                .await
                .map_err(|e| UpdateCheckError::Io(e.to_string()))?;
            hasher.update(&chunk);
            if downloaded.saturating_sub(last_reported) >= 65_536
                || last_tick.elapsed() >= Duration::from_millis(100)
            {
                last_reported = downloaded;
                last_tick = Instant::now();
                on_progress(downloaded, total);
            }
        }
        file.flush()
            .await
            .map_err(|e| UpdateCheckError::Io(e.to_string()))?;
        file.sync_all()
            .await
            .map_err(|e| UpdateCheckError::Io(e.to_string()))?;
    }
    on_progress(downloaded, total.max(downloaded));

    let actual = hasher.finalize_hex();
    if actual != expected {
        return Err(UpdateCheckError::ChecksumMismatch);
    }

    let _ = tokio::fs::remove_file(dest_path).await;
    tokio::fs::rename(&part_path, dest_path)
        .await
        .map_err(|e| UpdateCheckError::Io(e.to_string()))?;
    guard.0 = None;
    Ok(())
}

/// Minimal FIPS 180-4 SHA-256 implementation (avoids adding new crates to Cargo.lock).
#[derive(Clone)]
pub struct Sha256Hasher {
    state: [u32; 8],
    buf: [u8; 64],
    buf_len: usize,
    total_bits: u64,
}

impl Default for Sha256Hasher {
    fn default() -> Self {
        Self::new()
    }
}

impl Sha256Hasher {
    pub fn new() -> Self {
        Self {
            state: [
                0x6a09_e667, 0xbb67_ae85, 0x3c6e_f372, 0xa54f_f53a,
                0x510e_527f, 0x9b05_688c, 0x1f83_d9ab, 0x5be0_cd19,
            ],
            buf: [0u8; 64],
            buf_len: 0,
            total_bits: 0,
        }
    }

    pub fn update(&mut self, mut data: &[u8]) {
        self.total_bits = self.total_bits.wrapping_add((data.len() as u64) << 3);
        if self.buf_len > 0 {
            let take = (64 - self.buf_len).min(data.len());
            self.buf[self.buf_len..self.buf_len + take].copy_from_slice(&data[..take]);
            self.buf_len += take;
            data = &data[take..];
            if self.buf_len == 64 {
                let block = self.buf;
                self.compress(&block);
                self.buf_len = 0;
            }
        }
        while data.len() >= 64 {
            let block: [u8; 64] = data[..64].try_into().expect("64 bytes");
            self.compress(&block);
            data = &data[64..];
        }
        if !data.is_empty() {
            self.buf[..data.len()].copy_from_slice(data);
            self.buf_len = data.len();
        }
    }

    pub fn finalize_hex(mut self) -> String {
        let bit_len = self.total_bits;
        self.buf[self.buf_len] = 0x80;
        self.buf_len += 1;
        if self.buf_len > 56 {
            self.buf[self.buf_len..64].fill(0);
            let block = self.buf;
            self.compress(&block);
            self.buf_len = 0;
        }
        self.buf[self.buf_len..56].fill(0);
        self.buf[56..64].copy_from_slice(&bit_len.to_be_bytes());
        let block = self.buf;
        self.compress(&block);
        let mut out = String::with_capacity(64);
        for word in self.state {
            use std::fmt::Write;
            let _ = write!(&mut out, "{word:08x}");
        }
        out
    }

    fn compress(&mut self, block: &[u8; 64]) {
        const K: [u32; 64] = [
            0x428a_2f98, 0x7137_4491, 0xb5c0_fbcf, 0xe9b5_dba5,
            0x3956_c25b, 0x59f1_11f1, 0x923f_82a4, 0xab1c_5ed5,
            0xd807_aa98, 0x1283_5b01, 0x2431_85be, 0x550c_7dc3,
            0x72be_5d74, 0x80de_b1fe, 0x9bdc_06a7, 0xc19b_f174,
            0xe49b_69c1, 0xefbe_4786, 0x0fc1_9dc6, 0x240c_a1cc,
            0x2de9_2c6f, 0x4a74_84aa, 0x5cb0_a9dc, 0x76f9_88da,
            0x983e_5152, 0xa831_c66d, 0xb003_27c8, 0xbf59_7fc7,
            0xc6e0_0bf3, 0xd5a7_9147, 0x06ca_6351, 0x1429_2967,
            0x27b7_0a85, 0x2e1b_2138, 0x4d2c_6dfc, 0x5338_0d13,
            0x650a_7354, 0x766a_0abb, 0x81c2_c92e, 0x9272_2c85,
            0xa2bf_e8a1, 0xa81a_664b, 0xc24b_8b70, 0xc76c_51a3,
            0xd192_e819, 0xd699_0624, 0xf40e_3585, 0x106a_a070,
            0x19a4_c116, 0x1e37_6c08, 0x2748_774c, 0x34b0_bcb5,
            0x391c_0cb3, 0x4ed8_aa4a, 0x5b9c_ca4f, 0x682e_6ff3,
            0x748f_82ee, 0x78a5_636f, 0x84c8_7814, 0x8cc7_0208,
            0x90be_fffa, 0xa450_6ceb, 0xbef9_a3f7, 0xc671_78f2,
        ];
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([
                block[i * 4],
                block[i * 4 + 1],
                block[i * 4 + 2],
                block[i * 4 + 3],
            ]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut h] = self.state;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let t1 = h
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);
            h = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }
        self.state[0] = self.state[0].wrapping_add(a);
        self.state[1] = self.state[1].wrapping_add(b);
        self.state[2] = self.state[2].wrapping_add(c);
        self.state[3] = self.state[3].wrapping_add(d);
        self.state[4] = self.state[4].wrapping_add(e);
        self.state[5] = self.state[5].wrapping_add(f);
        self.state[6] = self.state[6].wrapping_add(g);
        self.state[7] = self.state[7].wrapping_add(h);
    }
}

pub fn sha256_hex(data: &[u8]) -> String {
    let mut h = Sha256Hasher::new();
    h.update(data);
    h.finalize_hex()
}
