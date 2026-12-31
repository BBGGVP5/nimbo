//! Display models and the unidirectional action list shared by the shell,
//! screens and snapshot tests. Nothing here touches the core or the network.

use std::time::Instant;

use nimbo_desktop_core::news::{NewsItem, NewsOrigin};
use nimbo_desktop_core::state::{AppPreferences, ConnectionMode, Language, ThemeMode};
use nimbo_desktop_core::updater::{DownloadStage, UpdateInfo};

use crate::i18n::Lang;
use crate::theme::Theme;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Screen {
    Home,
    Widgets,
    Profiles,
    Servers,
    Statistics,
    Gaming,
    Zapret,
    Routing,
    Modules,
    Applications,
    Notifications,
    Sync,
    Settings,
    About,
    Mihomo,
}

impl Screen {
    /// The destinations of the sidebar and router.
    #[cfg(test)]
    pub const ALL: [Screen; 15] = [
        Screen::Home,
        Screen::Widgets,
        Screen::Profiles,
        Screen::Servers,
        Screen::Statistics,
        Screen::Gaming,
        Screen::Zapret,
        Screen::Routing,
        Screen::Modules,
        Screen::Applications,
        Screen::Notifications,
        Screen::Sync,
        Screen::Settings,
        Screen::About,
        Screen::Mihomo,
    ];

    pub const NAV: [Screen; 11] = [
        Screen::Home,
        Screen::Profiles,
        Screen::Statistics,
        Screen::Gaming,
        Screen::Zapret,
        Screen::Routing,
        Screen::Modules,
        Screen::Applications,
        Screen::Notifications,
        Screen::Sync,
        Screen::Settings,
    ];

    pub fn label(self, lang: Lang) -> &'static str {
        match self {
            Screen::Home => lang.tr("Главная", "Home"),
            Screen::Widgets => lang.tr("Виджеты", "Widgets"),
            Screen::Profiles => lang.tr("Серверы", "Servers"),
            Screen::Servers => lang.tr("Серверы", "Servers"),
            Screen::Gaming => "Gaming",
            Screen::Zapret => {
                if cfg!(windows) {
                    "Zapret"
                } else {
                    lang.tr("Обход", "Bypass")
                }
            }
            Screen::Statistics => lang.tr("Активность", "Activity"),
            Screen::Routing => lang.tr("Маршрутизация", "Routing"),
            Screen::Modules => lang.tr("Модули", "Modules"),
            Screen::Applications => lang.tr("По приложениям", "Per app"),
            Screen::Notifications => lang.tr("Уведомления", "Notifications"),
            Screen::Sync => lang.tr("Синхронизация", "Sync"),
            Screen::Settings => lang.tr("Настройки", "Settings"),
            Screen::About => lang.tr("О программе", "About"),
            Screen::Mihomo => lang.tr("Профили Mihomo", "Mihomo profiles"),
        }
    }

    /// Sidebar entry that stays selected while this screen is open.
    pub fn nav_parent(self) -> Screen {
        match self {
            Screen::Servers => Screen::Profiles,
            Screen::Mihomo => Screen::Profiles,
            Screen::About | Screen::Widgets => Screen::Settings,
            other => other,
        }
    }

    pub fn is_utility(self) -> bool {
        matches!(
            self,
            Screen::Modules | Screen::Applications | Screen::Notifications
        )
    }

    pub fn sidebar_group(self, lang: Lang) -> Option<&'static str> {
        match self {
            Screen::Home => Some(lang.tr("ОСНОВНОЕ", "GENERAL")),
            Screen::Zapret => Some(lang.tr("СЕТЬ", "NETWORK")),
            Screen::Notifications => Some(lang.tr("ПРИЛОЖЕНИЕ", "APPLICATION")),
            _ => None,
        }
    }

    pub fn route(self) -> &'static str {
        match self {
            Screen::Home => "home",
            Screen::Widgets => "widgets",
            Screen::Profiles => "profiles",
            Screen::Servers => "servers",
            Screen::Statistics => "statistics",
            Screen::Gaming => "gaming",
            Screen::Zapret => "zapret",
            Screen::Routing => "routing",
            Screen::Modules => "modules",
            Screen::Applications => "applications",
            Screen::Notifications => "notifications",
            Screen::Sync => "sync",
            Screen::Settings => "settings",
            Screen::About => "about",
            Screen::Mihomo => "mihomo",
        }
    }

    pub fn from_route(route: &str) -> Option<Self> {
        match route {
            "home" => Some(Screen::Home),
            "widgets" => Some(Screen::Widgets),
            "profiles" | "subscriptions" => Some(Screen::Profiles),
            "servers" => Some(Screen::Servers),
            "statistics" => Some(Screen::Statistics),
            "gaming" => Some(Screen::Gaming),
            "zapret" => Some(Screen::Zapret),
            "routing" => Some(Screen::Routing),
            "modules" => Some(Screen::Modules),
            "applications" | "apps" => Some(Screen::Applications),
            "notifications" => Some(Screen::Notifications),
            "sync" => Some(Screen::Sync),
            "settings" => Some(Screen::Settings),
            "about" => Some(Screen::About),
            "mihomo" => Some(Screen::Mihomo),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConnState {
    Disconnected,
    Connecting,
    Connected,
    Error,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StatusView {
    pub state: ConnState,
    pub server_id: Option<String>,
    pub server_name: Option<String>,
    pub protocol: Option<String>,
    pub subscription_name: Option<String>,
    pub ping_ms: Option<u64>,
    pub uptime_secs: Option<u64>,
    pub error: Option<String>,
    pub mode: ConnectionMode,
    pub socks_port: u16,
}

impl StatusView {}

impl StatusView {
    pub fn empty(mode: ConnectionMode) -> Self {
        Self {
            state: ConnState::Disconnected,
            server_id: None,
            server_name: None,
            protocol: None,
            subscription_name: None,
            ping_ms: None,
            uptime_secs: None,
            error: None,
            mode,
            socks_port: 0,
        }
    }

    pub fn state_label(&self, lang: Lang) -> &'static str {
        match self.state {
            ConnState::Disconnected => lang.tr("Отключено", "Disconnected"),
            ConnState::Connecting => lang.tr("Подключение…", "Connecting…"),
            ConnState::Connected => lang.tr("Подключено", "Connected"),
            ConnState::Error => lang.tr("Ошибка", "Error"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServerRow {
    pub id: String,
    pub name: String,
    pub protocol: String,
    pub subscription: String,
    pub subscription_url: String,
    pub ping_ms: Option<u64>,
    pub active: bool,
}

pub fn is_adblock_server(name: &str) -> bool {
    let lower = name.to_lowercase();
    [
        "adblock",
        "ad-block",
        "ad_block",
        "ad block",
        "адблок",
        "без рекламы",
        "без-рекламы",
        "no ads",
        "noads",
    ]
    .iter()
    .any(|kw| lower.contains(kw))
}

pub fn is_bypass_server(name: &str) -> bool {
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
    .any(|kw| lower.contains(kw))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ServerQuickFilter {
    #[default]
    All,
    Favorites,
    AdBlock,
    Bypass,
}

impl ServerQuickFilter {
    pub const ALL: [ServerQuickFilter; 4] = [
        ServerQuickFilter::All,
        ServerQuickFilter::Favorites,
        ServerQuickFilter::AdBlock,
        ServerQuickFilter::Bypass,
    ];

    pub fn label(self, lang: Lang) -> &'static str {
        match self {
            ServerQuickFilter::All => lang.tr("Все", "All"),
            ServerQuickFilter::Favorites => lang.tr("Избранные", "Favorites"),
            ServerQuickFilter::AdBlock => lang.tr("Без рекламы", "AdBlock"),
            ServerQuickFilter::Bypass => lang.tr("Обход", "Bypass"),
        }
    }

    pub fn matches(
        self,
        server: &ServerRow,
        favorites: &std::collections::HashSet<String>,
    ) -> bool {
        match self {
            ServerQuickFilter::All => true,
            ServerQuickFilter::Favorites => favorites.contains(&server.id),
            ServerQuickFilter::AdBlock => is_adblock_server(&server.name),
            ServerQuickFilter::Bypass => is_bypass_server(&server.name),
        }
    }
}

impl ServerRow {
    #[allow(dead_code)] // search moved to the React-style name+protocol filter
    pub fn matches(&self, query: &str) -> bool {
        let query = query.trim().to_lowercase();
        query.is_empty()
            || self.name.to_lowercase().contains(&query)
            || self.protocol.to_lowercase().contains(&query)
            || self.subscription.to_lowercase().contains(&query)
    }

    pub fn matches_search(&self, query: &str) -> bool {
        let q = query.trim().to_lowercase();
        if q.is_empty() {
            return true;
        }
        let name_lower = self.name.to_lowercase();
        let proto_lower = self.protocol.to_lowercase();
        if name_lower.contains(&q) || proto_lower.contains(&q) {
            return true;
        }
        if matches!(
            q.as_str(),
            "adblock"
                | "ad block"
                | "ad-block"
                | "адблок"
                | "без рекламы"
                | "реклам"
                | "реклама"
                | "no ads"
        ) || (q.contains("adblock") || q.contains("адблок") || q.contains("без рекламы"))
        {
            return is_adblock_server(&self.name);
        }
        if q.contains("обход")
            || q.contains("bypass")
            || q.contains("whitelist")
            || q.contains("белый")
        {
            return is_bypass_server(&self.name);
        }
        false
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SubscriptionRow {
    pub url: String,
    pub name: String,
    pub servers: usize,
    pub fetched_at_ms: i64,
    pub interval_minutes: Option<u32>,
    pub show_on_home: bool,
    pub used_bytes: Option<u64>,
    pub total_bytes: Option<u64>,
    pub expire: Option<i64>,
    pub mihomo_profile_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RoutingRow {
    pub id: String,
    pub name: String,
    pub description: String,
    pub builtin: bool,
    pub rules: u32,
    pub action: String,
    pub strategy: String,
    pub active: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModuleRow {
    pub id: String,
    pub name: String,
    pub enabled: bool,
    pub rules: usize,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppRuleRow {
    pub id: String,
    pub name: String,
    pub path: String,
    pub proxy: bool,
    pub enabled: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstalledAppRow {
    pub name: String,
    pub path: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppsFilter {
    All,
    Enabled,
    Disabled,
    FromSubscription,
}

impl AppsFilter {
    pub fn label(self, lang: Lang) -> &'static str {
        match self {
            AppsFilter::All => lang.tr("Все", "All"),
            AppsFilter::Enabled => lang.tr("Включённые", "Enabled"),
            AppsFilter::Disabled => lang.tr("Выключенные", "Disabled"),
            AppsFilter::FromSubscription => lang.tr("Из подписки", "From subscription"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppsSort {
    Default,
    Name,
}

impl AppsSort {
    pub fn label(self, lang: Lang) -> &'static str {
        match self {
            AppsSort::Default => lang.tr("По умолчанию", "Default"),
            AppsSort::Name => lang.tr("По имени", "By name"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StatsTab {
    Traffic,
    Connections,
    Logs,
}

impl StatsTab {
    pub fn label(self, lang: Lang) -> &'static str {
        match self {
            StatsTab::Traffic => lang.tr("Статистика", "Statistics"),
            StatsTab::Connections => lang.tr("Запросы", "Requests"),
            StatsTab::Logs => lang.tr("Логи", "Logs"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StatsRange {
    Session,
    Month,
    AllTime,
}

impl StatsRange {}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ConnectionRow {
    pub id: String,
    pub protocol: String,
    /// Core connection state (`ESTABLISHED`, …), React's `.connections-kind`.
    pub state: String,
    pub source: String,
    pub destination: String,
    pub remote_address: String,
    pub remote_port: u16,
    pub route: String,
    /// Routing rule that matched (fallback detail when there is no path/server).
    pub rule: String,
    pub process: String,
    pub process_path: Option<String>,
    pub server_name: Option<String>,
    pub server_protocol: Option<String>,
    pub first_seen_ms: u64,
    pub last_seen_ms: u64,
    pub disappeared_ms: Option<u64>,
}

impl ConnectionRow {
    /// `displayProcessName` of `Connections.tsx`.
    pub fn display_process(&self) -> String {
        let process = self.process.trim();
        if !process.is_empty() && process != "Unknown process" {
            return process.to_owned();
        }
        self.process_path
            .as_deref()
            .and_then(|path| path.split(['\\', '/']).rfind(|part| !part.is_empty()))
            .map(str::to_owned)
            .unwrap_or_else(|| {
                if process.is_empty() {
                    "Unknown process".to_owned()
                } else {
                    process.to_owned()
                }
            })
    }

    pub fn is_dns_connection(&self) -> bool {
        matches!(self.remote_port, 53 | 853)
    }
}

/// Action of a routing-profile rule (`FirewallAction` in `Connections.tsx`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RuleAction {
    Block,
    Direct,
    Proxy,
}

/// One rule of the active routing profile, as React's Connections "Rules" tab lists it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuleRow {
    pub target: String,
    pub action: RuleAction,
    /// IP matcher (`*_ips` list) rather than a domain matcher.
    pub ip: bool,
}

/// `normalizeTarget` of `Connections.tsx`: IP/geoip and prefixed domain matchers
/// pass through, anything URL-like becomes `domain:<host>`. Returns (target, is_ip).
pub fn normalize_rule_target(raw: &str) -> Option<(String, bool)> {
    let value = raw.trim();
    if value.is_empty() {
        return None;
    }
    let lower = value.to_ascii_lowercase();
    let is_ipv4 = {
        let parts: Vec<&str> = value.split('.').collect();
        parts.len() == 4
            && parts
                .iter()
                .all(|p| (1..=3).contains(&p.len()) && p.chars().all(|c| c.is_ascii_digit()))
    };
    let is_ipv6ish = value.chars().all(|c| c.is_ascii_hexdigit() || c == ':');
    if lower.starts_with("geoip:")
        || value.contains('/') && !value.contains("://")
        || is_ipv4
        || is_ipv6ish
    {
        return Some((value.to_owned(), true));
    }
    if ["domain:", "geosite:", "regexp:", "keyword:", "full:"]
        .iter()
        .any(|prefix| lower.starts_with(prefix))
    {
        return Some((value.to_owned(), false));
    }
    let rest = match lower.split_once("://") {
        Some((scheme, rest))
            if !scheme.is_empty()
                && scheme.starts_with(|c: char| c.is_ascii_alphabetic())
                && scheme
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || "+.-".contains(c)) =>
        {
            rest
        }
        Some(_) => return None,
        None => lower.as_str(),
    };
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    let host_port = authority.rsplit('@').next().unwrap_or("");
    let host = host_port
        .split(':')
        .next()
        .unwrap_or("")
        .trim_end_matches('.');
    let valid = !host.is_empty()
        && host.contains('.')
        && host
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '.' || !c.is_ascii());
    valid.then(|| (format!("domain:{host}"), false))
}

/// One speed sample (`TrafficSample` of the React store), at most 60 kept.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpeedSample {
    pub at_ms: u64,
    pub download: f64,
    pub upload: f64,
}

/// Per-app byte estimate kept with a finished session.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct SessionApp {
    pub name: String,
    pub bytes: u64,
}

/// A finished VPN session (`SessionRecord` of the React store, persisted like
/// React's `nimbo.sessionHistory.v1`, newest first, at most 60).
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct SessionRecord {
    pub id: String,
    pub started_at_ms: u64,
    pub ended_at_ms: u64,
    #[serde(default)]
    pub server_id: Option<String>,
    #[serde(default)]
    pub server_name: String,
    pub download: u64,
    pub upload: u64,
    #[serde(default)]
    pub ping: Option<u64>,
    #[serde(default)]
    pub apps: Vec<SessionApp>,
}

pub const SESSION_HISTORY_LIMIT: usize = 60;
pub const SPEED_HISTORY_LIMIT: usize = 60;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LogRow {
    pub source: String,
    pub level: String,
    pub time: String,
    pub message: String,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct StatsView {
    pub connected: bool,
    pub session_up: u64,
    pub session_down: u64,
    pub month_up: u64,
    pub month_down: u64,
    pub all_up: u64,
    pub all_down: u64,
    pub proxy_up: u64,
    pub proxy_down: u64,
    pub direct_up: u64,
    pub direct_down: u64,
    pub tcp: u64,
    pub udp: u64,
    pub up_bps: f64,
    pub down_bps: f64,
    pub month_period: String,
    pub connections: Vec<ConnectionRow>,
    pub recent_connections: Vec<ConnectionRow>,
    pub connections_updated_ms: Option<u64>,
    pub connections_failed: bool,
    pub logs: Vec<LogRow>,
    /// Download/upload speed samples of the running session (oldest first).
    pub speed_history: Vec<SpeedSample>,
    /// Start (epoch ms) of the running session, `None` while disconnected.
    pub session_started_ms: Option<u64>,
    /// Last measured (download, upload) of the running session; survives the
    /// zeroed poll that follows a disconnect so the history row keeps its bytes.
    pub session_last: Option<(u64, u64)>,
    /// Server (id, name, ping) the running session was on, captured while connected.
    pub session_server: Option<(Option<String>, String, Option<u64>)>,
    /// Finished sessions, newest first.
    pub sessions: Vec<SessionRecord>,
    /// Estimated per-app tunnel bytes of the running session: name -> (down, up).
    pub app_traffic: std::collections::BTreeMap<String, (f64, f64)>,
    /// Session counters at the last per-app sample (down, up).
    pub app_traffic_mark: (u64, u64),
    /// Rules of the active routing profile (Connections → Rules).
    pub rules: Vec<RuleRow>,
    pub rules_loaded: bool,
}

impl StatsView {
    pub fn observe_connections(&mut self, mut rows: Vec<ConnectionRow>, now_ms: u64) {
        let mut previous: std::collections::HashMap<_, _> = self
            .connections
            .drain(..)
            .map(|row| ((row.id.clone(), row.protocol.clone()), row))
            .collect();
        for row in &mut rows {
            let key = (row.id.clone(), row.protocol.clone());
            row.first_seen_ms = previous
                .remove(&key)
                .map_or(now_ms, |old| old.first_seen_ms);
            row.last_seen_ms = now_ms.max(row.first_seen_ms);
        }
        self.recent_connections
            .extend(previous.into_values().map(|mut row| {
                row.disappeared_ms = Some(now_ms.max(row.last_seen_ms));
                row
            }));
        self.recent_connections.sort_unstable_by(|a, b| {
            b.disappeared_ms
                .cmp(&a.disappeared_ms)
                .then_with(|| a.id.cmp(&b.id))
        });
        self.recent_connections.truncate(200);
        self.connections = rows;
        self.connections_updated_ms = Some(now_ms);
        self.connections_failed = false;
    }

    pub fn clear_connections(&mut self) {
        self.connections.clear();
        self.recent_connections.clear();
        self.connections_updated_ms = None;
        self.connections_failed = false;
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NotificationKind {
    Update,
    Ready,
    Error,
    Activity,
}

impl NotificationKind {
    pub fn label(self, lang: Lang) -> &'static str {
        match self {
            NotificationKind::Update => lang.tr("Обновление", "Update"),
            NotificationKind::Ready => lang.tr("Готово", "Completed"),
            NotificationKind::Error => lang.tr("Ошибка", "Error"),
            NotificationKind::Activity => lang.tr("Внимание", "Attention"),
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            NotificationKind::Update => "update",
            NotificationKind::Ready => "ready",
            NotificationKind::Error => "error",
            NotificationKind::Activity => "activity",
        }
    }

    pub fn from_key(key: &str) -> Self {
        match key {
            "update" => NotificationKind::Update,
            "ready" => NotificationKind::Ready,
            "error" => NotificationKind::Error,
            _ => NotificationKind::Activity,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct NotificationRow {
    #[serde(default)]
    pub seq: u64,
    #[serde(default)]
    pub kind: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub at_ms: u64,
}

impl NotificationRow {
    pub fn kind(&self) -> NotificationKind {
        NotificationKind::from_key(&self.kind)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NotifFilter {
    All,
    Errors,
    Updates,
    Ready,
    Activity,
}

impl NotifFilter {
    pub fn label(self, lang: Lang) -> &'static str {
        match self {
            NotifFilter::All => lang.tr("Все", "All"),
            NotifFilter::Errors => lang.tr("Ошибки", "Errors"),
            NotifFilter::Updates => lang.tr("Обновления", "Updates"),
            NotifFilter::Ready => lang.tr("Готово", "Completed"),
            NotifFilter::Activity => lang.tr("Активность", "Activity"),
        }
    }

    pub fn matches(self, kind: NotificationKind) -> bool {
        match self {
            NotifFilter::All => true,
            NotifFilter::Errors => kind == NotificationKind::Error,
            NotifFilter::Updates => kind == NotificationKind::Update,
            NotifFilter::Ready => kind == NotificationKind::Ready,
            NotifFilter::Activity => kind == NotificationKind::Activity,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SyncDeviceRow {
    pub id: String,
    pub name: String,
    pub platform: String,
    pub os_name: String,
    pub last_seen_ms: u64,
    pub auto_sync: bool,
    pub subscriptions: u32,
    pub subscription_names: Vec<String>,
    pub app_version: String,
    pub created_at_ms: u64,
    /// Per-device categories: subscriptions, appearance, connection, automation, routing.
    pub categories: [bool; 5],
}

/// Remote side of a pairing session (`remote_device_info` + inventory).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SyncRemoteView {
    pub name: String,
    pub platform: String,
    pub os: String,
    pub app_version: String,
    pub architecture: String,
    pub subscriptions: u32,
    pub subscription_names: Vec<String>,
}

/// Live pairing session of the sync page (React `CrossSyncSession`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SyncSessionView {
    pub qr_payload: Option<String>,
    pub expires_at_ms: Option<u64>,
    pub remote: Option<SyncRemoteView>,
    pub error: Option<String>,
    pub added_subscriptions: usize,
    /// Direction for the approval: `true` = phone → computer.
    pub phone_to_pc: bool,
    /// A start/approve/import call is in flight.
    pub busy: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModuleDraft {
    pub id: String,
    pub name: String,
    pub text: String,
}

/// Protocol filter of the former flat server list (React has none on `/subscriptions/:url`).
#[allow(dead_code)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProtoFilter {
    All,
    Vless,
    Vmess,
    Trojan,
    Shadowsocks,
    Hysteria2,
    Awg,
    Other,
}

#[allow(dead_code)]
impl ProtoFilter {
    pub const ALL: [ProtoFilter; 8] = [
        ProtoFilter::All,
        ProtoFilter::Vless,
        ProtoFilter::Vmess,
        ProtoFilter::Trojan,
        ProtoFilter::Shadowsocks,
        ProtoFilter::Hysteria2,
        ProtoFilter::Awg,
        ProtoFilter::Other,
    ];

    pub fn label(self) -> &'static str {
        match self {
            ProtoFilter::All => "Все",
            ProtoFilter::Vless => "VLESS",
            ProtoFilter::Vmess => "VMess",
            ProtoFilter::Trojan => "Trojan",
            ProtoFilter::Shadowsocks => "SS",
            ProtoFilter::Hysteria2 => "Hysteria2",
            ProtoFilter::Awg => "AWG",
            ProtoFilter::Other => "Другие",
        }
    }

    pub fn matches(self, protocol: &str) -> bool {
        match self {
            ProtoFilter::All => true,
            ProtoFilter::Vless => protocol.eq_ignore_ascii_case("vless"),
            ProtoFilter::Vmess => protocol.eq_ignore_ascii_case("vmess"),
            ProtoFilter::Trojan => protocol.eq_ignore_ascii_case("trojan"),
            ProtoFilter::Shadowsocks => protocol.to_lowercase().contains("shadow"),
            ProtoFilter::Hysteria2 => protocol.to_lowercase().contains("hysteria"),
            ProtoFilter::Awg => protocol.to_lowercase().contains("awg"),
            ProtoFilter::Other => {
                !matches!(
                    protocol.to_lowercase().as_str(),
                    "vless" | "vmess" | "trojan"
                ) && !protocol.to_lowercase().contains("shadow")
                    && !protocol.to_lowercase().contains("hysteria")
                    && !protocol.to_lowercase().contains("awg")
            }
        }
    }
}

#[allow(dead_code)]
impl ProtoFilter {
    pub fn localized_label(self, lang: Lang) -> &'static str {
        match self {
            ProtoFilter::All => lang.tr("Все", "All"),
            ProtoFilter::Other => lang.tr("Другие", "Other"),
            other => other.label(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CorePref {
    Auto,
    Xray,
    Awg,
    Mihomo,
}

impl CorePref {
    pub const ALL: [CorePref; 4] = [
        CorePref::Auto,
        CorePref::Xray,
        CorePref::Awg,
        CorePref::Mihomo,
    ];

    pub fn label(self) -> &'static str {
        match self {
            CorePref::Auto => "Auto",
            CorePref::Xray => "Xray",
            CorePref::Awg => "AWG",
            CorePref::Mihomo => "Mihomo",
        }
    }

    pub fn description(self, lang: Lang) -> &'static str {
        match self {
            CorePref::Auto => lang.tr("По формату подписки", "Follow the subscription format"),
            CorePref::Xray => lang.tr("Xray для ссылок", "Xray for links"),
            CorePref::Awg => lang.tr("AmneziaWG для .conf", "AmneziaWG for .conf"),
            CorePref::Mihomo => lang.tr("Mihomo для YAML", "Mihomo for YAML"),
        }
    }
}

#[derive(Debug, Clone)]
pub struct SettingsView {
    pub theme_mode: ThemeMode,
    pub seasonal: bool,
    pub accent_color: String,
    pub language: Language,
    pub core: CorePref,
    pub connection_mode: ConnectionMode,
    pub kill_switch: bool,
    pub auto_failover: bool,
    pub ad_blocking: bool,
    pub auto_update: bool,
    pub update_interval_hours: u32,
    pub channel: nimbo_desktop_core::state::UpdateChannel,
    pub launch_at_login: bool,
    pub auto_connect: bool,
    pub start_minimized: bool,
    pub minimize_to_tray: bool,
    pub check_updates: bool,
    pub ping_on_launch: bool,
    pub helper_installed: bool,
    pub helper_running: bool,
    pub tun_ready: bool,
    pub tun_message: String,
    pub run_through_menu: bool,
    /// Flat server map instead of the large dashboard globe.
    pub home_view_map: bool,
    /// `latency_protocol` preference ("nimbo" = Nimbo Ping), shown on the settings hub.
    pub latency_protocol: String,
    /// Full preferences for the settings rows that have no dedicated field.
    pub prefs: AppPreferences,
}

#[derive(Debug, Clone)]
pub struct NewsRow {
    pub id: i64,
    pub tag: String,
    pub title: String,
    pub summary: String,
    pub date: String,
    pub url: String,
    pub prerelease: bool,
}

impl From<&NewsItem> for NewsRow {
    fn from(item: &NewsItem) -> Self {
        Self {
            id: item.id,
            tag: item.tag.clone(),
            title: item.title.clone(),
            summary: item.summary.clone(),
            date: crate::format::iso_date(&item.published_at),
            url: item.url.clone(),
            prerelease: item.prerelease,
        }
    }
}

#[derive(Debug, Clone)]
pub struct AboutView {
    pub version: String,
    pub build: String,
    pub device_id: String,
    pub hostname: String,
    pub os: String,
    pub user_agent: String,
    pub news: Vec<NewsRow>,
    pub origin: NewsOrigin,
    pub fetched_at_ms: u64,
    pub loading: bool,
    pub error: Option<String>,
}

impl Default for AboutView {
    fn default() -> Self {
        Self {
            version: env!("CARGO_PKG_VERSION").to_owned(),
            build: option_env!("NIMBO_GIT_SHA").unwrap_or("dev").to_owned(),
            device_id: String::new(),
            hostname: String::new(),
            os: String::new(),
            user_agent: String::new(),
            news: Vec::new(),
            origin: NewsOrigin::None,
            fetched_at_ms: 0,
            loading: false,
            error: None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToastKind {
    Info,
    Success,
    Error,
}

#[derive(Debug, Clone)]
pub struct Toast {
    pub id: u64,
    pub text: String,
    pub kind: ToastKind,
    pub created: Instant,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Busy {
    Connect,
    Ping,
    News,
    Preferences,
    Subscription,
}

/// Sub-pages reachable from the Settings hub. `None` means the hub itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingsPage {
    Connection,
    Tunnel,
    Lan,
    Subscriptions,
    Servers,
    Latency,
    Backup,
    NetworkCheck,
    Appearance,
    General,
    Updates,
}

#[derive(Debug, Clone, Default)]
pub struct NetworkCheckView {
    pub running: bool,
    pub ran: bool,
    pub via_proxy: bool,
    pub items: Vec<NetworkCheckItemRow>,
    pub error: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NetworkCheckItemRow {
    pub id: String,
    pub group: String,
    pub available: bool,
    pub elapsed_ms: Option<u64>,
    pub detail: String,
}

#[derive(Debug, Clone, Default)]
pub struct MihomoView {
    pub loaded: bool,
    pub profiles: Vec<MihomoProfileRow>,
    pub groups: Vec<MihomoGroupRow>,
    pub active_group_index: usize,
    pub preferred_core: String,
    pub url: String,
    pub error: Option<String>,
    pub busy: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MihomoGroupRow {
    pub profile_id: String,
    pub group: String,
    pub kind: String,
    pub current: Option<String>,
    pub choices: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BypassView {
    pub active: bool,
    pub running_standalone: bool,
    pub zapret_installed: bool,
    pub zapret2_installed: bool,
    pub zapret2_strategy: Option<&'static str>,
    pub telegram_running: bool,
    pub strategy_id: String,
    pub busy: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MihomoProfileRow {
    pub id: String,
    pub name: String,
    pub kind: String,
    pub revision: u64,
    pub issues: usize,
    pub validated: bool,
    pub active: bool,
}

#[derive(Debug, Clone, Default)]
pub struct UpdateView {
    pub checking: bool,
    pub info: Option<UpdateInfo>,
    pub error: Option<String>,
    pub downloading: bool,
    pub download_stage: Option<DownloadStage>,
    pub download_bytes: u64,
    pub download_total: u64,
    pub download_speed_bps: u64,
    pub downloaded_path: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub struct GamingView {
    pub session_active: bool,
    pub selected: Option<String>,
    pub query: String,
    pub samples: std::collections::HashMap<String, Option<nimbo_desktop_core::gaming::Sample>>,
    pub baseline: Option<nimbo_desktop_core::gaming::Sample>,
    pub live: Vec<(Instant, Option<u32>)>,
    pub route: Option<String>,
    pub next_probe: Option<Instant>,
    pub live_generation: u64,
    #[cfg(windows)]
    pub watching: [Option<bool>; 3],
    #[cfg(windows)]
    pub next_game_check: Option<Instant>,
    pub monitor: bool,
    pub region: Option<String>,
    pub preset: usize,
    pub live_error: bool,
    pub run: u64,
    pub pending: usize,
    pub cancel: Option<std::sync::Arc<std::sync::atomic::AtomicBool>>,
    pub error: Option<String>,
    pub auto: bool,
    pub checked_at: Option<Instant>,
}

#[derive(Debug, Clone, Default)]
pub struct ServerLibrary {
    pub region: Option<String>,
    pub recent: bool,
    pub comparing: bool,
    pub compared: Vec<String>,
    pub speed_all: bool,
    pub speed_by_delay: bool,
    pub speed_total: usize,
    pub speed_run: u64,
    pub speed_pending: Vec<String>,
    pub measurements:
        std::collections::HashMap<String, nimbo_desktop_core::network_check::ServerInspectReport>,
    pub warp_dialog: bool,
    pub warp_consent: bool,
    pub warp_masque: bool,
    pub warp_busy: bool,
    pub history: std::collections::HashMap<String, Vec<Option<u64>>>,
}

impl ServerLibrary {
    pub fn record(&mut self, id: &str, ms: Option<u64>) {
        let series = self.history.entry(id.to_owned()).or_default();
        if series.len() >= 12 {
            series.remove(0);
        }
        series.push(ms);
    }

    pub fn toggle(&mut self, id: &str) {
        if !self.speed_pending.is_empty() {
            return;
        }
        self.speed_all = false;
        self.measurements.remove(id);
        if self.compared.iter().any(|key| key == id) {
            self.compared.retain(|key| key != id);
        } else if self.compared.len() < 3 {
            self.compared.push(id.to_owned());
            self.comparing = true;
        }
    }
}

#[derive(Debug, Clone)]
pub struct AppView {
    pub library: ServerLibrary,
    pub gaming: GamingView,
    pub screen: Screen,
    pub lang: Lang,
    pub theme: Theme,
    pub status: StatusView,
    pub servers: Vec<ServerRow>,
    pub subscriptions: Vec<SubscriptionRow>,
    pub routing: Vec<RoutingRow>,
    pub routing_active: String,
    pub modules: Vec<ModuleRow>,
    pub app_rules: Vec<AppRuleRow>,
    pub installed_apps: Vec<InstalledAppRow>,
    pub apps_query: String,
    pub apps_filter: AppsFilter,
    pub apps_sort: AppsSort,
    pub apps_bypass: bool,
    pub stats: StatsView,
    pub stats_tab: StatsTab,
    pub stats_range: StatsRange,
    pub network_check: NetworkCheckView,
    pub updates: UpdateView,
    pub mihomo: MihomoView,
    pub notifications: Vec<NotificationRow>,
    pub notif_filter: NotifFilter,
    pub remote: Option<(String, u64)>,
    pub sync_devices: Vec<SyncDeviceRow>,
    pub sync_expanded: Option<String>,
    pub sync_pair_code: Option<String>,
    pub sync_pair_state: Option<String>,
    /// Pairing panel of the sync page: `None` = auto (open while no device is paired).
    pub sync_pairing: Option<bool>,
    /// "What to sync" choice: subscriptions, appearance, connection, automation, routing.
    pub sync_categories: [bool; 5],
    pub sync_session: SyncSessionView,
    pub module_draft: Option<ModuleDraft>,
    pub settings: SettingsView,
    pub settings_page: Option<SettingsPage>,
    pub settings_query: String,
    pub about: AboutView,
    pub search: String,
    #[allow(dead_code)]
    pub filter: ProtoFilter,
    pub sub_url: String,
    pub sub_error: Option<String>,
    pub show_add_sub: bool,
    pub busy: Option<Busy>,
    pub toasts: Vec<Toast>,
    pub confirm_remove: Option<String>,
    pub new_year_hint: bool,
    pub toast_seq: u64,
    /// Server id -> transport label ("TCP · REALITY"), see [`transport_label`].
    pub server_transports: std::collections::HashMap<String, String>,
    /// Profile name typed on the Mihomo page (React `.mihomo-import__name`).
    pub mihomo_name: String,
    /// State of the settings / profiles / mihomo / routing parity tools.
    pub extras: ExtrasView,
    pub bypass: BypassView,
    pub checks: Option<nimbo_desktop_core::service_checks::Report>,
    pub checking_services: bool,
    pub ping_progress: Option<(usize, usize)>,
    pub sidebar_collapsed: Option<bool>,
    pub workspace_expanded: bool,
    pub notifications_seen_seq: u64,
    pub server_quick_filter: ServerQuickFilter,
    pub focus_search: bool,
}

impl AppView {
    pub fn new(lang: Lang, theme: Theme, settings: SettingsView) -> Self {
        let mode = settings.connection_mode;
        Self {
            gaming: GamingView::default(),
            screen: Screen::Home,
            lang,
            theme,
            status: StatusView::empty(mode),
            library: ServerLibrary::default(),
            servers: Vec::new(),
            subscriptions: Vec::new(),
            routing: Vec::new(),
            routing_active: String::new(),
            modules: Vec::new(),
            app_rules: Vec::new(),
            installed_apps: Vec::new(),
            apps_query: String::new(),
            apps_filter: AppsFilter::All,
            apps_sort: AppsSort::Default,
            apps_bypass: true,
            stats: StatsView::default(),
            stats_tab: StatsTab::Traffic,
            stats_range: StatsRange::Session,
            network_check: NetworkCheckView::default(),
            updates: UpdateView::default(),
            mihomo: MihomoView::default(),
            notifications: Vec::new(),
            notif_filter: NotifFilter::All,
            remote: None,
            sync_devices: Vec::new(),
            sync_expanded: None,
            sync_pair_code: None,
            sync_pair_state: None,
            sync_pairing: None,
            sync_categories: [true; 5],
            sync_session: SyncSessionView::default(),
            module_draft: None,
            settings,
            settings_page: None,
            settings_query: String::new(),
            about: AboutView::default(),
            search: String::new(),
            filter: ProtoFilter::All,
            sub_url: String::new(),
            sub_error: None,
            show_add_sub: false,
            busy: None,
            toasts: Vec::new(),
            confirm_remove: None,
            new_year_hint: false,
            toast_seq: 0,
            server_transports: std::collections::HashMap::new(),
            mihomo_name: String::new(),
            extras: ExtrasView::default(),
            bypass: BypassView::default(),
            checks: None,
            checking_services: false,
            ping_progress: None,
            sidebar_collapsed: None,
            workspace_expanded: false,
            notifications_seen_seq: 0,
            server_quick_filter: ServerQuickFilter::All,
            focus_search: false,
        }
    }

    pub fn active_server(&self) -> Option<&ServerRow> {
        let active_id = self.status.server_name.as_ref()?;
        self.servers.iter().find(|row| &row.name == active_id)
    }

    /// Subscription whose servers are currently shown on the Profiles detail.
    pub fn active_subscription(&self) -> Option<&SubscriptionRow> {
        let name = self.status.subscription_name.as_ref()?;
        self.subscriptions.iter().find(|row| &row.name == name)
    }

    pub fn notification_count(&self, kind: NotificationKind) -> usize {
        self.notifications
            .iter()
            .filter(|row| row.kind() == kind)
            .count()
    }

    /// Push a notification row, newest first, capped at 60 entries.
    pub fn notify(&mut self, kind: NotificationKind, title: impl Into<String>, at_ms: u64) {
        self.toast_seq += 1;
        let seq = self.toast_seq;
        self.notifications.insert(
            0,
            NotificationRow {
                seq,
                kind: kind.key().to_owned(),
                title: title.into(),
                at_ms,
            },
        );
        self.notifications.truncate(60);
    }

    pub fn push_toast(&mut self, text: impl Into<String>, kind: ToastKind) {
        self.toast_seq += 1;
        let id = self.toast_seq;
        self.toasts.push(Toast {
            id,
            text: text.into(),
            kind,
            created: Instant::now(),
        });
        if self.toasts.len() > 4 {
            self.toasts.remove(0);
        }
    }

    pub fn dismiss_toast(&mut self, id: u64) {
        self.toasts.retain(|toast| toast.id != id);
    }

    pub fn prune_toasts(&mut self, max_age: std::time::Duration) {
        self.toasts
            .retain(|toast| toast.created.elapsed() < max_age);
    }
}

/// Fill [`AppView::server_transports`] with it when building server rows.
/// React `transportLabel`: "TCP · REALITY", "QUIC", "aes-256-gcm" (empty when unknown).
#[allow(dead_code)]
pub fn transport_label(protocol: &nimbo_subscription::model::Protocol) -> String {
    use nimbo_subscription::model::{
        NaiveTransport, Network, Protocol, Security, TrustTunnelUpstream,
    };
    let stream = match protocol {
        Protocol::Shadowsocks(config) => return config.method.clone(),
        Protocol::Hysteria2(config) => {
            let mut parts = vec![if config.sni.is_some() {
                "TLS".to_owned()
            } else {
                "QUIC".to_owned()
            }];
            if let Some(alpn) = config.alpn.as_ref().filter(|alpn| !alpn.is_empty()) {
                parts.push(alpn.join(", "));
            }
            return parts.join(" · ");
        }
        Protocol::Naive(config) => {
            return if config.transport == NaiveTransport::Quic {
                "QUIC"
            } else {
                "HTTPS"
            }
            .into()
        }
        Protocol::Awg(_) => return "UDP".into(),
        Protocol::TrustTunnel(config) => {
            return if config.upstream == TrustTunnelUpstream::Http3 {
                "HTTP/3 · QUIC"
            } else {
                "HTTP/2 · TLS"
            }
            .into()
        }
        Protocol::Vless(config) => &config.stream,
        Protocol::Vmess(config) => &config.stream,
        Protocol::Trojan(config) => &config.stream,
    };
    let network = match stream.network {
        Network::Tcp => "TCP",
        Network::Ws => "WS",
        Network::Grpc => "GRPC",
        Network::H2 => "H2",
        Network::Xhttp => "XHTTP",
        Network::HttpUpgrade => "HTTP-UPGRADE",
        Network::Quic => "QUIC",
        Network::Kcp => "KCP",
    };
    match stream.security {
        Security::None => network.to_owned(),
        Security::Tls => format!("{network} · TLS"),
        Security::Reality => format!("{network} · REALITY"),
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Action {
    Navigate(Screen),
    ToggleConnection,
    GamingTest(Vec<String>),
    GamingCancel,
    PingAll,
    PingSubscription(String),
    PingServer(String),
    CancelPing,
    RefreshSub(String),
    AskRemoveSub(String),
    RemoveSub(String),
    CancelRemove,
    AddSub(String),
    SetSubHome(String, bool),
    PatchPreferences(PrefsPatch),
    SetCore(CorePref),
    CheckUpdates,
    DownloadUpdate,
    CancelUpdateDownload,
    OpenDownloadedUpdate,
    RunNetworkCheck,
    ExportBackup,
    RefreshNews,
    OpenUrl(String),
    Copy(String),
    DismissHint,
    ConnectServer(String),
    ConnectGaming(String),
    ToggleTheme,
    InstallTun,
    ActivateRouting(String),
    DeleteRouting(String),
    RefreshRouting,
    RefreshMihomo,
    ImportMihomoFile,
    ImportMihomoUrl(String),
    ConnectMihomo(String),
    RemoveMihomo(String),
    PrepareMihomoTun,
    ToggleAdBlocking(bool),
    ToggleModule(String),
    SaveModule(ModuleDraft),
    DeleteModule(String),
    ToggleAppRule(String),
    RemoveAppRule(String),
    SetAppsMode(bool),
    PickApp,
    AddAppFromList(String),
    ExportAppRules,
    ImportAppRules,
    SetRunThroughMenu(bool),
    NewModule,
    EditModule(String),
    CloseModuleEditor,
    ClearNotifications,
    DismissNotification(u64),
    RefreshStats,
    RefreshLogs,
    ResetTraffic,
    OpenLogsFolder,
    ClearLogs,
    /// Put a domain/IP target into the active routing profile (`None` removes it).
    RouteTarget(String, Option<RuleAction>),
    /// Per-app rule from a live connection: (executable path, display name, proxy?).
    RouteProcess(String, String, bool),
    SyncStart,
    RemoteAccess(Option<String>),
    SyncRemoveDevice(String),
    SetSyncAuto(String, bool),
    SetSyncDeviceCategories(String, [bool; 5]),
    SyncCancel,
    SyncApprove,
    SyncReject,
    SyncAcceptImport,
    /// Settings / network check / profiles / mihomo / routing parity actions.
    SetProxySettings(ProxyPatch),
    ResetKillSwitch,
    SaveOnDemand(nimbo_desktop_core::on_demand::Settings),
    ImportBackup(String),
    NetworkPing(String),
    NetworkSpeed,
    NetworkSpeedStop,
    SetUserAgent(Option<String>),
    RefreshAllSubs,
    PasteSubscription,
    ConnectAuto(String),
    MoveSub(String, i32),
    ReorderSubs(Vec<String>),
    SaveSubSettings(SubSettingsDraft),
    ImportMihomoText(String),
    InspectMihomo(String),
    CopyMihomoYaml(String),
    SelectServer(String),
    PasteRouting,
    CopyRouting(String),
    OpenRoutingFolder,
    InstallRulePack(String),
    CheckServices,
    ToggleYtDiscordBypass,
    OpenTelegramProxy,
    SelectBypassStrategy(String),
    DownloadZapret,
    DownloadZapret2,
    OpenGemini(bool),
    SelectMihomoGroupNode {
        profile_id: String,
        group: String,
        name: String,
    },
    SwitchHomeMihomoGroup(i32),
    InspectServer(String),
    RunServerSpeedTest(String),
    CompareSpeed(Vec<String>),
    StopComparison,
    CreateWarp,
    CloseServerInspector,
    Quit,
}

#[derive(Debug, Clone, PartialEq)]
pub enum PrefsPatch {
    ThemeMode(ThemeMode),
    Seasonal(bool),
    Accent(String),
    Language(Language),
    ConnectionMode(ConnectionMode),
    KillSwitch(bool),
    AutoFailover(bool),
    AdBlocking(bool),
    AutoUpdate(bool),
    UpdateInterval(u32),
    Channel(nimbo_desktop_core::state::UpdateChannel),
    LaunchAtLogin(bool),
    AutoConnect(bool),
    StartMinimized(bool),
    MinimizeToTray(bool),
    TrayEconomyMode(bool),
    CheckUpdates(bool),
    PingOnLaunch(bool),
    /// Any other preference field (see [`PrefField`]).
    Pref(PrefField),
}

pub fn settings_from(
    preferences: &AppPreferences,
    core: CorePref,
    connection_mode: ConnectionMode,
) -> SettingsView {
    SettingsView {
        theme_mode: preferences.theme_mode,
        seasonal: preferences.seasonal_theme == "new_year",
        accent_color: preferences.accent_color.clone(),
        language: preferences.language,
        core,
        connection_mode,
        kill_switch: preferences.connection_kill_switch,
        auto_failover: preferences.connection_auto_failover,
        ad_blocking: preferences.ad_blocking_enabled,
        auto_update: preferences.subscriptions_auto_update,
        update_interval_hours: preferences.subscriptions_update_interval_hours,
        channel: preferences.update_channel,
        launch_at_login: preferences.launch_at_login,
        auto_connect: preferences.auto_connect_on_launch,
        start_minimized: preferences.start_minimized,
        minimize_to_tray: preferences.minimize_to_tray,
        check_updates: preferences.check_updates_on_launch,
        ping_on_launch: preferences.ping_on_launch,
        helper_installed: false,
        helper_running: false,
        tun_ready: false,
        tun_message: String::new(),
        run_through_menu: false,
        // Older versions nested a second globe inside the map. Interpret it as the dashboard globe.
        home_view_map: preferences.home_view.trim() == "map" && !preferences.home_map_globe,
        latency_protocol: preferences.latency_protocol.clone(),
        prefs: preferences.clone(),
    }
}

pub fn apply_patch(preferences: &mut AppPreferences, patch: &PrefsPatch) {
    match patch {
        PrefsPatch::ThemeMode(mode) => preferences.theme_mode = *mode,
        PrefsPatch::Seasonal(enabled) => {
            preferences.seasonal_theme = if *enabled { "new_year" } else { "default" }.into()
        }
        PrefsPatch::Accent(color) => {
            preferences.accent_mode = nimbo_desktop_core::state::AccentMode::Custom;
            preferences.accent_color = color.clone();
        }
        PrefsPatch::Language(language) => preferences.language = *language,
        PrefsPatch::KillSwitch(enabled) => preferences.connection_kill_switch = *enabled,
        PrefsPatch::AutoFailover(enabled) => preferences.connection_auto_failover = *enabled,
        PrefsPatch::AdBlocking(enabled) => preferences.ad_blocking_enabled = *enabled,
        PrefsPatch::AutoUpdate(enabled) => preferences.subscriptions_auto_update = *enabled,
        PrefsPatch::UpdateInterval(hours) => {
            preferences.subscriptions_update_interval_hours = *hours
        }
        PrefsPatch::Channel(channel) => preferences.update_channel = *channel,
        PrefsPatch::LaunchAtLogin(enabled) => preferences.launch_at_login = *enabled,
        PrefsPatch::AutoConnect(enabled) => preferences.auto_connect_on_launch = *enabled,
        PrefsPatch::StartMinimized(enabled) => preferences.start_minimized = *enabled,
        PrefsPatch::MinimizeToTray(enabled) => preferences.minimize_to_tray = *enabled,
        PrefsPatch::TrayEconomyMode(enabled) => preferences.tray_economy_mode = *enabled,
        PrefsPatch::CheckUpdates(enabled) => preferences.check_updates_on_launch = *enabled,
        PrefsPatch::PingOnLaunch(enabled) => preferences.ping_on_launch = *enabled,
        PrefsPatch::ConnectionMode(_) => {}
        PrefsPatch::Pref(field) => field.apply(preferences),
    }
}

/// SOCKS settings change from the connection page (React `ProxySettingsPatch`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProxyPatch {
    Username(String),
    Password(String),
    RequireAuth(bool),
    BlockUdp(bool),
}

/// Preference fields without a dedicated [`PrefsPatch`] variant.
#[derive(Debug, Clone, PartialEq)]
pub enum PrefField {
    AutoConnectFastest(bool),
    ShowSpeedChart(bool),
    ShowMemoryUsage(bool),
    HomeViewMap(bool),
    HomeWidgets(Vec<String>),
    HomeWidgetLayout(String),
    HomeWidgetDensity(String),
    HomeWidgetSizes(std::collections::BTreeMap<String, String>),
    DisplayFont(nimbo_desktop_core::state::DisplayFont),
    BypassStrategy(String),
    ZapretTelegram(bool),
    CheckPlugins(nimbo_desktop_core::service_checks::Registry),
    GeminiRoutingEnabled(bool),
    NavIconMotion(bool),
    ShowSubscriptionLogo(bool),
    ProviderTheme(bool),
    TunnelSniffing(bool),
    TunnelMux(bool),
    TunnelMuxConcurrency(u32),
    TunnelXudpConcurrency(i32),
    TunnelXudpUdp443(String),
    TunnelTlsFragmentation(bool),
    TunnelDns(String),
    TunnelMtu(u32),
    LanAllowConnections(bool),
    LanAllowTethering(bool),
    LanProxy(bool),
    LanTcpIdleTimeout(u32),
    LanMaxTcp(u32),
    LanMaxUdp(u32),
    LanIpFamily(String),
    SubscriptionsNotifyExpiration(bool),
    SubscriptionsExpirationThresholdDays(u32),
    SubscriptionsNotifyUpdates(bool),
    SubscriptionsUpdateOnLaunch(bool),
    SubscriptionsPingAfterUpdate(bool),
    ServersSorting(String),
    ServersUiScale(u32),
    ServersProxyOnlyButton(bool),
    ServersGroupByCategory(bool),
    LatencyProtocol(String),
    LatencyTestUrl(String),
    LatencyTimeoutMs(u32),
    LatencyDisplayFormat(String),
}

pub fn select_bypass_strategy(prefs: &mut AppPreferences, next: &str) {
    use nimbo_desktop_core::dpi_bypass::strategy_by_id;
    let previous = strategy_by_id(&prefs.bypass_strategy);
    let next = strategy_by_id(next);
    if previous.engine != next.engine {
        prefs.recent_bypass_strategies.retain(|id| {
            let item = strategy_by_id(id);
            item.id == id && item.engine != previous.engine && item.engine != next.engine
        });
        prefs.recent_bypass_strategies.truncate(1);
        prefs.recent_bypass_strategies.push(previous.id.to_owned());
    }
    prefs.bypass_strategy = next.id.to_owned();
}

impl PrefField {
    pub fn apply(&self, p: &mut AppPreferences) {
        match self {
            PrefField::AutoConnectFastest(v) => p.auto_connect_fastest = *v,
            PrefField::ShowSpeedChart(v) => p.show_speed_chart = *v,
            PrefField::ShowMemoryUsage(v) => p.show_memory_usage = *v,
            PrefField::HomeViewMap(v) => {
                p.home_view = if *v { "map" } else { "button" }.into();
                p.home_map_globe = false;
            }
            PrefField::HomeWidgets(v) => p.home_widgets = v.clone(),
            PrefField::HomeWidgetLayout(v) => p.home_widget_layout = v.clone(),
            PrefField::HomeWidgetDensity(v) => p.home_widget_density = v.clone(),
            PrefField::HomeWidgetSizes(v) => p.home_widget_sizes = v.clone(),
            PrefField::DisplayFont(v) => p.display_font = *v,
            PrefField::BypassStrategy(v) => select_bypass_strategy(p, v),
            PrefField::CheckPlugins(v) => p.service_checks = v.clone(),
            PrefField::ZapretTelegram(enabled) => {
                p.zapret2_telegram = *enabled;
                if *enabled && !p.bypass_strategy.starts_with("zapret2_") {
                    select_bypass_strategy(p, "zapret2_auto");
                }
            }
            PrefField::GeminiRoutingEnabled(v) => p.gemini_routing_enabled = *v,
            PrefField::NavIconMotion(v) => p.nav_icon_motion = *v,
            PrefField::ShowSubscriptionLogo(v) => p.show_subscription_logo = *v,
            PrefField::ProviderTheme(v) => p.provider_theme = *v,
            PrefField::TunnelSniffing(v) => p.tunnel_sniffing = *v,
            PrefField::TunnelMux(v) => p.tunnel_mux_enabled = *v,
            PrefField::TunnelMuxConcurrency(v) => p.tunnel_mux_concurrency = *v,
            PrefField::TunnelXudpConcurrency(v) => p.tunnel_xudp_concurrency = *v,
            PrefField::TunnelXudpUdp443(v) => p.tunnel_xudp_udp443 = v.clone(),
            PrefField::TunnelTlsFragmentation(v) => p.tunnel_tls_fragmentation = *v,
            PrefField::TunnelDns(v) => p.tunnel_dns = v.clone(),
            PrefField::TunnelMtu(v) => p.tunnel_mtu = *v,
            PrefField::LanAllowConnections(v) => p.lan_allow_connections = *v,
            PrefField::LanAllowTethering(v) => p.lan_allow_tethering = *v,
            PrefField::LanProxy(v) => p.lan_proxy_enabled = *v,
            PrefField::LanTcpIdleTimeout(v) => p.lan_tcp_idle_timeout_sec = *v,
            PrefField::LanMaxTcp(v) => p.lan_max_tcp_connections = *v,
            PrefField::LanMaxUdp(v) => p.lan_max_udp_connections = *v,
            PrefField::LanIpFamily(v) => p.lan_preferred_ip_family = v.clone(),
            PrefField::SubscriptionsNotifyExpiration(v) => p.subscriptions_notify_expiration = *v,
            PrefField::SubscriptionsExpirationThresholdDays(v) => {
                p.subscriptions_expiration_threshold_days = *v
            }
            PrefField::SubscriptionsNotifyUpdates(v) => p.subscriptions_notify_updates = *v,
            PrefField::SubscriptionsUpdateOnLaunch(v) => p.subscriptions_update_on_launch = *v,
            PrefField::SubscriptionsPingAfterUpdate(v) => p.subscriptions_ping_after_update = *v,
            PrefField::ServersSorting(v) => p.servers_sorting = v.clone(),
            PrefField::ServersUiScale(v) => p.servers_ui_scale = *v,
            PrefField::ServersProxyOnlyButton(v) => p.servers_proxy_only_button = *v,
            PrefField::ServersGroupByCategory(v) => p.servers_group_by_category = *v,
            PrefField::LatencyProtocol(v) => p.latency_protocol = v.clone(),
            PrefField::LatencyTestUrl(v) => p.latency_test_url = v.clone(),
            PrefField::LatencyTimeoutMs(v) => p.latency_timeout_ms = *v,
            PrefField::LatencyDisplayFormat(v) => p.latency_display_format = v.clone(),
        }
    }
}

/// Subscription settings dialog (React `SubscriptionSettingsDialog`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SubSettingsDraft {
    pub url: String,
    pub name: String,
    pub show_on_home: bool,
    pub interval_minutes: u32,
}

/// Provider texts of a subscription for the info dialog.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SubMeta {
    pub description: String,
    pub support_url: Option<String>,
    pub website_url: Option<String>,
}

/// Live SOCKS/HTTP proxy settings (`AppStatus`), with editable drafts.
#[derive(Debug, Clone, Default)]
pub struct ProxyView {
    pub socks_port: u16,
    pub http_port: u16,
    pub username: String,
    pub password: String,
    pub require_auth: bool,
    pub block_udp: bool,
    pub username_draft: Option<String>,
    pub password_draft: Option<String>,
}

/// «Автоподключение по сети» (`on_demand`), a local draft until «Сохранить».
#[derive(Debug, Clone, Default)]
pub struct OnDemandView {
    pub loaded: bool,
    pub supported: bool,
    pub phase: String,
    pub paused: bool,
    pub target_name: Option<String>,
    pub draft: nimbo_desktop_core::on_demand::Settings,
    pub ssids: String,
    pub dirty: bool,
    pub saving: bool,
    pub saved: bool,
    pub error: Option<String>,
}

/// Network check «Пинг» tab.
#[derive(Debug, Clone, Default)]
pub struct NetPingView {
    pub running: bool,
    pub host: String,
    pub via_proxy: bool,
    pub samples: Vec<Option<u64>>,
    pub error: Option<String>,
}

/// Network check «Скорость» tab; values arrive stage by stage.
#[derive(Debug, Clone, Default)]
pub struct NetSpeedView {
    pub running: bool,
    /// "latency" | "download" | "upload" | "done" | "" (idle).
    pub stage: String,
    pub latency_ms: Option<f64>,
    pub download_mbps: Option<f64>,
    pub upload_mbps: Option<f64>,
    pub error: Option<String>,
}

#[derive(Debug, Clone)]
pub struct ServerInspectorState {
    pub meta: nimbo_desktop_core::commands::ServerInspectorMeta,
    pub report: Option<nimbo_desktop_core::network_check::ServerInspectReport>,
    pub testing: bool,
    pub show_qr: bool,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub struct ExtrasView {
    pub proxy: ProxyView,
    pub on_demand: OnDemandView,
    pub net_ping: NetPingView,
    pub net_speed: NetSpeedView,
    pub backup_password: String,
    pub backup_payload: String,
    pub backup_busy: bool,
    /// React keeps «Показывать „Что нового“» in localStorage; here it lives in the UI state.
    pub hide_release_notes: bool,
    pub kill_switch_busy: bool,
    pub confirm_clear_notifications: bool,
    pub sub_info: Option<String>,
    pub sub_settings: Option<SubSettingsDraft>,
    pub sub_meta: std::collections::HashMap<String, SubMeta>,
    /// Subscription url whose «Авто» search is running.
    pub auto_searching: Option<String>,
    pub mihomo_source: String,
    pub mihomo_message: Option<String>,
    pub ua_override: Option<String>,
    pub ua_custom_draft: String,
    pub speed_run_id: u64,
    pub server_inspector: Option<ServerInspectorState>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn server_search_matches_name_protocol_and_subscription() {
        let row = ServerRow {
            id: "1".into(),
            name: "Amsterdam".into(),
            protocol: "VLESS".into(),
            subscription: "Основная".into(),
            subscription_url: "https://example.com/sub".into(),
            ping_ms: Some(42),
            active: false,
        };
        assert!(row.matches(""));
        assert!(row.matches("amst"));
        assert!(row.matches("vless"));
        assert!(row.matches("основ"));
        assert!(!row.matches("tokyo"));
    }

    #[test]
    fn server_search_aliases_and_quick_filters() {
        let adblock = ServerRow {
            id: "1".into(),
            name: "Россия · Без рекламы · gRPC".into(),
            protocol: "VLESS".into(),
            subscription: "Main".into(),
            subscription_url: "https://example.com/sub".into(),
            ping_ms: Some(99),
            active: false,
        };
        let bypass = ServerRow {
            id: "2".into(),
            name: "Обход LTE #1".into(),
            protocol: "VLESS".into(),
            subscription: "Main".into(),
            subscription_url: "https://example.com/sub".into(),
            ping_ms: Some(150),
            active: false,
        };
        assert!(adblock.matches_search("adblock"));
        assert!(adblock.matches_search("адблок"));
        assert!(adblock.matches_search("без рекламы"));
        assert!(!bypass.matches_search("adblock"));
        assert!(bypass.matches_search("bypass"));
        assert!(bypass.matches_search("обход"));

        let mut favs = std::collections::HashSet::new();
        favs.insert("2".into());
        assert!(ServerQuickFilter::AdBlock.matches(&adblock, &favs));
        assert!(!ServerQuickFilter::AdBlock.matches(&bypass, &favs));
        assert!(ServerQuickFilter::Bypass.matches(&bypass, &favs));
        assert!(ServerQuickFilter::Favorites.matches(&bypass, &favs));
        assert!(!ServerQuickFilter::Favorites.matches(&adblock, &favs));
    }

    #[test]
    fn protocol_filter_separates_known_and_other() {
        assert!(ProtoFilter::Vless.matches("VLESS"));
        assert!(ProtoFilter::Awg.matches("AWG"));
        assert!(ProtoFilter::Other.matches("naive"));
        assert!(!ProtoFilter::Other.matches("trojan"));
    }

    #[test]
    fn legacy_nested_globe_opens_on_dashboard_then_unfolds_directly() {
        let mut prefs = AppPreferences {
            home_view: "map".into(),
            home_map_globe: true,
            ..Default::default()
        };
        let flat = |p: &AppPreferences| {
            settings_from(p, CorePref::Auto, ConnectionMode::Tun).home_view_map
        };
        assert!(!flat(&prefs));
        for mode in [true, false, true] {
            apply_patch(&mut prefs, &PrefsPatch::Pref(PrefField::HomeViewMap(mode)));
            assert_eq!(flat(&prefs), mode);
            assert!(!prefs.home_map_globe);
        }
    }

    #[test]
    fn preference_patches_touch_only_their_field() {
        let mut prefs = AppPreferences::default();
        let before = prefs.clone();
        apply_patch(&mut prefs, &PrefsPatch::ThemeMode(ThemeMode::Light));
        assert_eq!(prefs.theme_mode, ThemeMode::Light);
        assert_eq!(prefs.language, before.language);
    }
}
