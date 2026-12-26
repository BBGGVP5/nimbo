//! GitHub release check and download for the desktop app.
//!
//! The Tauri shell keeps its own installer flow; this module is the shared
//! check/download path used by the Rust shell. Installing the downloaded
//! package is left to the OS (the file is opened after verification).

use std::fs::{self, File, OpenOptions};
use std::io::{Read, Write};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use semver::Version;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::state::UpdateChannel;

const RELEASES_URL: &str = "https://api.github.com/repos/BBGGVP5/nimbo/releases?per_page=20";
const USER_AGENT: &str = "Nimbo-Desktop-Updater";
pub const DOWNLOAD_CANCELLED_ERR: &str = "DOWNLOAD_CANCELLED";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum DownloadStage {
    Connecting,
    Downloading,
    Verifying,
    Ready,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct DownloadProgress {
    pub stage: DownloadStage,
    pub downloaded: u64,
    pub total: u64,
    pub speed_bps: u64,
}

#[derive(Debug, Clone, Serialize)]
pub struct UpdateAsset {
    pub name: String,
    pub url: String,
    pub size: u64,
    pub digest: Option<String>,
    #[serde(default)]
    pub updated_at: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct UpdateInfo {
    pub available: bool,
    #[serde(default)]
    pub is_rebuild: bool,
    pub channel: UpdateChannel,
    pub current_version: String,
    pub latest_version: String,
    pub release_name: String,
    pub notes: Option<String>,
    pub release_url: String,
    pub published_at: Option<String>,
    pub asset: Option<UpdateAsset>,
}

#[derive(Debug, Deserialize)]
struct Release {
    tag_name: String,
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    body: Option<String>,
    #[serde(default)]
    html_url: String,
    #[serde(default)]
    target_commitish: Option<String>,
    #[serde(default)]
    published_at: Option<String>,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    prerelease: bool,
    #[serde(default)]
    assets: Vec<Asset>,
}

#[derive(Debug, Deserialize)]
struct Asset {
    name: String,
    #[serde(default)]
    browser_download_url: String,
    #[serde(default)]
    size: u64,
    #[serde(default)]
    digest: Option<String>,
    #[serde(default)]
    updated_at: Option<String>,
}

pub async fn check(current_version: &str, channel: UpdateChannel) -> Result<UpdateInfo, String> {
    check_with_build(current_version, None, None, channel).await
}

pub async fn check_with_build(
    current_version: &str,
    current_sha: Option<&str>,
    build_time_utc: Option<i64>,
    channel: UpdateChannel,
) -> Result<UpdateInfo, String> {
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(20))
        .build()
        .map_err(|error| error.to_string())?;
    let nonce = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    let url = format!("{RELEASES_URL}&_={nonce}");
    let response = client
        .get(&url)
        .header("Accept", "application/vnd.github+json")
        .header("X-GitHub-Api-Version", "2022-11-28")
        .header("Cache-Control", "no-cache, no-store")
        .header("Pragma", "no-cache")
        .header("User-Agent", USER_AGENT)
        .send()
        .await
        .map_err(|error| error.to_string())?;
    if !response.status().is_success() {
        return Err(format!("GitHub returned HTTP {}", response.status()));
    }
    let text = response.text().await.map_err(|error| error.to_string())?;
    let releases: Vec<Release> =
        serde_json::from_str(&text).map_err(|error| format!("Invalid release list: {error}"))?;

    let release = releases
        .iter()
        .filter(|release| !release.draft)
        .filter(|release| match channel {
            UpdateChannel::Stable => !release.prerelease,
            UpdateChannel::Beta => true,
        })
        .filter(|release| select_asset(&release.assets).is_some())
        .max_by(|left, right| compare_versions(&left.tag_name, &right.tag_name))
        .ok_or_else(|| "No releases with a desktop package".to_owned())?;

    let picked_asset = select_asset(&release.assets);
    Ok(evaluate_release(
        release,
        picked_asset,
        current_version,
        current_sha,
        build_time_utc,
        channel,
    ))
}

fn evaluate_release(
    release: &Release,
    asset: Option<UpdateAsset>,
    current_version: &str,
    current_sha: Option<&str>,
    build_time_utc: Option<i64>,
    channel: UpdateChannel,
) -> UpdateInfo {
    let latest = normalize_version(&release.tag_name);
    let current = normalize_version(current_version);
    let latest_version = Version::parse(&latest).ok();
    let current_parsed = Version::parse(&current).ok();
    let version_newer = match (&latest_version, &current_parsed) {
        (Some(latest), Some(current)) => latest > current,
        _ => latest != current,
    };
    let same_version = match (&latest_version, &current_parsed) {
        (Some(latest), Some(current)) => latest == current,
        _ => latest == current,
    };

    let is_rebuild = if !version_newer && same_version {
        let remote_ts = asset
            .as_ref()
            .and_then(|a| a.updated_at.as_deref())
            .and_then(parse_rfc3339_unix)
            .or_else(|| release.published_at.as_deref().and_then(parse_rfc3339_unix));
        detect_same_version_rebuild(
            current_sha,
            build_time_utc,
            release.target_commitish.as_deref(),
            remote_ts,
        )
    } else {
        false
    };

    UpdateInfo {
        available: version_newer || is_rebuild,
        is_rebuild,
        channel,
        current_version: current,
        latest_version: latest,
        release_name: release
            .name
            .clone()
            .filter(|name| !name.trim().is_empty())
            .unwrap_or_else(|| release.tag_name.clone()),
        notes: release.body.as_deref().and_then(release_notes),
        release_url: release.html_url.clone(),
        published_at: release.published_at.clone(),
        asset,
    }
}

fn is_hex_commit(s: &str) -> bool {
    s.len() >= 7 && s.chars().all(|c| c.is_ascii_hexdigit())
}

fn detect_same_version_rebuild(
    current_sha: Option<&str>,
    build_time_utc: Option<i64>,
    remote_commitish: Option<&str>,
    remote_updated_utc: Option<i64>,
) -> bool {
    let local_sha = current_sha.map(str::trim).filter(|s| is_hex_commit(s));
    let remote_sha = remote_commitish.map(str::trim).filter(|s| is_hex_commit(s));
    if let (Some(local), Some(remote)) = (local_sha, remote_sha) {
        let l = local.to_ascii_lowercase();
        let r = remote.to_ascii_lowercase();
        if r.starts_with(&l) || l.starts_with(&r) {
            return false;
        }
        // Different commit for the same tag: require the remote asset to be newer than our
        // compile time (with a small clock/CI slack) so a local dev build is never downgraded.
        return match (build_time_utc.filter(|&t| t > 0), remote_updated_utc) {
            (Some(local_ts), Some(remote_ts)) => remote_ts > local_ts + 120,
            _ => true,
        };
    }
    match (build_time_utc.filter(|&t| t > 0), remote_updated_utc) {
        (Some(local_ts), Some(remote_ts)) => remote_ts > local_ts + 180,
        _ => false,
    }
}

/// Minimal UTC RFC 3339 parser (`YYYY-MM-DDTHH:MM:SSZ`) for GitHub `updated_at` / `published_at`.
fn parse_rfc3339_unix(value: &str) -> Option<i64> {
    let s = value.trim().strip_suffix('Z')?;
    let (date, time) = s.split_once('T')?;
    let mut d = date.split('-');
    let year: i64 = d.next()?.parse().ok()?;
    let month: i64 = d.next()?.parse().ok()?;
    let day: i64 = d.next()?.parse().ok()?;
    let time_main = time.split('.').next()?;
    let mut t = time_main.split(':');
    let hour: i64 = t.next()?.parse().ok()?;
    let min: i64 = t.next()?.parse().ok()?;
    let sec: i64 = t.next()?.parse().ok()?;
    if !(1..=12).contains(&month) || !(1..=31).contains(&day) || hour > 23 || min > 59 || sec > 59 {
        return None;
    }
    // Howard Hinnant's civil-to-days algorithm (Gregorian calendar).
    let y = year - if month <= 2 { 1 } else { 0 };
    let era = y.div_euclid(400);
    let yoe = y.rem_euclid(400);
    let doy = (153 * (month + if month > 2 { -3 } else { 9 }) + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    Some(days * 86_400 + hour * 3_600 + min * 60 + sec)
}

/// Downloads the release asset into `<data>/updates`, resuming a partial file
/// and verifying the GitHub SHA-256 digest before returning its path.
pub async fn download(asset: &UpdateAsset) -> Result<PathBuf, String> {
    download_with_progress(asset, Arc::new(AtomicBool::new(false)), |_| {}).await
}

/// Same as [`download`], streaming live [`DownloadProgress`] updates and
/// honoring cooperative cancellation via `cancel`.
pub async fn download_with_progress<F>(
    asset: &UpdateAsset,
    cancel: Arc<AtomicBool>,
    mut on_progress: F,
) -> Result<PathBuf, String>
where
    F: FnMut(DownloadProgress),
{
    let dir = crate::commands::nimbo_data_dir()?.join("updates");
    fs::create_dir_all(&dir).map_err(|error| error.to_string())?;
    let file_name = safe_file_name(&asset.name);
    let target = dir.join(&file_name);
    if target.is_file() {
        let valid_size = asset.size == 0 || file_size(&target) == asset.size;
        if valid_size {
            let cached_size = file_size(&target);
            on_progress(DownloadProgress {
                stage: DownloadStage::Verifying,
                downloaded: cached_size,
                total: asset.size.max(cached_size),
                speed_bps: 0,
            });
            if verify_digest(&target, asset.digest.as_deref()).is_ok() {
                on_progress(DownloadProgress {
                    stage: DownloadStage::Ready,
                    downloaded: cached_size,
                    total: asset.size.max(cached_size),
                    speed_bps: 0,
                });
                return Ok(target);
            }
        }
        let _ = fs::remove_file(&target);
    }

    if cancel.load(Ordering::Relaxed) {
        return Err(DOWNLOAD_CANCELLED_ERR.to_owned());
    }

    let partial = dir.join(format!("{file_name}.part"));
    let mut existing = partial.metadata().map(|meta| meta.len()).unwrap_or(0);
    if asset.size > 0 && existing > asset.size {
        let _ = fs::remove_file(&partial);
        existing = 0;
    }

    on_progress(DownloadProgress {
        stage: DownloadStage::Connecting,
        downloaded: existing,
        total: asset.size,
        speed_bps: 0,
    });

    let client = reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(20))
        .read_timeout(Duration::from_secs(30))
        .build()
        .map_err(|error| error.to_string())?;
    let mut request = client.get(&asset.url).header("User-Agent", USER_AGENT);
    if existing > 0 {
        request = request.header("Range", format!("bytes={existing}-"));
    }
    let mut response = request.send().await.map_err(|error| error.to_string())?;
    if cancel.load(Ordering::Relaxed) {
        return Err(DOWNLOAD_CANCELLED_ERR.to_owned());
    }
    let resumed = response.status() == reqwest::StatusCode::PARTIAL_CONTENT;
    if !resumed && existing > 0 {
        let _ = fs::remove_file(&partial);
        existing = 0;
    }
    if !response.status().is_success() && !resumed {
        return Err(format!("Download failed with HTTP {}", response.status()));
    }

    let total = if asset.size > 0 {
        asset.size
    } else if let Some(cl) = response.content_length() {
        if resumed {
            existing.saturating_add(cl)
        } else {
            cl
        }
    } else {
        0
    };

    let mut file = OpenOptions::new()
        .create(true)
        .append(resumed)
        .write(true)
        .truncate(!resumed)
        .open(&partial)
        .map_err(|error| error.to_string())?;

    let mut downloaded = existing;
    let mut window_start = Instant::now();
    let mut window_bytes: u64 = 0;
    let mut speed_bps: u64 = 0;
    let mut last_emit = Instant::now() - Duration::from_secs(1);

    on_progress(DownloadProgress {
        stage: DownloadStage::Downloading,
        downloaded,
        total,
        speed_bps: 0,
    });

    while let Some(chunk) = response.chunk().await.map_err(|error| error.to_string())? {
        if cancel.load(Ordering::Relaxed) {
            let _ = file.flush();
            return Err(DOWNLOAD_CANCELLED_ERR.to_owned());
        }
        file.write_all(&chunk).map_err(|error| error.to_string())?;
        let n = chunk.len() as u64;
        downloaded = downloaded.saturating_add(n);
        window_bytes = window_bytes.saturating_add(n);

        let win_dt = window_start.elapsed();
        if win_dt >= Duration::from_millis(350) {
            let inst_bps = (window_bytes as f64 / win_dt.as_secs_f64()).round() as u64;
            speed_bps = if speed_bps == 0 {
                inst_bps
            } else {
                (speed_bps * 3 + inst_bps * 2) / 5
            };
            window_start = Instant::now();
            window_bytes = 0;
        }

        if last_emit.elapsed() >= Duration::from_millis(75) || (total > 0 && downloaded >= total) {
            last_emit = Instant::now();
            on_progress(DownloadProgress {
                stage: DownloadStage::Downloading,
                downloaded,
                total: total.max(downloaded),
                speed_bps,
            });
        }
    }
    file.flush().map_err(|error| error.to_string())?;
    drop(file);

    if cancel.load(Ordering::Relaxed) {
        return Err(DOWNLOAD_CANCELLED_ERR.to_owned());
    }

    let size = file_size(&partial);
    if asset.size > 0 && size != asset.size {
        return Err(format!("Downloaded {size} bytes, expected {}", asset.size));
    }

    on_progress(DownloadProgress {
        stage: DownloadStage::Verifying,
        downloaded: size,
        total: total.max(size),
        speed_bps: 0,
    });

    verify_digest(&partial, asset.digest.as_deref())?;
    fs::rename(&partial, &target).map_err(|error| error.to_string())?;

    on_progress(DownloadProgress {
        stage: DownloadStage::Ready,
        downloaded: size,
        total: total.max(size),
        speed_bps: 0,
    });

    Ok(target)
}

fn select_asset(assets: &[Asset]) -> Option<UpdateAsset> {
    select_asset_for(assets, std::env::consts::OS, std::env::consts::ARCH)
}

fn select_asset_for(assets: &[Asset], os: &str, arch: &str) -> Option<UpdateAsset> {
    assets
        .iter()
        .filter_map(|asset| asset_score(asset, os, arch).map(|score| (score, asset)))
        .max_by_key(|(score, _)| *score)
        .map(|(_, asset)| UpdateAsset {
            name: asset.name.clone(),
            url: asset.browser_download_url.clone(),
            size: asset.size,
            digest: asset.digest.clone(),
            updated_at: asset.updated_at.clone(),
        })
}

fn asset_score(asset: &Asset, os: &str, arch: &str) -> Option<i32> {
    let name = asset.name.to_ascii_lowercase();
    if name.ends_with(".sig") || name.ends_with(".sha256") || name.ends_with(".sha256sum") {
        return None;
    }
    let foreign: &[&str] = match os {
        "windows" => &["linux", "mac", "darwin", "android", ".apk", "ios"],
        "macos" => &["windows", "win32", "linux", "android", ".apk", "ios"],
        _ => &[
            "windows", "win32", "mac", "darwin", "android", ".apk", "ios",
        ],
    };
    if foreign.iter().any(|token| name.contains(token)) {
        return None;
    }
    let mut score = match os {
        "windows" => {
            if name.ends_with(".exe") || name.ends_with(".msi") || name.contains("windows") {
                35
            } else {
                return None;
            }
        }
        "macos" => {
            if name.ends_with(".dmg") || name.ends_with(".app.tar.gz") || name.contains("mac") {
                35
            } else {
                return None;
            }
        }
        _ => {
            if name.ends_with(".appimage") {
                38
            } else if name.ends_with(".deb") {
                30
            } else if name.ends_with(".rpm") {
                28
            } else if name.ends_with(".tar.gz") {
                20
            } else {
                return None;
            }
        }
    };
    if name.contains("setup") || name.contains("installer") {
        score += 12;
    }
    let arch_tokens: &[&str] = match arch {
        "x86_64" => &["x64", "x86_64", "amd64"],
        "aarch64" => &["arm64", "aarch64"],
        _ => &["x86", "i686", "i386"],
    };
    if arch_tokens.iter().any(|token| name.contains(token)) {
        score += 6;
    } else if os == "windows" || os == "macos" {
        score += 2;
    }
    Some(score)
}

fn release_notes(body: &str) -> Option<String> {
    let mut lines = Vec::new();
    let mut skip_mobile_section = false;
    for raw in body.lines() {
        let trimmed = raw.trim();
        let lower = trimmed.to_ascii_lowercase();
        if lower.contains("<!-- nimbo:android:start") || lower.contains("<!-- nimbo:ios:start") {
            skip_mobile_section = true;
            continue;
        }
        if lower.contains("<!-- nimbo:android:end") || lower.contains("<!-- nimbo:ios:end") {
            skip_mobile_section = false;
            continue;
        }
        if skip_mobile_section {
            continue;
        }
        if trimmed.is_empty() {
            if !lines.is_empty() && lines.last().is_some_and(|line: &String| !line.is_empty()) {
                lines.push(String::new());
            }
            continue;
        }
        if trimmed.starts_with("<!--")
            || trimmed.starts_with('<')
            || trimmed.starts_with('|')
            || trimmed.starts_with("![")
            || trimmed.starts_with("```")
            || lower.starts_with("> [! ")
        {
            continue;
        }
        lines.push(trimmed.to_owned());
    }
    while lines.last().is_some_and(|line| line.is_empty()) {
        lines.pop();
    }
    let text = lines.join("\n");
    (!text.trim().is_empty()).then_some(text)
}

fn compare_versions(left: &str, right: &str) -> std::cmp::Ordering {
    match (
        Version::parse(&normalize_version(left)),
        Version::parse(&normalize_version(right)),
    ) {
        (Ok(left), Ok(right)) => left.cmp(&right),
        _ => normalize_version(left).cmp(&normalize_version(right)),
    }
}

fn normalize_version(value: &str) -> String {
    value
        .trim()
        .trim_start_matches(['v', 'V'])
        .trim()
        .to_owned()
}

fn safe_file_name(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .map(|ch| {
            if ch.is_ascii_alphanumeric() || matches!(ch, '.' | '-' | '_' | '+') {
                ch
            } else {
                '_'
            }
        })
        .collect();
    if cleaned.is_empty() {
        "nimbo-update".to_owned()
    } else {
        cleaned
    }
}

fn file_size(path: &std::path::Path) -> u64 {
    path.metadata().map(|meta| meta.len()).unwrap_or(0)
}

fn verify_digest(path: &std::path::Path, digest: Option<&str>) -> Result<(), String> {
    let Some(digest) = digest else {
        return Ok(());
    };
    let Some(expected) = digest.trim().strip_prefix("sha256:") else {
        return Ok(());
    };
    let mut file = File::open(path).map_err(|error| error.to_string())?;
    let mut hasher = Sha256::new();
    let mut buffer = [0u8; 64 * 1024];
    loop {
        let read = file.read(&mut buffer).map_err(|error| error.to_string())?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    let actual = format!("{:x}", hasher.finalize());
    if actual.eq_ignore_ascii_case(expected.trim()) {
        Ok(())
    } else {
        let _ = fs::remove_file(path);
        Err("Package checksum does not match the release".to_owned())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn asset(name: &str) -> Asset {
        Asset {
            name: name.to_owned(),
            browser_download_url: format!("https://example.com/{name}"),
            size: 1,
            digest: None,
            updated_at: None,
        }
    }

    #[test]
    fn same_version_rebuild_detected_by_sha_and_timestamp() {
        let mut a = asset("NimboSetup_1.4.0-beta.1_x64.exe");
        a.updated_at = Some("2026-12-06T19:00:00Z".into());
        let rel = Release {
            tag_name: "v1.4.0-beta.1".into(),
            name: Some("Nimbo 1.4.0-beta.1".into()),
            body: None,
            html_url: "https://example.com/release".into(),
            target_commitish: Some("e729c89f28359da13d2eaafb2b1dc5e985199e1f".into()),
            published_at: Some("2026-12-06T19:00:00Z".into()),
            draft: false,
            prerelease: true,
            assets: vec![a],
        };
        let picked = select_asset_for(&rel.assets, "windows", "x86_64");
        let older_ts = parse_rfc3339_unix("2026-12-05T12:00:00Z");
        let newer_ts = parse_rfc3339_unix("2026-12-06T20:00:00Z");

        // Older build on another SHA -> detects rebuild!
        let info = evaluate_release(
            &rel,
            picked.clone(),
            "1.4.0-beta.1",
            Some("bb0e767"),
            older_ts,
            UpdateChannel::Beta,
        );
        assert!(info.available && info.is_rebuild);

        // Same commit SHA -> already up to date!
        let same = evaluate_release(
            &rel,
            picked.clone(),
            "1.4.0-beta.1",
            Some("e729c89"),
            older_ts,
            UpdateChannel::Beta,
        );
        assert!(!same.available && !same.is_rebuild);

        // Newer local dev build -> never offers downgrade!
        let local_newer = evaluate_release(
            &rel,
            picked,
            "1.4.0-beta.1",
            Some("fffffff"),
            newer_ts,
            UpdateChannel::Beta,
        );
        assert!(!local_newer.available && !local_newer.is_rebuild);
    }

    #[test]
    fn windows_prefers_the_installer_and_skips_other_platforms() {
        let assets = vec![
            asset("Nimbo-1.4.0.apk"),
            asset("Nimbo-1.4.0-x64-setup.exe"),
            asset("Nimbo-1.4.0-arm64-setup.exe"),
            asset("Nimbo-1.4.0-x86_64.AppImage"),
        ];
        let selected = select_asset_for(&assets, "windows", "x86_64").unwrap();
        assert_eq!(selected.name, "Nimbo-1.4.0-x64-setup.exe");
    }

    #[test]
    fn linux_prefers_the_appimage() {
        let assets = vec![
            asset("nimbo_1.4.0_amd64.deb"),
            asset("Nimbo-1.4.0-x86_64.AppImage"),
        ];
        let selected = select_asset_for(&assets, "linux", "x86_64").unwrap();
        assert_eq!(selected.name, "Nimbo-1.4.0-x86_64.AppImage");
    }

    #[test]
    fn release_notes_drop_tables_and_images() {
        let notes =
            release_notes("## Desktop\n- Native shell\n\n| a | b |\n![shot](x.png)\n- New Year")
                .unwrap();
        assert_eq!(notes, "## Desktop\n- Native shell\n\n- New Year");
    }

    #[test]
    fn versions_sort_numerically() {
        assert!(compare_versions("v1.4.0-beta.2", "1.4.0-beta.1").is_gt());
        assert!(compare_versions("1.10.0", "1.9.9").is_gt());
    }

    #[tokio::test]
    #[ignore = "network: hits the GitHub releases API"]
    async fn live_github_check() {
        let info = check("1.4.0-beta.1", UpdateChannel::Beta)
            .await
            .expect("GitHub check");
        assert!(!info.latest_version.is_empty());
        assert!(!info.release_url.is_empty());
    }
}
