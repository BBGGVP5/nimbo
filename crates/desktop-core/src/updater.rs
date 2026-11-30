//! GitHub release check and download for the desktop app.
//!
//! The Tauri shell keeps its own installer flow; this module is the shared
//! check/download path used by the Rust shell. Installing the downloaded
//! package is left to the OS (the file is opened after verification).

use std::fs::{self, File, OpenOptions};
use std::io::{Read, Write};
use std::path::PathBuf;
use std::time::Duration;

use semver::Version;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::state::UpdateChannel;

const RELEASES_URL: &str = "https://api.github.com/repos/BBGGVP5/nimbo/releases?per_page=20";
const USER_AGENT: &str = "Nimbo-Desktop-Updater";

#[derive(Debug, Clone, Serialize)]
pub struct UpdateAsset {
    pub name: String,
    pub url: String,
    pub size: u64,
    pub digest: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct UpdateInfo {
    pub available: bool,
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
}

pub async fn check(current_version: &str, channel: UpdateChannel) -> Result<UpdateInfo, String> {
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(20))
        .build()
        .map_err(|error| error.to_string())?;
    let response = client
        .get(RELEASES_URL)
        .header("Accept", "application/vnd.github+json")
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

    let latest = normalize_version(&release.tag_name);
    let current = normalize_version(current_version);
    let latest_version = Version::parse(&latest).ok();
    let current_parsed = Version::parse(&current).ok();
    let available = match (&latest_version, &current_parsed) {
        (Some(latest), Some(current)) => latest > current,
        _ => latest != current,
    };

    Ok(UpdateInfo {
        available,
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
        asset: select_asset(&release.assets),
    })
}

/// Downloads the release asset into `<data>/updates`, resuming a partial file
/// and verifying the GitHub SHA-256 digest before returning its path.
pub async fn download(asset: &UpdateAsset) -> Result<PathBuf, String> {
    let dir = crate::commands::nimbo_data_dir()?.join("updates");
    fs::create_dir_all(&dir).map_err(|error| error.to_string())?;
    let file_name = safe_file_name(&asset.name);
    let target = dir.join(&file_name);
    if target.is_file() {
        let valid_size = asset.size == 0 || file_size(&target) == asset.size;
        if valid_size && verify_digest(&target, asset.digest.as_deref()).is_ok() {
            return Ok(target);
        }
        let _ = fs::remove_file(&target);
    }

    let partial = dir.join(format!("{file_name}.part"));
    let mut existing = partial.metadata().map(|meta| meta.len()).unwrap_or(0);
    if asset.size > 0 && existing > asset.size {
        let _ = fs::remove_file(&partial);
        existing = 0;
    }

    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(60))
        .build()
        .map_err(|error| error.to_string())?;
    let mut request = client.get(&asset.url).header("User-Agent", USER_AGENT);
    if existing > 0 {
        request = request.header("Range", format!("bytes={existing}-"));
    }
    let mut response = request.send().await.map_err(|error| error.to_string())?;
    let resumed = response.status() == reqwest::StatusCode::PARTIAL_CONTENT;
    if !resumed && existing > 0 {
        let _ = fs::remove_file(&partial);
    }
    if !response.status().is_success() && !resumed {
        return Err(format!("Download failed with HTTP {}", response.status()));
    }

    let mut file = OpenOptions::new()
        .create(true)
        .append(resumed)
        .write(true)
        .truncate(!resumed)
        .open(&partial)
        .map_err(|error| error.to_string())?;
    while let Some(chunk) = response.chunk().await.map_err(|error| error.to_string())? {
        file.write_all(&chunk).map_err(|error| error.to_string())?;
    }
    file.flush().map_err(|error| error.to_string())?;
    drop(file);

    let size = file_size(&partial);
    if asset.size > 0 && size != asset.size {
        return Err(format!("Downloaded {size} bytes, expected {}", asset.size));
    }
    verify_digest(&partial, asset.digest.as_deref())?;
    fs::rename(&partial, &target).map_err(|error| error.to_string())?;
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
    for raw in body.lines() {
        let trimmed = raw.trim();
        let lower = trimmed.to_ascii_lowercase();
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
        }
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
