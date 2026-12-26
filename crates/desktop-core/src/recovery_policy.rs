pub fn may_recover(
    ticket: u64,
    current: u64,
    server: &str,
    active: Option<&str>,
    attempt: usize,
) -> bool {
    ticket == current && active == Some(server) && attempt < 3
}

pub fn retry_delay_ms(attempt: usize) -> u64 {
    [2_000, 5_000, 10_000][attempt.min(2)]
}

pub fn accepts_wake(now: u64, previous: u64) -> bool {
    previous == 0 || now.saturating_sub(previous) >= 30_000
}

fn is_adblock_label(name: &str) -> bool {
    let lower = name.to_lowercase();
    [
        "adblock",
        "ad-block",
        "ad_block",
        "ad block",
        "адблок",
        "без рекламы",
        "no ads",
        "noads",
    ]
    .iter()
    .any(|needle| lower.contains(needle))
}

fn is_bypass_label(name: &str) -> bool {
    let lower = name.to_lowercase();
    [
        "обход",
        "bypass",
        "whitelist",
        "white list",
        "белый список",
        "lte",
    ]
    .iter()
    .any(|needle| lower.contains(needle))
}

/// Подбирает лучший резервный сервер при отказе активного узла:
/// та же подписка -> та же категория (AdBlock/Bypass) -> избранное -> меньший пинг.
pub fn pick_failover_candidate(
    current_id: &str,
    current_sub_url: &str,
    current_name: &str,
    servers: &[(String, String, String, Option<u64>)],
    favorites: &std::collections::HashSet<String>,
    failed_ids: &std::collections::HashSet<String>,
) -> Option<String> {
    let cur_adblock = is_adblock_label(current_name);
    let cur_bypass = is_bypass_label(current_name);

    servers
        .iter()
        .filter(|(id, _, _, _)| id != current_id && !failed_ids.contains(id))
        .min_by_key(|(id, sub_url, name, ping_ms)| {
            let same_sub = if !current_sub_url.is_empty() && sub_url == current_sub_url {
                0u8
            } else {
                1u8
            };
            let same_cat = if (cur_adblock && is_adblock_label(name))
                || (cur_bypass && is_bypass_label(name))
                || (!cur_adblock
                    && !cur_bypass
                    && !is_adblock_label(name)
                    && !is_bypass_label(name))
            {
                0u8
            } else {
                1u8
            };
            let not_fav = if favorites.contains(id) { 0u8 } else { 1u8 };
            let missing_ping = if ping_ms.is_some() { 0u8 } else { 1u8 };
            let ping = ping_ms.unwrap_or(u64::MAX);
            (same_sub, same_cat, not_fav, missing_ping, ping)
        })
        .map(|(id, _, _, _)| id.clone())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn duplicate_wake_is_ignored() {
        assert!(accepts_wake(100_000, 0));
        assert!(!accepts_wake(110_000, 100_000));
        assert!(!accepts_wake(90_000, 100_000));
        assert!(accepts_wake(135_000, 100_000));
    }
    #[test]
    fn manual_action_invalidates_ticket() {
        assert!(!may_recover(3, 4, "a", Some("a"), 0));
    }
    #[test]
    fn server_change_invalidates_ticket() {
        assert!(!may_recover(3, 3, "a", Some("b"), 0));
        assert!(!may_recover(3, 3, "a", None, 0));
    }
    #[test]
    fn recovery_is_bounded() {
        assert!(may_recover(3, 3, "a", Some("a"), 0));
        assert!(may_recover(3, 3, "a", Some("a"), 2));
        assert!(!may_recover(3, 3, "a", Some("a"), 3));
    }
    #[test]
    fn delay_is_bounded_and_allows_network_to_settle() {
        assert_eq!(retry_delay_ms(0), 2_000);
        assert_eq!(retry_delay_ms(1), 5_000);
        assert_eq!(retry_delay_ms(2), 10_000);
    }

    #[test]
    fn failover_prefers_same_sub_category_favorites_and_lowest_ping() {
        let mut favs = std::collections::HashSet::new();
        favs.insert("de-fav".to_owned());
        let mut failed = std::collections::HashSet::new();
        failed.insert("dead".to_owned());
        let servers = vec![
            (
                "cur".into(),
                "sub1".into(),
                "Россия · Без рекламы #1".into(),
                Some(30),
            ),
            (
                "dead".into(),
                "sub1".into(),
                "Россия · Без рекламы #2".into(),
                Some(10),
            ),
            (
                "other-sub".into(),
                "sub2".into(),
                "Россия · Без рекламы #3".into(),
                Some(5),
            ),
            (
                "ad-2".into(),
                "sub1".into(),
                "Россия · Без рекламы #4".into(),
                Some(80),
            ),
            ("de-fav".into(), "sub1".into(), "Германия".into(), Some(25)),
        ];
        let picked = pick_failover_candidate(
            "cur",
            "sub1",
            "Россия · Без рекламы #1",
            &servers,
            &favs,
            &failed,
        );
        assert_eq!(picked.as_deref(), Some("ad-2"));

        let mut failed2 = failed;
        failed2.insert("ad-2".into());
        let picked2 = pick_failover_candidate(
            "cur",
            "sub1",
            "Россия · Без рекламы #1",
            &servers,
            &favs,
            &failed2,
        );
        assert_eq!(picked2.as_deref(), Some("de-fav"));
    }
}
