//! Display formatting helpers. Pure functions so snapshots stay deterministic.

pub fn bytes(value: u64) -> String {
    const UNITS: [&str; 5] = ["Б", "КБ", "МБ", "ГБ", "ТБ"];
    if value < 1024 {
        return format!("{value} {}", UNITS[0]);
    }
    let mut size = value as f64;
    let mut unit = 0usize;
    while size >= 1024.0 && unit + 1 < UNITS.len() {
        size /= 1024.0;
        unit += 1;
    }
    if size >= 100.0 {
        format!("{size:.0} {}", UNITS[unit])
    } else {
        format!("{size:.1} {}", UNITS[unit])
    }
}

/// Bits/s scaled the way network UIs show throughput (Кбит/с, Мбит/с).
pub fn speed(bits_per_second: f64) -> String {
    let value = bits_per_second.max(0.0);
    if value < 1_000.0 {
        format!("{value:.0} бит/с")
    } else if value < 1_000_000.0 {
        format!("{:.0} Кбит/с", value / 1_000.0)
    } else if value < 1_000_000_000.0 {
        format!("{:.1} Мбит/с", value / 1_000_000.0)
    } else {
        format!("{:.2} Гбит/с", value / 1_000_000_000.0)
    }
}

pub fn uptime(seconds: u64) -> String {
    let hours = seconds / 3600;
    let minutes = (seconds % 3600) / 60;
    let secs = seconds % 60;
    if hours > 0 {
        format!("{hours} ч {minutes:02} мин")
    } else if minutes > 0 {
        format!("{minutes} мин {secs:02} с")
    } else {
        format!("{secs} с")
    }
}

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

/// `1_796_006_400_000` -> `30.11.2026`.
pub fn epoch_date(epoch_millis: i64) -> String {
    if epoch_millis <= 0 {
        return "—".into();
    }
    let days = epoch_millis.div_euclid(86_400_000);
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
    fn bytes_scale_and_round() {
        assert_eq!(bytes(0), "0 Б");
        assert_eq!(bytes(900), "900 Б");
        assert_eq!(bytes(1536), "1.5 КБ");
        assert_eq!(bytes(5 * 1024 * 1024), "5.0 МБ");
        assert_eq!(bytes(120 * 1024 * 1024), "120 МБ");
    }

    #[test]
    fn speeds_use_decimal_units() {
        assert_eq!(speed(0.0), "0 бит/с");
        assert_eq!(speed(1200.0), "1 Кбит/с");
        assert_eq!(speed(2_500_000.0), "2.5 Мбит/с");
    }

    #[test]
    fn uptime_prefers_the_largest_unit() {
        assert_eq!(uptime(9), "9 с");
        assert_eq!(uptime(65), "1 мин 05 с");
        assert_eq!(uptime(3725), "1 ч 02 мин");
    }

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
