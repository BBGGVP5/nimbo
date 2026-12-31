use std::collections::{HashMap, VecDeque};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Child;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use nimbo_subscription::{dedupe_subscription_servers, Subscription};

use crate::cross_sync::PairedDevice;

const STORAGE_FILE: &str = "subscriptions.json";

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PersistedState {
    #[serde(default)]
    pub on_demand: crate::on_demand::Config,
    #[serde(default)]
    pub core_profiles: nimbo_mihomo::CoreProfiles,
    /// Captured by a manual connection; recovery/Auto keep this preference even
    /// when settings change. None is a legacy state without a session snapshot.
    #[serde(default)]
    pub session_core_preference: Option<nimbo_mihomo::selection::CorePreference>,
    /// Session option, never written into the user's routing profile.
    #[serde(default)]
    pub session_gaming: bool,
    #[serde(default)]
    pub pending_mihomo_proxy_port: Option<u16>,
    /// A requested external policy may remain after native/helper failure.
    #[serde(default)]
    pub pending_mihomo_kill_switch: bool,
    #[serde(default)]
    pub subscriptions: Vec<Subscription>,
    #[serde(default)]
    pub active_server_id: Option<String>,
    #[serde(default)]
    pub active_subscription_url: Option<String>,
    /// Persistent user intent; unlike active_server_id this is not one node.
    #[serde(default)]
    pub auto_subscription_url: Option<String>,
    #[serde(default)]
    pub user_agent_override: Option<String>,
    #[serde(default)]
    pub app_proxy_rules: Vec<AppProxyRule>,
    #[serde(default)]
    pub connected: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub connected_at: Option<u64>,
    #[serde(default)]
    pub connection_mode: ConnectionMode,
    #[serde(default = "default_socks_username")]
    pub socks_username: String,
    #[serde(default = "default_socks_password")]
    pub socks_password: String,
    #[serde(default)]
    pub require_socks_auth: bool,
    #[serde(default)]
    pub block_socks_udp: bool,
    #[serde(default)]
    pub server_pings: HashMap<String, u64>,
    #[serde(default)]
    pub xray_templates: HashMap<String, serde_json::Value>,
    #[serde(default)]
    pub preferences: AppPreferences,
    #[serde(default = "default_routing_profile_id")]
    pub active_routing_profile: String,
    #[serde(default)]
    pub routing_profiles: Vec<RoutingProfile>,
    /// Пользовательские модули маршрутизации: текст правил как его написали.
    #[serde(default)]
    pub routing_modules: Vec<nimbo_xray_config::RoutingModule>,
    #[serde(default)]
    pub deleted_builtin_profiles: Vec<String>,
    #[serde(default)]
    pub traffic_totals: TrafficTotals,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pending_system_proxy_snapshot: Option<SystemProxySnapshot>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pending_tun_snapshot: Option<TunRuntimeSnapshot>,
    #[serde(default)]
    pub paired_devices: Vec<PairedDevice>,
    /// Stable identity of this Desktop installation for end-to-end device pairing.
    /// Older Beta 5 state files did not contain it, so it is generated lazily.
    #[serde(default)]
    pub cross_sync_device_id: String,
}

impl PersistedState {
    /// Возвращает `true`, если что-то поправила: сохранять файл заново имеет
    /// смысл только тогда. Прежде состояние переписывалось при каждом запуске
    /// — несколько мегабайт на диск до появления окна.
    pub fn normalize_runtime_defaults(&mut self) -> bool {
        let mut changed = false;
        if self.on_demand.settings.clone().validated().is_err() {
            self.on_demand = crate::on_demand::Config::default();
            changed = true;
        }
        if self.socks_username.trim().is_empty() {
            self.socks_username = default_socks_username();
            changed = true;
        }
        if self.socks_password.trim().is_empty() {
            self.socks_password = default_socks_password();
            changed = true;
        }
        changed | self.normalize_sync_placeholders() | self.normalize_subscription_servers()
    }

    fn normalize_sync_placeholders(&mut self) -> bool {
        // Older Android peers exported a local document ID as a subscription
        // URL. Only discard its untouched, empty link-only import; never infer
        // a duplicate from a title or discard initialized/native profile data.
        let default_meta =
            serde_json::to_value(nimbo_subscription::SubscriptionMeta::default()).ok();
        let mut removed = std::collections::HashSet::new();
        self.subscriptions.retain(|sub| {
            let placeholder = crate::cross_sync::is_internal_mihomo_url(&sub.url)
                && sub.parser_revision == 0
                && sub.fetched_at == 0
                && sub.servers.is_empty()
                && sub.info.is_none()
                && serde_json::to_value(&sub.meta).ok() == default_meta;
            if placeholder {
                removed.insert(sub.url.clone());
            }
            !placeholder
        });
        if removed.is_empty() {
            return false;
        }
        removed.retain(|url| !self.subscriptions.iter().any(|sub| &sub.url == url));
        if self
            .active_subscription_url
            .as_ref()
            .is_some_and(|url| removed.contains(url))
        {
            self.active_subscription_url = None;
        }
        if self
            .auto_subscription_url
            .as_ref()
            .is_some_and(|url| removed.contains(url))
        {
            self.auto_subscription_url = None;
        }
        true
    }

    fn normalize_subscription_servers(&mut self) -> bool {
        let mut aliases = HashMap::new();
        for subscription in &mut self.subscriptions {
            aliases.extend(dedupe_subscription_servers(&mut subscription.servers));
        }

        if aliases.is_empty() {
            return false;
        }

        if let Some(active_server_id) = self.active_server_id.clone() {
            if let Some(replacement) = aliases.get(&active_server_id) {
                self.active_server_id = Some(replacement.clone());
            }
        }

        for (removed_id, kept_id) in aliases {
            let Some(removed_ping) = self.server_pings.remove(&removed_id) else {
                continue;
            };
            self.server_pings
                .entry(kept_id)
                .and_modify(|current| *current = (*current).min(removed_ping))
                .or_insert(removed_ping);
        }
        true
    }
}

fn default_routing_profile_id() -> String {
    "global".into()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RoutingProfile {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub builtin: bool,
    #[serde(default = "default_domain_strategy")]
    pub domain_strategy: String,
    #[serde(default = "default_rule_order")]
    pub rule_order: String,
    #[serde(default = "default_true")]
    pub global_proxy: bool,
    #[serde(default = "default_true")]
    pub bypass_local_ip: bool,
    #[serde(default)]
    pub fake_dns: bool,
    #[serde(default = "default_remote_dns_ip")]
    pub remote_dns_ip: String,
    #[serde(default = "default_local_dns_ip")]
    pub local_dns_ip: String,
    #[serde(default = "default_remote_dns_url")]
    pub remote_dns_url: String,
    #[serde(default)]
    pub direct_domains: Vec<String>,
    #[serde(default)]
    pub direct_ips: Vec<String>,
    #[serde(default)]
    pub proxy_domains: Vec<String>,
    #[serde(default)]
    pub proxy_ips: Vec<String>,
    #[serde(default)]
    pub block_domains: Vec<String>,
    #[serde(default)]
    pub block_ips: Vec<String>,
    #[serde(default)]
    pub source_url: Option<String>,
    #[serde(default = "default_update_interval_hours")]
    pub update_interval_hours: u32,
    #[serde(default)]
    pub last_updated_at: Option<i64>,
}

fn default_domain_strategy() -> String {
    "AsIs".into()
}

fn default_rule_order() -> String {
    "block-proxy-direct".into()
}

fn default_remote_dns_ip() -> String {
    "1.1.1.1".into()
}

fn default_local_dns_ip() -> String {
    "8.8.8.8".into()
}

fn default_remote_dns_url() -> String {
    "https://1.1.1.1/dns-query".into()
}

fn default_update_interval_hours() -> u32 {
    24
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct TrafficTotals {
    #[serde(default)]
    pub all_time_upload: u64,
    #[serde(default)]
    pub all_time_download: u64,
    #[serde(default)]
    pub monthly_upload: u64,
    #[serde(default)]
    pub monthly_download: u64,
    /// "YYYY-MM" — month for which monthly_* counters are valid.
    #[serde(default)]
    pub monthly_period: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AppPreferences {
    pub launch_at_login: bool,
    pub auto_connect_on_launch: bool,
    /// Автоподключение выбирает узел по замеру, а не последний использованный.
    #[serde(default)]
    pub auto_connect_fastest: bool,
    pub start_minimized: bool,
    pub minimize_to_tray: bool,
    pub tray_economy_mode: bool,
    pub ping_on_launch: bool,
    pub check_updates_on_launch: bool,
    pub update_channel: UpdateChannel,
    pub update_wifi_only: bool,
    pub provider_theme: bool,
    pub show_subscription_logo: bool,
    #[serde(default = "default_ui_style")]
    pub ui_style: String,
    /// Подскок значков в меню; хранится, чтобы переживать перезапуск.
    #[serde(default = "default_nav_icon_motion")]
    pub nav_icon_motion: bool,
    #[serde(default = "default_interface_panel_brightness")]
    pub interface_panel_brightness: u32,
    #[serde(default)]
    pub interface_transparency: u32,
    #[serde(default = "default_interface_blur")]
    pub interface_blur: u32,
    #[serde(default = "default_interface_rounding")]
    pub interface_rounding: u32,
    pub theme_mode: ThemeMode,
    /// "default" or the seasonal "new_year" role pack.
    #[serde(default = "default_seasonal_theme")]
    pub seasonal_theme: String,
    pub accent_mode: AccentMode,
    pub accent_color: String,
    pub language: Language,
    #[serde(
        default = "default_latency_protocol",
        deserialize_with = "deserialize_latency_protocol"
    )]
    pub latency_protocol: String,
    pub latency_test_url: String,
    pub latency_timeout_ms: u32,
    pub latency_display_format: String,
    #[serde(default = "default_app_routing_mode")]
    pub app_routing_mode: String,
    #[serde(default = "default_show_speed_chart")]
    pub show_speed_chart: bool,
    #[serde(default)]
    pub show_memory_usage: bool,
    #[serde(default)]
    pub connection_kill_switch: bool,
    #[serde(default)]
    pub connection_auto_failover: bool,
    #[serde(default)]
    pub ad_blocking_enabled: bool,
    /// MTU TUN-интерфейса; 0 — оставить значение по умолчанию.
    #[serde(default)]
    pub tunnel_mtu: u32,
    /// DNS внутри туннеля через запятую; пусто — встроенная пара.
    #[serde(default)]
    pub tunnel_dns: String,
    #[serde(default = "default_true")]
    pub tunnel_sniffing: bool,
    #[serde(default)]
    pub tunnel_mux_enabled: bool,
    #[serde(default = "default_tunnel_mux_concurrency")]
    pub tunnel_mux_concurrency: u32,
    #[serde(default = "default_tunnel_xudp_concurrency")]
    pub tunnel_xudp_concurrency: i32,
    #[serde(default = "default_tunnel_xudp_udp443")]
    pub tunnel_xudp_udp443: String,
    #[serde(default)]
    pub tunnel_tls_fragmentation: bool,
    #[serde(default = "default_true")]
    pub lan_allow_connections: bool,
    #[serde(default)]
    pub lan_allow_tethering: bool,
    #[serde(default)]
    pub lan_proxy_enabled: bool,
    #[serde(default = "default_lan_tcp_idle_timeout_sec")]
    pub lan_tcp_idle_timeout_sec: u32,
    #[serde(default = "default_lan_max_tcp_connections")]
    pub lan_max_tcp_connections: u32,
    #[serde(default = "default_lan_max_udp_connections")]
    pub lan_max_udp_connections: u32,
    #[serde(default = "default_lan_preferred_ip_family")]
    pub lan_preferred_ip_family: String,
    #[serde(default = "default_true")]
    pub subscriptions_auto_update: bool,
    #[serde(default = "default_subscriptions_update_interval_hours")]
    pub subscriptions_update_interval_hours: u32,
    #[serde(default = "default_true")]
    pub subscriptions_notify_expiration: bool,
    #[serde(default = "default_subscriptions_expiration_threshold_days")]
    pub subscriptions_expiration_threshold_days: u32,
    #[serde(default = "default_true")]
    pub subscriptions_notify_updates: bool,
    #[serde(default)]
    pub subscriptions_update_on_launch: bool,
    #[serde(default)]
    pub subscriptions_ping_after_update: bool,
    #[serde(default = "default_servers_sorting")]
    pub servers_sorting: String,
    #[serde(default = "default_servers_connect_button")]
    pub servers_connect_button: String,
    /// Вид главного экрана: "button" (по умолчанию) или "map".
    #[serde(default = "default_home_view")]
    pub home_view: String,
    #[serde(default)]
    pub home_map_globe: bool,
    #[serde(default = "default_home_widgets")]
    pub home_widgets: Vec<String>,
    #[serde(default = "default_home_widget_layout")]
    pub home_widget_layout: String,
    #[serde(default = "default_home_widget_density")]
    pub home_widget_density: String,
    #[serde(default)]
    pub home_widget_sizes: std::collections::BTreeMap<String, String>,
    #[serde(default)]
    pub display_font: DisplayFont,
    #[serde(default)]
    pub bypass_yt_discord: bool,
    #[serde(default)]
    pub zapret2_telegram: bool,
    #[serde(default)]
    pub service_checks: crate::service_checks::Registry,
    #[serde(default = "default_bypass_strategy")]
    pub bypass_strategy: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub recent_bypass_strategies: Vec<String>,
    #[serde(default)]
    pub gemini_routing_enabled: bool,
    #[serde(default)]
    pub zapret_path: String,
    #[serde(default = "default_servers_ui_scale")]
    pub servers_ui_scale: u32,
    #[serde(default)]
    pub servers_proxy_only_button: bool,
    #[serde(default)]
    pub servers_group_by_category: bool,
}

fn default_show_speed_chart() -> bool {
    true
}

fn default_ui_style() -> String {
    // Signal — приборная панель 1.2: плотные данные, тёплый акцент только
    // на действиях. Прежние стили остаются доступными в настройках.
    "signal".into()
}

fn default_nav_icon_motion() -> bool {
    true
}

fn default_seasonal_theme() -> String {
    "default".into()
}

fn default_interface_panel_brightness() -> u32 {
    100
}

fn default_interface_blur() -> u32 {
    25
}

fn default_interface_rounding() -> u32 {
    100
}

fn default_tunnel_mux_concurrency() -> u32 {
    8
}

fn default_tunnel_xudp_concurrency() -> i32 {
    -1
}

fn default_tunnel_xudp_udp443() -> String {
    "reject".into()
}

fn default_app_routing_mode() -> String {
    "direct".into()
}

fn default_lan_tcp_idle_timeout_sec() -> u32 {
    60
}

fn default_lan_max_tcp_connections() -> u32 {
    256
}

fn default_lan_max_udp_connections() -> u32 {
    128
}

fn default_lan_preferred_ip_family() -> String {
    "auto".into()
}

fn default_subscriptions_update_interval_hours() -> u32 {
    6
}

fn default_subscriptions_expiration_threshold_days() -> u32 {
    3
}

fn default_servers_sorting() -> String {
    "provider".into()
}

fn default_servers_connect_button() -> String {
    "classic".into()
}

fn default_home_view() -> String {
    "button".into()
}

fn default_home_widget_layout() -> String {
    "auto".into()
}

fn default_home_widget_density() -> String {
    "comfortable".into()
}

pub fn default_home_widgets() -> Vec<String> {
    vec![
        "favorites".into(),
        "speed".into(),
        "subscriptions".into(),
        "connection".into(),
    ]
}

fn default_bypass_strategy() -> String {
    "xray_fragment_tls".into()
}

fn default_servers_ui_scale() -> u32 {
    100
}

fn default_latency_protocol() -> String {
    "nimbo".into()
}

fn deserialize_latency_protocol<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> Result<String, D::Error> {
    Ok(Option::<String>::deserialize(deserializer)?
        .filter(|value| !value.trim().is_empty())
        .unwrap_or_else(default_latency_protocol))
}

impl Default for AppPreferences {
    fn default() -> Self {
        Self {
            launch_at_login: false,
            auto_connect_on_launch: false,
            auto_connect_fastest: false,
            start_minimized: false,
            minimize_to_tray: true,
            tray_economy_mode: false,
            ping_on_launch: true,
            check_updates_on_launch: true,
            update_channel: UpdateChannel::Beta,
            update_wifi_only: false,
            provider_theme: true,
            show_subscription_logo: true,
            ui_style: default_ui_style(),
            nav_icon_motion: default_nav_icon_motion(),
            interface_panel_brightness: default_interface_panel_brightness(),
            interface_transparency: 0,
            interface_blur: default_interface_blur(),
            interface_rounding: default_interface_rounding(),
            theme_mode: ThemeMode::System,
            seasonal_theme: default_seasonal_theme(),
            accent_mode: AccentMode::Preset,
            accent_color: "#75a7ff".into(),
            language: Language::Ru,
            latency_protocol: default_latency_protocol(),
            latency_test_url: "https://www.gstatic.com/generate_204".into(),
            latency_timeout_ms: 5000,
            latency_display_format: "ms".into(),
            app_routing_mode: default_app_routing_mode(),
            show_speed_chart: true,
            show_memory_usage: false,
            connection_kill_switch: false,
            connection_auto_failover: false,
            ad_blocking_enabled: false,
            tunnel_mtu: 0,
            tunnel_dns: String::new(),
            tunnel_sniffing: true,
            tunnel_mux_enabled: false,
            tunnel_mux_concurrency: default_tunnel_mux_concurrency(),
            tunnel_xudp_concurrency: default_tunnel_xudp_concurrency(),
            tunnel_xudp_udp443: default_tunnel_xudp_udp443(),
            tunnel_tls_fragmentation: false,
            lan_allow_connections: true,
            lan_allow_tethering: false,
            lan_proxy_enabled: false,
            lan_tcp_idle_timeout_sec: default_lan_tcp_idle_timeout_sec(),
            lan_max_tcp_connections: default_lan_max_tcp_connections(),
            lan_max_udp_connections: default_lan_max_udp_connections(),
            lan_preferred_ip_family: default_lan_preferred_ip_family(),
            subscriptions_auto_update: true,
            subscriptions_update_interval_hours: default_subscriptions_update_interval_hours(),
            subscriptions_notify_expiration: true,
            subscriptions_expiration_threshold_days:
                default_subscriptions_expiration_threshold_days(),
            subscriptions_notify_updates: true,
            subscriptions_update_on_launch: false,
            subscriptions_ping_after_update: false,
            servers_sorting: default_servers_sorting(),
            servers_connect_button: default_servers_connect_button(),
            home_view: default_home_view(),
            home_map_globe: false,
            home_widgets: default_home_widgets(),
            home_widget_layout: default_home_widget_layout(),
            home_widget_density: default_home_widget_density(),
            home_widget_sizes: std::collections::BTreeMap::new(),
            display_font: DisplayFont::default(),
            bypass_yt_discord: false,
            zapret2_telegram: false,
            service_checks: Default::default(),
            bypass_strategy: default_bypass_strategy(),
            recent_bypass_strategies: Vec::new(),
            gemini_routing_enabled: false,
            zapret_path: String::new(),
            servers_ui_scale: default_servers_ui_scale(),
            servers_proxy_only_button: false,
            servers_group_by_category: false,
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum DisplayFont {
    #[default]
    Unbounded,
    Manrope,
    Golos,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum UpdateChannel {
    Stable,
    #[default]
    Beta,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum ThemeMode {
    #[default]
    System,
    Dark,
    Black,
    Light,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum AccentMode {
    System,
    #[default]
    Preset,
    Custom,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum Language {
    #[default]
    Ru,
    En,
    System,
}

impl Language {
    /// Resolves `System` to a concrete language based on the OS UI locale.
    /// Concrete `Ru`/`En` values are returned unchanged.
    pub fn resolved(self) -> Language {
        match self {
            Language::System => detect_system_language(),
            other => other,
        }
    }
}

#[cfg(windows)]
fn detect_system_language() -> Language {
    // LANG_RUSSIAN primary language identifier.
    const LANG_RUSSIAN: u16 = 0x19;
    let langid = unsafe { winapi::um::winnls::GetUserDefaultUILanguage() };
    if (langid & 0x3ff) == LANG_RUSSIAN {
        Language::Ru
    } else {
        Language::En
    }
}

#[cfg(not(windows))]
fn detect_system_language() -> Language {
    Language::En
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AppProxyRule {
    pub id: String,
    pub name: String,
    pub executable_path: String,
    pub mode: AppProxyMode,
    pub enabled: bool,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum AppProxyMode {
    Proxy,
    Direct,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum ConnectionMode {
    SystemProxy,
    #[default]
    Tun,
    Both,
}

impl ConnectionMode {
    pub fn uses_system_proxy(self) -> bool {
        matches!(self, Self::SystemProxy | Self::Both)
    }

    pub fn uses_tun(self) -> bool {
        matches!(self, Self::Tun | Self::Both)
    }
}

fn default_socks_username() -> String {
    "nimbo".into()
}

fn default_socks_password() -> String {
    let id = uuid::Uuid::new_v4().simple().to_string();
    format!("nmb-{}", &id[..16])
}

#[derive(Debug, Clone)]
pub struct TrafficRuntimeSample {
    pub at: Instant,
    pub upload: u64,
    pub download: u64,
}

#[derive(Default)]
pub struct RuntimeState {
    pub ad_blocking_active: bool,
    pub mihomo: Option<nimbo_mihomo::process::Session>,
    pub(crate) ping_route: Option<crate::latency::PingRoute>,
    pub(crate) ping_config_identity: Option<[u8; 32]>,
    pub(crate) auto_route_evidence:
        HashMap<String, crate::auto_route::evidence::Sample<crate::auto_route::ProbeContext>>,
    /// Живое соединение с привилегированным хелпером, пока поднят TUN.
    /// Обрыв соединения — сигнал хелперу погасить туннель, поэтому сессия
    /// живёт ровно столько же, сколько подключение.
    #[cfg(target_os = "linux")]
    pub tun_session: Option<crate::helper_linux::TunSession>,
    pub xray: Option<Child>,
    pub naive: Option<Child>,
    pub awg: Option<crate::awg_runtime::AwgRuntime>,
    pub trusttunnel: Option<crate::trusttunnel_runtime::TrustTunnelRuntime>,
    pub awg_route: Option<crate::awg_routes::AwgBypass>,
    pub tun2socks: Option<Child>,
    pub bypass_child: Option<Child>,
    pub bypass_proxy_snapshot: Option<SystemProxySnapshot>,
    pub bypass_active: bool,
    pub zapret2_strategy: Option<&'static str>,
    pub checks_report: Option<crate::service_checks::Report>,
    #[cfg(all(windows, target_arch = "x86_64"))]
    pub(crate) telegram_proxy: Option<crate::zapret2::TelegramProxy>,
    pub system_proxy_snapshot: Option<SystemProxySnapshot>,
    pub tun_snapshot: Option<TunRuntimeSnapshot>,
    pub traffic_samples: VecDeque<TrafficRuntimeSample>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SystemProxySnapshot {
    pub proxy_enable: Option<u32>,
    pub proxy_server: Option<String>,
    pub proxy_override: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct TunRuntimeSnapshot {
    #[serde(default)]
    pub awg_bypass_routes: Vec<crate::awg_routes::BypassRoute>,
    pub bypass_ips: Vec<String>,
    pub gateway: Option<String>,
    pub interface_index: Option<u32>,
    /// Прежняя политика исходящего трафика по профилям брандмауэра. Нужна,
    /// чтобы после kill switch вернуть ровно то, что было у пользователя,
    /// а не «как по умолчанию».
    #[serde(default)]
    pub firewall_policy: Vec<(String, String)>,
}

pub struct AppState {
    inner: Mutex<PersistedState>,
    runtime: Mutex<RuntimeState>,
    persist_lock: Mutex<()>,
    storage_path: PathBuf,
    revision: AtomicU64,
}

impl AppState {
    pub fn load() -> anyhow::Result<Self> {
        Self::load_from_path(storage_path()?)
    }

    pub(crate) fn load_from_path(storage_path: PathBuf) -> anyhow::Result<Self> {
        // Файл существовал — значит, значения по умолчанию уже применены при
        // разборе, и переписывать его при каждом запуске незачем.
        let existed = storage_path.exists();
        let mut inner = if existed {
            let bytes = std::fs::read(&storage_path)?;
            // Разбор идёт один раз. Прежде документ сначала разбирался целиком
            // в `Value` — только чтобы узнать, есть ли в нём одна настройка, —
            // а потом ещё раз в состояние. На файле в несколько мегабайт это
            // была лишняя работа при каждом запуске: отсутствующий ключ и без
            // того получает значение из `Default` (`#[serde(default)]` стоит
            // на всей структуре настроек).
            match serde_json::from_slice::<PersistedState>(&bytes) {
                Ok(s) => s,
                Err(e) => {
                    match backup_corrupted_state(&storage_path) {
                        Ok(backup) => tracing::warn!(
                            ?e,
                            backup = %backup.display(),
                            "subscriptions.json corrupted, backup created and defaults restored"
                        ),
                        Err(backup_error) => tracing::error!(
                            ?e,
                            ?backup_error,
                            "subscriptions.json corrupted and backup failed"
                        ),
                    }
                    PersistedState::default()
                }
            }
        } else {
            PersistedState::default()
        };
        let normalized = inner.normalize_runtime_defaults();
        inner.connected = false;
        inner.connected_at = None;
        let state = Self {
            inner: Mutex::new(inner),
            runtime: Mutex::new(RuntimeState::default()),
            persist_lock: Mutex::new(()),
            storage_path,
            revision: AtomicU64::new(1),
        };
        // Запись до появления окна стоит времени: несколько мегабайт с
        // ожиданием сброса на диск. Пишем, только если файла не было или
        // нормализация действительно что-то поправила.
        if !existed || normalized {
            state.persist()?;
        }
        Ok(state)
    }

    pub fn revision(&self) -> u64 {
        self.revision.load(Ordering::Acquire)
    }

    pub fn read<R>(&self, f: impl FnOnce(&PersistedState) -> R) -> R {
        f(&self.inner.lock().unwrap_or_else(|error| error.into_inner()))
    }

    pub fn snapshot(&self) -> PersistedState {
        self.inner
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .clone()
    }

    pub fn session_snapshot(&self) -> PersistedState {
        let mut snapshot = self.snapshot();
        snapshot.core_profiles.preferred_core = nimbo_mihomo::selection::recovery_preference(
            snapshot.core_profiles.preferred_core,
            snapshot.session_core_preference,
        );
        snapshot
    }

    pub fn mutate<F, R>(&self, f: F) -> anyhow::Result<R>
    where
        F: FnOnce(&mut PersistedState) -> R,
    {
        let result = {
            let mut guard = self.inner.lock().unwrap_or_else(|error| error.into_inner());
            f(&mut guard)
        };
        self.revision.fetch_add(1, Ordering::Release);
        self.persist()?;
        Ok(result)
    }

    /// Full-profile writes only become visible after durable storage succeeds.
    pub fn transaction<F, R>(&self, f: F) -> Result<R, String>
    where
        F: FnOnce(&mut PersistedState) -> Result<R, String>,
    {
        let _persist_guard = self.persist_lock.lock().unwrap_or_else(|e| e.into_inner());
        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        let mut candidate = guard.clone();
        let result = f(&mut candidate)?;
        write_state(&self.storage_path, &candidate)
            .map_err(|_| "STATE_WRITE_FAILED".to_string())?;
        *guard = candidate;
        self.revision.fetch_add(1, Ordering::Release);
        Ok(result)
    }

    pub fn runtime<F, R>(&self, f: F) -> R
    where
        F: FnOnce(&mut RuntimeState) -> R,
    {
        let mut guard = self
            .runtime
            .lock()
            .unwrap_or_else(|error| error.into_inner());
        f(&mut guard)
    }

    fn persist(&self) -> anyhow::Result<()> {
        let _persist_guard = self.persist_lock.lock().unwrap_or_else(|e| e.into_inner());
        // Preserve the legacy short read-lock lifetime while the separate persist
        // lock serializes durable writes. Transactions deliberately hold both.
        let json = {
            let guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
            serde_json::to_vec(&*guard)?
        };
        write_state_bytes(&self.storage_path, &json)
    }
}

fn write_state(storage_path: &Path, state: &PersistedState) -> anyhow::Result<()> {
    write_state_bytes(storage_path, &serde_json::to_vec(state)?)
}

fn write_state_bytes(storage_path: &Path, json: &[u8]) -> anyhow::Result<()> {
    if let Some(parent) = storage_path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let temp_path = storage_path.with_extension("json.tmp");
    let mut temp = std::fs::OpenOptions::new()
        .create(true)
        .truncate(true)
        .write(true)
        .open(&temp_path)?;
    temp.write_all(json)?;
    temp.sync_all()?;
    drop(temp);
    if let Err(error) = replace_file(&temp_path, storage_path) {
        let _ = std::fs::remove_file(&temp_path);
        return Err(error.into());
    }
    Ok(())
}

fn backup_corrupted_state(path: &Path) -> anyhow::Result<PathBuf> {
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis();
    let backup = path.with_file_name(format!("subscriptions.corrupt-{stamp}.json"));
    std::fs::copy(path, &backup)?;
    Ok(backup)
}

#[cfg(windows)]
fn replace_file(source: &Path, target: &Path) -> std::io::Result<()> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Storage::FileSystem::{
        MoveFileExW, MOVEFILE_REPLACE_EXISTING, MOVEFILE_WRITE_THROUGH,
    };

    let source: Vec<u16> = source.as_os_str().encode_wide().chain(Some(0)).collect();
    let target: Vec<u16> = target.as_os_str().encode_wide().chain(Some(0)).collect();
    let result = unsafe {
        MoveFileExW(
            source.as_ptr(),
            target.as_ptr(),
            MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH,
        )
    };
    if result == 0 {
        Err(std::io::Error::last_os_error())
    } else {
        Ok(())
    }
}

#[cfg(not(windows))]
fn replace_file(source: &Path, target: &Path) -> std::io::Result<()> {
    std::fs::rename(source, target)
}

fn storage_path() -> anyhow::Result<PathBuf> {
    if let Some(dir) = std::env::var_os("NIMBO_DATA_DIR") {
        return Ok(PathBuf::from(dir).join(STORAGE_FILE));
    }
    let base = dirs::data_dir().ok_or_else(|| anyhow::anyhow!("APPDATA not available"))?;
    Ok(base.join("Nimbo").join(STORAGE_FILE))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loading_removes_only_empty_internal_sync_placeholders() {
        let path = std::env::temp_dir().join(format!(
            "nimbo-sync-placeholder-{}.json",
            uuid::Uuid::new_v4()
        ));
        let placeholder = Subscription {
            url: " MiHoMo://child ".into(),
            name: Some("Provider · Mihomo".into()),
            parser_revision: 0,
            meta: Default::default(),
            servers: vec![],
            info: None,
            fetched_at: 0,
        };
        let mut snapshot = PersistedState::default();
        let source = "proxies: [{name: Direct, type: direct}]\n";
        snapshot.core_profiles.profiles.push(
            nimbo_mihomo::FullProfile::new(
                "Local YAML".into(),
                nimbo_mihomo::ProfileKind::MihomoYaml,
                source.into(),
            )
            .unwrap(),
        );
        let full_before = serde_json::to_value(&snapshot.core_profiles).unwrap();
        let ordinary = Subscription {
            url: "https://example.test/sub".into(),
            ..placeholder.clone()
        };
        let linked = Subscription {
            url: "mihomo://linked".into(),
            meta: nimbo_subscription::SubscriptionMeta {
                mihomo_profile_id: Some(snapshot.core_profiles.profiles[0].id.clone()),
                ..Default::default()
            },
            ..placeholder.clone()
        };
        let initialized = Subscription {
            url: "mihomo://initialized".into(),
            fetched_at: 1,
            ..placeholder.clone()
        };
        snapshot.subscriptions = vec![ordinary, placeholder.clone(), linked, initialized];
        snapshot.active_subscription_url = Some(placeholder.url.clone());
        snapshot.auto_subscription_url = Some("https://example.test/sub".into());
        std::fs::write(&path, serde_json::to_vec(&snapshot).unwrap()).unwrap();
        let loaded = AppState::load_from_path(path.clone()).unwrap().snapshot();
        assert_eq!(loaded.subscriptions.len(), 3);
        assert!(loaded.active_subscription_url.is_none());
        assert_eq!(
            loaded.auto_subscription_url.as_deref(),
            Some("https://example.test/sub")
        );
        assert_eq!(
            serde_json::to_value(&loaded.core_profiles).unwrap(),
            full_before
        );
        let saved: PersistedState = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        assert_eq!(saved.subscriptions.len(), 3);
        assert_eq!(
            AppState::load_from_path(path.clone())
                .unwrap()
                .snapshot()
                .subscriptions
                .len(),
            3
        );
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn on_demand_pause_is_durable_and_stale_connect_cannot_resume_it() {
        let path =
            std::env::temp_dir().join(format!("nimbo-on-demand-{}.json", uuid::Uuid::new_v4()));
        let state = AppState::load_from_path(path.clone()).unwrap();
        state
            .transaction(|s| {
                s.on_demand.settings.enabled = true;
                s.on_demand.settings.trusted_ssids = vec!["Home".into()];
                s.active_server_id = Some("server".into());
                s.session_core_preference = Some(nimbo_mihomo::selection::CorePreference::Xray);
                Ok(())
            })
            .unwrap();
        crate::on_demand::manual_pause(&state).unwrap();
        let stale = crate::commands::CONNECTION_INTENT
            .load(std::sync::atomic::Ordering::SeqCst)
            .wrapping_sub(1);
        crate::on_demand::manual_connected(&state, stale).unwrap();
        let reloaded = AppState::load_from_path(path.clone()).unwrap();
        assert!(reloaded.read(|s| s.on_demand.paused));
        assert!(reloaded.read(|s| s.on_demand.settings.enabled));
        assert_eq!(
            reloaded.read(|s| s.on_demand.settings.trusted_ssids.clone()),
            ["Home"]
        );
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn on_demand_pause_write_failure_is_reported_without_fake_persistence() {
        let path = std::env::temp_dir().join(format!(
            "nimbo-on-demand-failure-{}.json",
            uuid::Uuid::new_v4()
        ));
        let state = AppState::load_from_path(path.clone()).unwrap();
        state
            .transaction(|s| {
                s.on_demand.settings.enabled = true;
                Ok(())
            })
            .unwrap();
        let blocked = path.with_extension("json.tmp");
        std::fs::create_dir(&blocked).unwrap();
        assert!(crate::on_demand::manual_pause(&state).is_err());
        assert!(!state.read(|s| s.on_demand.paused));
        std::fs::remove_dir(blocked).unwrap();
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn core_profiles_migrate_and_roundtrip_without_flattening() {
        let path =
            std::env::temp_dir().join(format!("nimbo-mihomo-state-{}.json", uuid::Uuid::new_v4()));
        std::fs::write(
            &path,
            br#"{"subscriptions":[],"preferences":{"theme_mode":"dark"}}"#,
        )
        .unwrap();
        let state = AppState::load_from_path(path.clone()).unwrap();
        assert!(state.snapshot().core_profiles.preferred_core.is_none());
        let source = "\u{feff}# exact\r\nproxy-providers: {}\r\nproxy-groups: []\r\n";
        let profile = nimbo_mihomo::FullProfile::new(
            "Profile".into(),
            nimbo_mihomo::ProfileKind::MihomoYaml,
            source.into(),
        )
        .unwrap();
        let id = profile.id.clone();
        state
            .transaction(|s| {
                s.core_profiles.profiles.push(profile);
                s.core_profiles.preferred_core = Some(nimbo_mihomo::CoreKind::Mihomo);
                Ok(())
            })
            .unwrap();
        state
            .transaction(|s| {
                s.core_profiles
                    .profile_mut(&id)
                    .unwrap()
                    .selections
                    .insert("Main / 日本".into(), "DIRECT".into());
                Ok(())
            })
            .unwrap();
        let reloaded = AppState::load_from_path(path.clone()).unwrap().snapshot();
        let saved = reloaded.core_profiles.profile(&id).unwrap();
        assert_eq!(saved.original_text, source);
        saved.verify().unwrap();
        assert_eq!(saved.selections["Main / 日本"], "DIRECT");
        assert!(reloaded.subscriptions.is_empty());
        std::fs::remove_file(path).unwrap();
    }
    #[test]
    fn core_transaction_io_failure_does_not_acknowledge_memory_change() {
        let path = std::env::temp_dir().join(format!(
            "nimbo-mihomo-transaction-{}.json",
            uuid::Uuid::new_v4()
        ));
        let state = AppState::load_from_path(path.clone()).unwrap();
        let temporary = path.with_extension("json.tmp");
        std::fs::create_dir(&temporary).unwrap();
        let result = state.transaction(|s| {
            s.core_profiles.preferred_core = Some(nimbo_mihomo::CoreKind::Mihomo);
            Ok(())
        });
        assert!(result.is_err());
        assert!(state.snapshot().core_profiles.preferred_core.is_none());
        std::fs::remove_dir(temporary).unwrap();
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn nimbo_is_default_only_for_unset_latency_preferences() {
        for input in [
            serde_json::json!({}),
            serde_json::json!({"latency_protocol":null}),
            serde_json::json!({"latency_protocol":""}),
        ] {
            let preferences: AppPreferences = serde_json::from_value(input).unwrap();
            assert_eq!(preferences.latency_protocol, "nimbo");
        }
        for mode in ["tcp_connect", "icmp", "http_head", "http_get", "nimbo"] {
            let preferences: AppPreferences =
                serde_json::from_value(serde_json::json!({"latency_protocol":mode})).unwrap();
            assert_eq!(preferences.latency_protocol, mode);
            let roundtrip: AppPreferences =
                serde_json::from_value(serde_json::to_value(preferences).unwrap()).unwrap();
            assert_eq!(roundtrip.latency_protocol, mode);
        }
        assert_eq!(
            PersistedState::default().preferences.latency_protocol,
            "nimbo"
        );
    }

    #[test]
    fn missing_update_channel_defaults_to_beta() {
        let preferences: AppPreferences = serde_json::from_value(serde_json::json!({})).unwrap();
        assert_eq!(preferences.update_channel, UpdateChannel::Beta);
    }

    #[test]
    fn beta_update_channel_round_trips() {
        let preferences = AppPreferences {
            update_channel: UpdateChannel::Beta,
            ..AppPreferences::default()
        };
        let json = serde_json::to_value(&preferences).unwrap();
        assert_eq!(json["update_channel"], "beta");
        let restored: AppPreferences = serde_json::from_value(json).unwrap();
        assert_eq!(restored.update_channel, UpdateChannel::Beta);
    }

    #[test]
    fn beta_upgrade_preserves_explicit_stable_channel() {
        let preferences: AppPreferences =
            serde_json::from_value(serde_json::json!({"update_channel": "stable"})).unwrap();
        assert_eq!(preferences.update_channel, UpdateChannel::Stable);
        assert_eq!(UpdateChannel::default(), UpdateChannel::Beta);
    }

    #[test]
    fn update_wifi_only_defaults_to_false_and_round_trips() {
        let preferences: AppPreferences = serde_json::from_value(serde_json::json!({})).unwrap();
        assert!(!preferences.update_wifi_only);

        let preferences = AppPreferences {
            update_wifi_only: true,
            ..AppPreferences::default()
        };
        let restored: AppPreferences =
            serde_json::from_value(serde_json::to_value(preferences).unwrap()).unwrap();
        assert!(restored.update_wifi_only);
    }

    #[test]
    fn legacy_subscription_defaults_parser_revision_to_zero() {
        let state: PersistedState = serde_json::from_value(serde_json::json!({
            "subscriptions": [{
                "url": "https://example.com/subscription",
                "name": null,
                "meta": {},
                "servers": [],
                "info": null,
                "fetched_at": 0
            }]
        }))
        .unwrap();

        assert_eq!(state.subscriptions[0].parser_revision, 0);
    }

    #[test]
    fn corrupted_state_is_backed_up_and_replaced_with_valid_json() {
        let dir = std::env::temp_dir().join(format!("nimbo-state-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join(STORAGE_FILE);
        std::fs::write(&path, b"{ definitely not json").unwrap();

        let state = AppState::load_from_path(path.clone()).unwrap();
        assert!(state.snapshot().subscriptions.is_empty());
        let saved: PersistedState = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        assert!(saved.subscriptions.is_empty());
        assert!(std::fs::read_dir(&dir)
            .unwrap()
            .filter_map(Result::ok)
            .any(|entry| entry
                .file_name()
                .to_string_lossy()
                .starts_with("subscriptions.corrupt-")));
        assert!(!path.with_extension("json.tmp").exists());

        std::fs::remove_dir_all(dir).unwrap();
    }
}
