//! Display models and the unidirectional action list shared by the shell,
//! screens and snapshot tests. Nothing here touches the core or the network.

use std::time::Instant;

use nimbo_desktop_core::state::{AppPreferences, ConnectionMode, Language, ThemeMode};
use nimbo_desktop_core::news::{NewsItem, NewsOrigin};

use crate::i18n::Lang;
use crate::theme::Theme;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Screen {
    Home,
    Servers,
    Subscriptions,
    Settings,
    About,
}

impl Screen {
    pub const ALL: [Screen; 5] = [
        Screen::Home,
        Screen::Servers,
        Screen::Subscriptions,
        Screen::Settings,
        Screen::About,
    ];

    pub fn label(self, lang: Lang) -> &'static str {
        match self {
            Screen::Home => lang.tr("Главная", "Home"),
            Screen::Servers => lang.tr("Серверы", "Servers"),
            Screen::Subscriptions => lang.tr("Подписки", "Subscriptions"),
            Screen::Settings => lang.tr("Настройки", "Settings"),
            Screen::About => lang.tr("О программе", "About"),
        }
    }

    pub fn route(self) -> &'static str {
        match self {
            Screen::Home => "home",
            Screen::Servers => "servers",
            Screen::Subscriptions => "subscriptions",
            Screen::Settings => "settings",
            Screen::About => "about",
        }
    }

    pub fn from_route(route: &str) -> Option<Self> {
        match route {
            "home" => Some(Screen::Home),
            "servers" => Some(Screen::Servers),
            "subscriptions" => Some(Screen::Subscriptions),
            "settings" => Some(Screen::Settings),
            "about" => Some(Screen::About),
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
            ConnState::Disconnected => lang.tr("Не подключено", "Disconnected"),
            ConnState::Connecting => lang.tr("Подключение…", "Connecting…"),
            ConnState::Connected => lang.tr("Подключено", "Connected"),
            ConnState::Error => lang.tr("Ошибка", "Error"),
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct TrafficView {
    pub available: bool,
    pub up_bps: f64,
    pub down_bps: f64,
    pub session_up: u64,
    pub session_down: u64,
    pub all_time_up: u64,
    pub all_time_down: u64,
    pub monthly_up: u64,
    pub monthly_down: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServerRow {
    pub id: String,
    pub name: String,
    pub protocol: String,
    pub subscription: String,
    pub ping_ms: Option<u64>,
    pub active: bool,
}

impl ServerRow {
    pub fn matches(&self, query: &str) -> bool {
        let query = query.trim().to_lowercase();
        query.is_empty()
            || self.name.to_lowercase().contains(&query)
            || self.protocol.to_lowercase().contains(&query)
            || self.subscription.to_lowercase().contains(&query)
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
}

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
            ProtoFilter::Other => !matches!(
                protocol.to_lowercase().as_str(),
                "vless" | "vmess" | "trojan"
            ) && !protocol.to_lowercase().contains("shadow")
                && !protocol.to_lowercase().contains("hysteria")
                && !protocol.to_lowercase().contains("awg"),
        }
    }
}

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
    pub const ALL: [CorePref; 4] =
        [CorePref::Auto, CorePref::Xray, CorePref::Awg, CorePref::Mihomo];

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
            CorePref::Auto => lang.tr(
                "По формату подписки",
                "Follow the subscription format",
            ),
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

#[derive(Debug, Clone)]
pub struct AppView {
    pub screen: Screen,
    pub lang: Lang,
    pub theme: Theme,
    pub status: StatusView,
    pub traffic: TrafficView,
    pub servers: Vec<ServerRow>,
    pub subscriptions: Vec<SubscriptionRow>,
    pub settings: SettingsView,
    pub about: AboutView,
    pub search: String,
    pub filter: ProtoFilter,
    pub sub_url: String,
    pub sub_error: Option<String>,
    pub busy: Option<Busy>,
    pub toasts: Vec<Toast>,
    pub confirm_remove: Option<String>,
    pub new_year_hint: bool,
    pub toast_seq: u64,
}

impl AppView {
    pub fn new(lang: Lang, theme: Theme, settings: SettingsView) -> Self {
        let mode = settings.connection_mode;
        Self {
            screen: Screen::Home,
            lang,
            theme,
            status: StatusView::empty(mode),
            traffic: TrafficView::default(),
            servers: Vec::new(),
            subscriptions: Vec::new(),
            settings,
            about: AboutView::default(),
            search: String::new(),
            filter: ProtoFilter::All,
            sub_url: String::new(),
            sub_error: None,
            busy: None,
            toasts: Vec::new(),
            confirm_remove: None,
            new_year_hint: false,
            toast_seq: 0,
        }
    }

    pub fn active_server(&self) -> Option<&ServerRow> {
        let active_id = self.status.server_name.as_ref()?;
        self.servers.iter().find(|row| &row.name == active_id)
    }

    pub fn push_toast(&mut self, text: impl Into<String>, kind: ToastKind) {
        self.toast_seq += 1;
        self.toasts.push(Toast {
            text: text.into(),
            kind,
            created: Instant::now(),
        });
        if self.toasts.len() > 4 {
            self.toasts.remove(0);
        }
    }

    pub fn prune_toasts(&mut self, max_age: std::time::Duration) {
        self.toasts.retain(|toast| toast.created.elapsed() < max_age);
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Action {
    Navigate(Screen),
    ToggleConnection,
    PingAll,
    RefreshSub(String),
    AskRemoveSub(String),
    RemoveSub(String),
    CancelRemove,
    AddSub(String),
    SetSubInterval(String, Option<u32>),
    SetSubHome(String, bool),
    PatchPreferences(PrefsPatch),
    SetCore(CorePref),
    CheckUpdates,
    RefreshNews,
    OpenUrl(String),
    Copy(String),
    DismissHint,
    ConnectServer(String),
    ToggleTheme,
    InstallTun,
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
    AutoUpdate(bool),
    UpdateInterval(u32),
    Channel(nimbo_desktop_core::state::UpdateChannel),
    LaunchAtLogin(bool),
    AutoConnect(bool),
    StartMinimized(bool),
    MinimizeToTray(bool),
    CheckUpdates(bool),
    PingOnLaunch(bool),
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
        PrefsPatch::AutoUpdate(enabled) => preferences.subscriptions_auto_update = *enabled,
        PrefsPatch::UpdateInterval(hours) => {
            preferences.subscriptions_update_interval_hours = *hours
        }
        PrefsPatch::Channel(channel) => preferences.update_channel = *channel,
        PrefsPatch::LaunchAtLogin(enabled) => preferences.launch_at_login = *enabled,
        PrefsPatch::AutoConnect(enabled) => preferences.auto_connect_on_launch = *enabled,
        PrefsPatch::StartMinimized(enabled) => preferences.start_minimized = *enabled,
        PrefsPatch::MinimizeToTray(enabled) => preferences.minimize_to_tray = *enabled,
        PrefsPatch::CheckUpdates(enabled) => preferences.check_updates_on_launch = *enabled,
        PrefsPatch::PingOnLaunch(enabled) => preferences.ping_on_launch = *enabled,
        PrefsPatch::ConnectionMode(_) => {}
    }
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
    fn protocol_filter_separates_known_and_other() {
        assert!(ProtoFilter::Vless.matches("VLESS"));
        assert!(ProtoFilter::Awg.matches("AWG"));
        assert!(ProtoFilter::Other.matches("naive"));
        assert!(!ProtoFilter::Other.matches("trojan"));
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
