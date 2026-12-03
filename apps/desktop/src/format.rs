//! Display formatting helpers. Pure functions so snapshots stay deterministic.

/// `2026-11-10T16:25:00Z` -> `10.11.2026`.
pub fn iso_date(value: &str) -> String {
    let date = value.get(..10).unwrap_or(value);
    let mut parts = date.split('-');
    let (Some(year), Some(month), Some(day)) = (parts.next(), parts.next(), parts.next()) else {
        return value.to_owned();
    };
    if year.len() != 4 || month.len() != 2 || day.len() != 2 {
        return value.to_owned();
    }
    format!("{day}.{month}.{year}")
}

#[allow(dead_code)]
pub fn ping(latency_ms: Option<u64>) -> String {
    match latency_ms {
        Some(value) => format!("{value} мс"),
        None => "—".into(),
    }
}

pub fn shorten(value: &str, limit: usize) -> String {
    let count = value.chars().count();
    if count <= limit {
        return value.to_owned();
    }
    let mut out: String = value.chars().take(limit.saturating_sub(1)).collect();
    out.push('…');
    out
}

/// Epoch milliseconds shifted into the device time zone (React formats with the
/// browser's local zone).
pub fn local_ms(epoch_millis: i64) -> i64 {
    epoch_millis + crate::screens::home::local_offset_minutes() * 60_000
}

/// `1_796_006_400_000` -> `30.11.2026` (local date).
pub fn epoch_date(epoch_millis: i64) -> String {
    if epoch_millis <= 0 {
        return "—".into();
    }
    let days = local_ms(epoch_millis).div_euclid(86_400_000);
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    format!("{day:02}.{month:02}.{y:04}")
}

/// Strips scheme and trailing slash so long subscription URLs fit one line.
pub fn compact_url(value: &str) -> String {
    let stripped = value
        .trim_start_matches("https://")
        .trim_start_matches("http://");
    stripped.trim_end_matches('/').to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn iso_dates_are_reformatted_but_garbage_is_kept() {
        assert_eq!(iso_date("2026-11-10T16:25:00Z"), "10.11.2026");
        assert_eq!(iso_date("nope"), "nope");
    }

    #[test]
    fn shortening_never_splits_characters() {
        assert_eq!(shorten("привет", 10), "привет");
        assert_eq!(shorten("привет", 4), "при…");
    }

    #[test]
    fn urls_lose_scheme_and_trailing_slash() {
        assert_eq!(compact_url("https://example.com/a/"), "example.com/a");
    }
}
