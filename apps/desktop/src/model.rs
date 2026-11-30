//! Display models and the unidirectional action list shared by the shell,
//! screens and snapshot tests. Nothing here touches the core or the network.

use std::time::Instant;

use nimbo_desktop_core::state::{AppPreferences, ConnectionMode, Language, ThemeMode};
use nimbo_desktop_core::news::{NewsItem, NewsOrigin};
use nimbo_desktop_core::updater::UpdateInfo;

use crate::i18n::Lang;
use crate::theme::Theme;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Screen {
    Home,
    Profiles,
    Servers,
    Statistics,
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
    /// The nine destinations of the wide sidebar, in design order.
    #[cfg(test)]
    pub const ALL: [Screen; 12] = [
        Screen::Home,
        Screen::Profiles,
        Screen::Servers,
        Screen::Statistics,
        Screen::Routing,
        Screen::Modules,
        Screen::Applications,
        Screen::Notifications,
        Screen::Sync,
        Screen::Settings,
        Screen::About,
        Screen::Mihomo,
    ];

    pub const NAV: [Screen; 9] = [
        Screen::Home,
        Screen::Profiles,
        Screen::Statistics,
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
            Screen::Profiles => lang.tr("Профили", "Profiles"),
            Screen::Servers => lang.tr("Серверы", "Servers"),
            Screen::Statistics => lang.tr("Статистика", "Statistics"),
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
            Screen::About => Screen::Settings,
            other => other,
        }
    }

    pub fn is_utility(self) -> bool {
        matches!(
            self,
            Screen::Modules | Screen::Applications | Screen::Notifications
        )
    }

    pub fn has_sidebar_divider_before(self) -> bool {
        matches!(self, Screen::Routing | Screen::Sync)
    }

    pub fn route(self) -> &'static str {
        match self {
            Screen::Home => "home",
            Screen::Profiles => "profiles",
            Screen::Servers => "servers",
            Screen::Statistics => "statistics",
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
            "profiles" | "subscriptions" => Some(Screen::Profiles),
            "servers" => Some(Screen::Servers),
            "statistics" => Some(Screen::Statistics),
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

impl StatusView {
    /// Short "ping · uptime" suffix shared by the statistics header.
    pub fn session_summary(&self, lang: Lang) -> Option<String> {
        if self.state != ConnState::Connected {
            return None;
        }
        let mut parts = Vec::new();
        if let Some(ms) = self.ping_ms {
            parts.push(format!("{ms} {}", lang.tr("мс", "ms")));
        }
        if let Some(seconds) = self.uptime_secs {
            parts.push(if lang.is_ru() {
                format!("сессия {}", crate::format::uptime(seconds))
            } else {
                let hours = seconds / 3600;
                let minutes = (seconds % 3600) / 60;
                if hours > 0 {
                    format!("session {hours}h {minutes:02}m")
                } else {
                    format!("session {minutes}m")
                }
            });
        }
        if parts.is_empty() {
            None
        } else {
            Some(parts.join(" · "))
        }
    }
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
            StatsTab::Connections => lang.tr("Соединения", "Connections"),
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

impl StatsRange {
    pub fn label(self, lang: Lang) -> &'static str {
        match self {
            StatsRange::Session => lang.tr("Текущая сессия", "Current session"),
            StatsRange::Month => lang.tr("Текущий месяц", "Current month"),
            StatsRange::AllTime => lang.tr("За всё время", "All time"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConnectionRow {
    pub protocol: String,
    pub source: String,
    pub destination: String,
    pub route: String,
    pub process: String,
}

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
    pub logs: Vec<LogRow>,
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
            NotificationKind::Update => lang.tr("обновление", "update"),
            NotificationKind::Ready => lang.tr("готово", "ready"),
            NotificationKind::Error => lang.tr("ошибка", "error"),
            NotificationKind::Activity => lang.tr("активность", "activity"),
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
            NotifFilter::Ready => lang.tr("Готово", "Ready"),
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
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModuleDraft {
    pub id: String,
    pub name: String,
    pub text: String,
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

/// Sub-pages reachable from the Settings hub. `None` means the hub itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingsPage {
    Connection,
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
    pub preferred_core: String,
    pub url: String,
    pub error: Option<String>,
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
    pub downloaded_path: Option<String>,
}

#[derive(Debug, Clone)]
pub struct AppView {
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
    pub sync_devices: Vec<SyncDeviceRow>,
    pub sync_expanded: Option<String>,
    pub sync_pair_code: Option<String>,
    pub sync_pair_state: Option<String>,
    pub module_draft: Option<ModuleDraft>,
    pub settings: SettingsView,
    pub settings_page: Option<SettingsPage>,
    pub settings_query: String,
    pub settings_advanced: bool,
    pub about: AboutView,
    pub search: String,
    pub filter: ProtoFilter,
    pub sub_url: String,
    pub sub_error: Option<String>,
    pub show_add_sub: bool,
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
            sync_devices: Vec::new(),
            sync_expanded: None,
            sync_pair_code: None,
            sync_pair_state: None,
            module_draft: None,
            settings,
            settings_page: None,
            settings_query: String::new(),
            settings_advanced: false,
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
    SetSubHome(String, bool),
    PatchPreferences(PrefsPatch),
    SetCore(CorePref),
    CheckUpdates,
    DownloadUpdate,
    RunNetworkCheck,
    ExportBackup,
    RefreshNews,
    OpenUrl(String),
    Copy(String),
    DismissHint,
    ConnectServer(String),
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
    SyncStart,
    SyncRemoveDevice(String),
    SetSyncAuto(String, bool),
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
    AdBlocking(bool),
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
