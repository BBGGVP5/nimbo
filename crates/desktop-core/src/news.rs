//! Project news feed for the Rust desktop shells.
//!
//! This is a third mirror of the shared Kotlin parser and `apps/ui/src/lib/projectNews.ts`.
//! The filters, summary rules and load order must match them exactly;
//! `news/fixtures/releases-expected.json` is the shared oracle.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::Duration;

use regex::Regex;
use serde::{Deserialize, Serialize};

use crate::platform::AppHandle;

pub const PROJECT_NEWS_URL: &str =
    "https://api.github.com/repos/BBGGVP5/nimbo/releases?per_page=10";
pub const PROJECT_NEWS_MAX_ITEMS: usize = 10;
pub const PROJECT_NEWS_SUMMARY_LIMIT: usize = 200;
pub const PROJECT_NEWS_CACHE_TTL_MILLIS: u64 = 6 * 60 * 60 * 1000;
pub const PROJECT_NEWS_CACHE_FILE: &str = "news-cache.json";
pub const PROJECT_NEWS_FETCH_TIMEOUT: Duration = Duration::from_secs(8);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum NewsOrigin {
    Network,
    Cache,
    Fallback,
    None,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NewsItem {
    pub id: i64,
    pub tag: String,
    pub title: String,
    pub summary: String,
    pub published_at: String,
    pub url: String,
    pub prerelease: bool,
    pub version: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NewsCache {
    pub fetched_at_epoch_millis: u64,
    pub items: Vec<NewsItem>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewsSnapshot {
    pub items: Vec<NewsItem>,
    pub origin: NewsOrigin,
    pub fetched_at_epoch_millis: u64,
}

pub fn is_release_url_allowed(url: &str) -> bool {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"(?i)^https://github\.com/BBGGVP5/nimbo(?:/.*)?$").expect("release url regex")
    })
    .is_match(url.trim())
}

fn version_tag_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"^[vV]?[0-9]+\.[0-9]+(?:\.[0-9]+)?(?:[-+][0-9A-Za-z.\-]+)?$")
            .expect("version tag regex")
    })
}

pub fn summarize_project_news(body: &str, limit: usize) -> String {
    if body.trim().is_empty() {
        return String::new();
    }
    let code_fence = Regex::new(r"(?s)```.*?```").expect("code fence regex");
    let html_tag = Regex::new(r"<[^>]+>").expect("html tag regex");
    let heading = Regex::new(r"^#{1,6}\s").expect("heading regex");
    let horizontal_rule = Regex::new(r"^(-{3,}|\*{3,}|_{3,})$").expect("rule regex");
    let table_row = Regex::new(r"^\|.*\|?$").expect("table regex");
    let alert = Regex::new(r"^\[![A-Za-z]+\]$").expect("alert regex");

    let flattened = code_fence.replace_all(body, " ").into_owned();
    let flattened = html_tag.replace_all(&flattened, " ").into_owned();

    let mut kept = Vec::new();
    for raw in flattened.split('\n') {
        let line = raw.trim();
        if line.is_empty()
            || heading.is_match(line)
            || horizontal_rule.is_match(line)
            || table_row.is_match(line)
        {
            continue;
        }
        let stripped = strip_inline_markdown(line);
        if stripped.is_empty() || alert.is_match(&stripped) {
            continue;
        }
        if stripped.to_lowercase().starts_with("full changelog") {
            continue;
        }
        kept.push(stripped);
    }

    let joined = kept.join(" ");
    let collapsed = joined.split_whitespace().collect::<Vec<_>>().join(" ");
    truncate(&collapsed, limit)
}

fn strip_inline_markdown(line: &str) -> String {
    static BLOCK_QUOTE: OnceLock<Regex> = OnceLock::new();
    static LIST_BULLET: OnceLock<Regex> = OnceLock::new();
    static IMAGE: OnceLock<Regex> = OnceLock::new();
    static LINK: OnceLock<Regex> = OnceLock::new();
    static EMPHASIS: OnceLock<Regex> = OnceLock::new();
    static HTML_TAG: OnceLock<Regex> = OnceLock::new();

    let block_quote = BLOCK_QUOTE.get_or_init(|| Regex::new(r"^>\s?").expect("quote regex"));
    let list_bullet =
        LIST_BULLET.get_or_init(|| Regex::new(r"^([-*+]|[0-9]+\.)\s+").expect("list regex"));
    let image = IMAGE.get_or_init(|| Regex::new(r"!\[[^\]]*\]\([^)]*\)").expect("image regex"));
    let link = LINK.get_or_init(|| Regex::new(r"\[([^\]]+)\]\([^)]*\)").expect("link regex"));
    let emphasis = EMPHASIS.get_or_init(|| Regex::new(r"_([^_]+)_").expect("emphasis regex"));
    let html_tag = HTML_TAG.get_or_init(|| Regex::new(r"<[^>]+>").expect("html tag regex"));

    let text = block_quote.replace(line, "").into_owned();
    let text = list_bullet.replace(&text, "").into_owned();
    let text = image.replace_all(&text, "").into_owned();
    let text = link.replace_all(&text, "$1").into_owned();
    let text = text.replace("**", "").replace("__", "").replace("~~", "");
    let text = emphasis.replace_all(&text, "$1").into_owned();
    let text = text.replace(['*', '`'], "");
    let text = html_tag.replace_all(&text, " ").into_owned();
    text.trim().to_owned()
}

fn truncate(text: &str, limit: usize) -> String {
    if text.encode_utf16().count() <= limit {
        return text.to_owned();
    }
    // Slice by UTF-16 length like the JS/Kotlin implementations, without
    // splitting a surrogate pair.
    let mut used = 0usize;
    let mut cut_at = 0usize;
    for (index, ch) in text.char_indices() {
        let width = ch.len_utf16();
        if used + width > limit {
            break;
        }
        used += width;
        cut_at = index + ch.len_utf8();
    }
    let hard = &text[..cut_at];
    let boundary = hard.rfind(' ');
    let cut = match boundary {
        Some(at) if at >= limit / 2 => &hard[..at],
        _ => hard,
    };
    let trimmed = cut.trim_end_matches(|ch: char| {
        ch.is_whitespace() || matches!(ch, ',' | ';' | ':' | '-' | '\u{2014}' | '(' | '"' | '\'')
    });
    format!("{}…", trimmed.trim_end())
}

fn item_from_release(raw: &serde_json::Value) -> Option<NewsItem> {
    let release = raw.as_object()?;
    if release.get("draft").and_then(|value| value.as_bool()) == Some(true) {
        return None;
    }
    let tag = release
        .get("tag_name")
        .and_then(|value| value.as_str())
        .unwrap_or("")
        .trim()
        .to_owned();
    if tag.is_empty() || !version_tag_re().is_match(&tag) {
        return None;
    }
    let url = release
        .get("html_url")
        .and_then(|value| value.as_str())
        .unwrap_or("")
        .trim()
        .to_owned();
    if !is_release_url_allowed(&url) {
        return None;
    }
    let name = release
        .get("name")
        .and_then(|value| value.as_str())
        .unwrap_or("")
        .trim()
        .to_owned();
    let body = release
        .get("body")
        .and_then(|value| value.as_str())
        .unwrap_or("");
    let id = release
        .get("id")
        .and_then(|value| value.as_i64())
        .or_else(|| {
            release
                .get("id")
                .and_then(|value| value.as_f64())
                .filter(|value| value.is_finite())
                .map(|value| value as i64)
        })
        .unwrap_or_else(|| hash_string(&tag));
    Some(NewsItem {
        id,
        title: if name.is_empty() { tag.clone() } else { name },
        tag: tag.clone(),
        summary: summarize_project_news(body, PROJECT_NEWS_SUMMARY_LIMIT),
        published_at: release
            .get("published_at")
            .and_then(|value| value.as_str())
            .unwrap_or("")
            .to_owned(),
        url,
        prerelease: release.get("prerelease").and_then(|value| value.as_bool()) == Some(true),
        version: tag.trim_start_matches(['v', 'V']).to_owned(),
    })
}

fn hash_string(value: &str) -> i64 {
    let mut hash: i32 = 0;
    for unit in value.encode_utf16() {
        hash = hash
            .wrapping_shl(5)
            .wrapping_sub(hash)
            .wrapping_add(i32::from(unit));
    }
    i64::from(hash)
}

/// `None` means "not a JSON array"; `Some(vec![])` means "no releases".
pub fn parse_project_news_payload(payload: &serde_json::Value) -> Option<Vec<NewsItem>> {
    let releases = payload.as_array()?;
    let mut items = releases
        .iter()
        .filter_map(item_from_release)
        .collect::<Vec<_>>();
    items.sort_by(|left, right| {
        right
            .published_at
            .cmp(&left.published_at)
            .then_with(|| right.id.cmp(&left.id))
    });
    items.truncate(PROJECT_NEWS_MAX_ITEMS);
    Some(items)
}

pub fn parse_project_news(raw: &str) -> Option<Vec<NewsItem>> {
    let value: serde_json::Value = serde_json::from_str(raw).ok()?;
    parse_project_news_payload(&value)
}

pub fn encode_project_news_cache(cache: &NewsCache) -> String {
    serde_json::to_string(cache).unwrap_or_else(|_| "{}".into())
}

pub fn decode_project_news_cache(raw: &str) -> Option<NewsCache> {
    let value: serde_json::Value = serde_json::from_str(raw).ok()?;
    let object = value.as_object()?;
    let fetched = object.get("fetchedAtEpochMillis")?.as_u64()?;
    let items = object.get("items")?.as_array()?;
    let items = items.iter().filter_map(normalize_item).collect::<Vec<_>>();
    Some(NewsCache {
        fetched_at_epoch_millis: fetched,
        items,
    })
}

fn normalize_item(raw: &serde_json::Value) -> Option<NewsItem> {
    let item = raw.as_object()?;
    let id = item.get("id")?.as_i64()?;
    let tag = item.get("tag")?.as_str()?.to_owned();
    let url = item.get("url")?.as_str()?.to_owned();
    if !is_release_url_allowed(&url) {
        return None;
    }
    Some(NewsItem {
        id,
        title: item
            .get("title")
            .and_then(|value| value.as_str())
            .map(str::to_owned)
            .unwrap_or_else(|| tag.clone()),
        summary: item
            .get("summary")
            .and_then(|value| value.as_str())
            .unwrap_or("")
            .to_owned(),
        published_at: item
            .get("publishedAt")
            .and_then(|value| value.as_str())
            .unwrap_or("")
            .to_owned(),
        prerelease: item.get("prerelease").and_then(|value| value.as_bool()) == Some(true),
        version: item
            .get("version")
            .and_then(|value| value.as_str())
            .map(str::to_owned)
            .unwrap_or_else(|| tag.trim_start_matches(['v', 'V']).to_owned()),
        tag,
        url,
    })
}

pub fn is_project_news_cache_fresh(cache: &NewsCache, now_epoch_millis: u64, ttl: u64) -> bool {
    now_epoch_millis.saturating_sub(cache.fetched_at_epoch_millis) <= ttl
}

fn cache_path(app: &AppHandle) -> Option<PathBuf> {
    app.path()
        .app_cache_dir()
        .ok()
        .map(|dir| dir.join(PROJECT_NEWS_CACHE_FILE))
}

fn read_cache(path: &Path) -> Option<NewsCache> {
    let raw = std::fs::read_to_string(path).ok()?;
    decode_project_news_cache(&raw)
}

fn write_cache(path: &Path, cache: &NewsCache) {
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let _ = std::fs::write(path, encode_project_news_cache(cache));
}

pub fn now_epoch_millis() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_millis() as u64)
        .unwrap_or_default()
}

/// Same five rules as Kotlin and TypeScript: fresh cache wins, network refresh
/// fills the cache, failures fall back to the (stale) cache and then the
/// bundled releases. `origin: None` is the only state that shows Retry.
pub async fn load_project_news(
    app: &AppHandle,
    now_epoch_millis: u64,
    force_refresh: bool,
    fallback: &str,
    user_agent: &str,
) -> NewsSnapshot {
    let path = cache_path(app);
    let cached = path.as_deref().and_then(read_cache);
    if !force_refresh {
        if let Some(cache) = &cached {
            if is_project_news_cache_fresh(cache, now_epoch_millis, PROJECT_NEWS_CACHE_TTL_MILLIS) {
                return snapshot(cache, NewsOrigin::Cache);
            }
        }
    }

    if let Some(items) = fetch_releases(user_agent).await {
        let fresh = NewsCache {
            fetched_at_epoch_millis: now_epoch_millis,
            items,
        };
        if let Some(path) = &path {
            write_cache(path, &fresh);
        }
        return snapshot(&fresh, NewsOrigin::Network);
    }

    if let Some(cache) = &cached {
        return snapshot(cache, NewsOrigin::Cache);
    }

    let bundled = parse_project_news(fallback)
        .map(|items| NewsCache {
            fetched_at_epoch_millis: 0,
            items,
        })
        .unwrap_or(NewsCache {
            fetched_at_epoch_millis: 0,
            items: Vec::new(),
        });
    let origin = if bundled.items.is_empty() {
        NewsOrigin::None
    } else {
        NewsOrigin::Fallback
    };
    snapshot(&bundled, origin)
}

async fn fetch_releases(user_agent: &str) -> Option<Vec<NewsItem>> {
    let client = reqwest::Client::builder()
        .timeout(PROJECT_NEWS_FETCH_TIMEOUT)
        .build()
        .ok()?;
    let response = client
        .get(PROJECT_NEWS_URL)
        .header("Accept", "application/vnd.github+json")
        .header("User-Agent", user_agent)
        .send()
        .await
        .ok()?;
    if !response.status().is_success() {
        return None;
    }
    parse_project_news(&response.text().await.ok()?)
}

fn snapshot(cache: &NewsCache, origin: NewsOrigin) -> NewsSnapshot {
    NewsSnapshot {
        items: cache.items.clone(),
        origin,
        fetched_at_epoch_millis: cache.fetched_at_epoch_millis,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = include_str!("../../../news/fixtures/releases-sample.json");
    const EXPECTED: &str = include_str!("../../../news/fixtures/releases-expected.json");

    #[test]
    fn rust_parser_matches_the_shared_fixture() {
        let items = parse_project_news(SAMPLE).expect("fixture is an array");
        let expected: serde_json::Value = serde_json::from_str(EXPECTED).unwrap();
        let actual = serde_json::to_value(&items).unwrap();
        assert_eq!(actual, expected);
    }

    #[test]
    fn only_version_tags_on_project_urls_are_kept() {
        let payload = serde_json::json!([
            {"id": 1, "tag_name": "android-deps", "html_url": "https://github.com/BBGGVP5/nimbo/releases/tag/android-deps"},
            {"id": 2, "tag_name": "v9.9.9", "html_url": "https://github.com/other/repo/releases/tag/v9.9.9"},
            {"id": 3, "tag_name": "v9.9.8", "html_url": "https://github.com/BBGGVP5/nimbo/releases/tag/v9.9.8"},
            {"id": 4, "tag_name": "V1.2", "html_url": "https://github.com/BBGGVP5/nimbo/releases/tag/V1.2", "draft": true}
        ]);
        let items = parse_project_news_payload(&payload).unwrap();
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].tag, "v9.9.8");
    }

    #[test]
    fn summaries_drop_tables_images_alerts_and_changelogs() {
        let body = "# Заголовок\n\n> [!IMPORTANT]\n- **Главное**: `ядро` обновлено\n\n| a | b |\n|---|---|\n| 1 | 2 |\n\n![shot](https://example.com/a.png)\n\n[Ссылка](https://example.com) и _курсив_\n\nFull Changelog: https://example.com";
        let summary = summarize_project_news(body, PROJECT_NEWS_SUMMARY_LIMIT);
        assert_eq!(summary, "Главное: ядро обновлено Ссылка и курсив");
    }

    #[test]
    fn cache_round_trips_and_respects_the_ttl() {
        let items = parse_project_news(SAMPLE).unwrap();
        let cache = NewsCache {
            fetched_at_epoch_millis: 1_000,
            items,
        };
        let encoded = encode_project_news_cache(&cache);
        let decoded = decode_project_news_cache(&encoded).unwrap();
        assert_eq!(decoded, cache);
        assert!(is_project_news_cache_fresh(
            &cache,
            1_000 + 6 * 60 * 60 * 1000,
            PROJECT_NEWS_CACHE_TTL_MILLIS
        ));
        assert!(!is_project_news_cache_fresh(
            &cache,
            1_001 + 6 * 60 * 60 * 1000,
            PROJECT_NEWS_CACHE_TTL_MILLIS
        ));
    }

    #[test]
    fn malformed_payloads_are_rejected_but_empty_arrays_are_valid() {
        assert!(parse_project_news("not json").is_none());
        assert!(parse_project_news("{}").is_none());
        assert_eq!(parse_project_news("[]"), Some(Vec::new()));
    }
}
