#![cfg_attr(not(target_os = "windows"), allow(dead_code, unused_imports))]

use std::collections::{HashMap, HashSet, VecDeque};
use std::fs::{File, OpenOptions};
use std::hash::{Hash, Hasher};
use std::io::Cursor;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, TcpStream, ToSocketAddrs};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::Duration;

#[allow(unused_imports)]
use crate::platform::{AppHandle, Manager, State};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use tokio::process::Command as TokioCommand;

use nimbo_device::{device_info, reset_cache, DeviceInfo};
use nimbo_ipc::PROTOCOL_VERSION;
use nimbo_subscription::{
    build_subscription, extract_mirrors_from_url, extract_xray_templates_from_value,
    fetch_subscription_with_mirrors, happ_compatible_user_agent, merge_mirrors, parse_aggregate,
    parse_subscription_userinfo, server_connection_key, FetchOptions, Fetched, NaiveTransport,
    Server, Subscription, SubscriptionFormat, TlsFragmentConfig,
    CURRENT_SUBSCRIPTION_PARSER_REVISION, HAPP_COMPAT_DEVICE_MODEL, HAPP_COMPAT_DEVICE_OS,
    HAPP_COMPAT_OS_VERSION, USER_AGENT,
};
use nimbo_xray_config::{
    AppRoutingMode as XrayAppRoutingMode, AppRoutingRule as XrayAppRoutingRule, ConfigBuilder,
    ProxyPorts, RoutingProfileRules as XrayRoutingProfileRules,
};

use crate::state::{
    AppPreferences, AppProxyMode, AppProxyRule, AppState, ConnectionMode, PersistedState,
    RoutingProfile, SystemProxySnapshot, TrafficRuntimeSample, TrafficTotals, TunRuntimeSnapshot,
};

#[cfg(not(target_os = "linux"))]
const TUN_INTERFACE_NAME: &str = "wintun";
/// На Linux интерфейс создаёт ядро, и имя должно быть валидным для netlink.
#[cfg(target_os = "linux")]
const TUN_INTERFACE_NAME: &str = "nimbo0";
const TUN_ADDRESS: &str = "198.18.0.1";
const TUN_GATEWAY_CIDR: &str = "198.18.0.1/24";
const TUN_IPV6_GATEWAY_CIDR: &str = "fdfe:dcba:9876::1/64";
const TUN_DNS_PRIMARY: &str = "1.1.1.1";
const TUN_DNS_SECONDARY: &str = "8.8.8.8";
const DEFAULT_XRAY_TEMPLATE_KEY: &str = "default";
const XRAY_PROXY_TAG: &str = "proxy";
const REMNAWAVE_BASE_URL_ENV: &str = "REMNAWAVE_BASE_URL";
const REMNAWAVE_API_TOKEN_ENV: &str = "REMNAWAVE_API_TOKEN";
const REMNAWAVE_API_KEY_ENV: &str = "REMNAWAVE_API_KEY";
const REMNAWAVE_PROFILE_UUIDS_ENV: &str = "REMNAWAVE_CONFIG_PROFILE_UUIDS";
const NIMBO_REMNAWAVE_ENV_ENV: &str = "NIMBO_REMNAWAVE_ENV";
const CONFLICT_STOP_ATTEMPTS: usize = 6;
const CONFLICT_STOP_INITIAL_SETTLE_MS: u64 = 900;
const CONFLICT_STOP_RETRY_SETTLE_MS: u64 = 650;
const SUBSCRIPTION_LOGO_CACHE_BYTES: usize = 4 * 1024 * 1024;
const SUBSCRIPTION_LOGO_CACHE_DIR: &str = "subscription-logos";
const MAX_RUNTIME_LOG_BYTES: u64 = 5 * 1024 * 1024;
static RESUME_RECONNECT_IN_FLIGHT: AtomicBool = AtomicBool::new(false);
pub static CONNECTION_INTENT: AtomicU64 = AtomicU64::new(0);
static LAST_WAKE_RECOVERY: AtomicU64 = AtomicU64::new(0);
static PING_INTENT: AtomicU64 = AtomicU64::new(0);
static PING_CANCEL: std::sync::LazyLock<tokio::sync::watch::Sender<u64>> =
    std::sync::LazyLock::new(|| tokio::sync::watch::channel(0).0);

async fn ping_cancelled(intent: u64) {
    let mut cancelled = PING_CANCEL.subscribe();
    loop {
        if PING_INTENT.load(Ordering::SeqCst) != intent {
            return;
        }
        if cancelled.changed().await.is_err() {
            return;
        }
    }
}
static XRAY_RESOLUTION: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
static SIDECAR_RESOLUTION: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
pub static CONNECTION_OPERATION: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
static XRAY_STATS_QUERY_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppStatus {
    pub state: ConnectionState,
    pub connected_at: Option<u64>,
    pub active_server_id: Option<String>,
    pub active_subscription_url: Option<String>,
    pub auto_subscription_url: Option<String>,
    pub subscription_count: usize,
    pub server_count: usize,
    pub service_protocol: u32,
    pub connection_mode: ConnectionMode,
    pub socks_port: u16,
    pub http_port: u16,
    pub socks_username: String,
    pub socks_password: String,
    pub require_socks_auth: bool,
    pub block_socks_udp: bool,
    pub server_pings: HashMap<String, u64>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ConnectionState {
    Disconnected,
    Connecting,
    Connected,
    ServiceUnavailable,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InstalledApp {
    pub name: String,
    pub executable_path: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ConflictingProcess {
    pub name: String,
    pub process_name: String,
    pub pid: u32,
    pub path: Option<String>,
    #[serde(default)]
    pub pids: Vec<u32>,
}

#[derive(Debug, Clone, Serialize)]
pub struct SubscriptionHeader {
    pub name: String,
    pub value: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct SubscriptionHeaderMetadata {
    pub url: String,
    pub status: u16,
    pub subscription_userinfo: Option<String>,
    pub upload: Option<u64>,
    pub download: Option<u64>,
    pub total: Option<u64>,
    pub expire: Option<i64>,
    pub profile_title: Option<String>,
    pub support_url: Option<String>,
    pub profile_update_interval: Option<String>,
    pub profile_update_interval_seconds: Option<u64>,
    pub announce: Option<String>,
    pub announce_headers: Vec<SubscriptionHeader>,
    pub headers: Vec<SubscriptionHeader>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct SubscriptionSettingsPatch {
    pub name: Option<String>,
    pub show_on_home: Option<bool>,
    pub update_interval_minutes: Option<u32>,
}

#[derive(Debug, Clone, Serialize)]
pub struct SubscriptionMigrationResult {
    pub attempted: usize,
    pub migrated: usize,
    pub failed: usize,
    pub deferred: bool,
    pub completed: bool,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ProxySettingsPatch {
    pub socks_username: Option<String>,
    pub socks_password: Option<String>,
    pub require_socks_auth: Option<bool>,
    pub block_socks_udp: Option<bool>,
}

#[derive(Debug, Clone, Serialize)]
pub struct TunInstallStatus {
    pub installed: bool,
    pub can_install: bool,
    pub needs_admin_restart: bool,
    pub tun2socks_path: Option<String>,
    pub wintun_path: Option<String>,
    pub missing: Vec<String>,
    pub message: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct ServerPing {
    pub server_id: String,
    pub latency_ms: Option<u64>,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct SessionTraffic {
    pub upload: u64,
    pub download: u64,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct MemoryUsage {
    /// Total resident memory of the Nimbo app + xray + tun2socks, in bytes.
    pub bytes: u64,
}

#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ActiveConnectionRoute {
    Proxy,
    Direct,
    Block,
    Unknown,
}

#[derive(Debug, Clone, Serialize)]
pub struct ActiveConnection {
    pub id: String,
    pub protocol: String,
    pub state: String,
    pub source: String,
    pub destination: String,
    pub remote_address: String,
    pub remote_port: u16,
    pub process: String,
    pub process_path: Option<String>,
    pub pid: u32,
    pub route: ActiveConnectionRoute,
    pub rule: String,
    pub server_id: Option<String>,
    pub server_name: Option<String>,
    pub server_protocol: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ProtectedLaunchResult {
    pub executable_path: String,
    pub process_id: u32,
    pub rule_added: bool,
}

pub async fn run_through_nimbo(
    app: AppHandle,
    state: &AppState,
    executable_path: String,
    args: Option<Vec<String>>,
) -> Result<ProtectedLaunchResult, String> {
    #[cfg(not(windows))]
    {
        let _ = (app, state, executable_path, args);
        Err("Запуск через Nimbo сейчас доступен только на Windows.".into())
    }

    #[cfg(windows)]
    {
        let path = PathBuf::from(executable_path.trim());
        let canonical = path
            .canonicalize()
            .map_err(|e| format!("Не удалось открыть программу: {e}"))?;
        if !canonical.is_file()
            || !canonical
                .extension()
                .and_then(|value| value.to_str())
                .is_some_and(|value| value.eq_ignore_ascii_case("exe"))
        {
            return Err("Выберите существующий EXE-файл.".into());
        }

        let snapshot = state.snapshot();
        if !snapshot.connected {
            return Err("Сначала подключите Nimbo, затем повторите запуск.".into());
        }
        if !snapshot.connection_mode.uses_tun() {
            return Err(
                "Для гарантированного запуска программы через Nimbo включите режим TUN или TUN + Proxy."
                    .into(),
            );
        }
        snapshot
            .active_server_id
            .as_ref()
            .ok_or_else(|| "Активный сервер не найден.".to_string())?;
        let canonical_text = canonical.to_string_lossy().to_string();
        let canonical_key = canonical_app_rule_key(&canonical_text);
        let mut rule_added = false;
        state
            .mutate(|persisted| {
                if let Some(rule) = persisted
                    .app_proxy_rules
                    .iter_mut()
                    .find(|rule| canonical_app_rule_key(&rule.executable_path) == canonical_key)
                {
                    rule.executable_path = canonical_text.clone();
                    rule.mode = AppProxyMode::Proxy;
                    rule.enabled = true;
                } else {
                    persisted.app_proxy_rules.push(AppProxyRule {
                        id: format!("protected-{}", uuid::Uuid::new_v4().simple()),
                        name: executable_name(&canonical_text),
                        executable_path: canonical_text.clone(),
                        mode: AppProxyMode::Proxy,
                        enabled: true,
                    });
                    rule_added = true;
                }
            })
            .map_err(|e| format!("Не удалось сохранить правило приложения: {e}"))?;

        // Rebuild the live config before the process starts. This closes the leak
        // window where an app could make its first connection before its rule exists.
        reapply_runtime_config(app, state).await?;
        let child = Command::new(&canonical)
            .args(args.unwrap_or_default())
            .spawn()
            .map_err(|e| format!("Программа не запустилась: {e}"))?;
        Ok(ProtectedLaunchResult {
            executable_path: canonical_text,
            process_id: child.id(),
            rule_added,
        })
    }
}

pub fn get_run_through_nimbo_context_menu_enabled() -> Result<bool, String> {
    #[cfg(not(windows))]
    return Ok(false);

    #[cfg(windows)]
    {
        use winreg::enums::{HKEY_CURRENT_USER, KEY_READ};
        use winreg::RegKey;
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        Ok(hkcu
            .open_subkey_with_flags(r"Software\Classes\exefile\shell\NimboRun", KEY_READ)
            .is_ok())
    }
}

pub fn set_run_through_nimbo_context_menu(enabled: bool) -> Result<bool, String> {
    #[cfg(not(windows))]
    {
        if enabled {
            return Err("Интеграция проводника доступна только на Windows.".into());
        }
        Ok(false)
    }

    #[cfg(windows)]
    {
        use winreg::enums::HKEY_CURRENT_USER;
        use winreg::RegKey;
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        let root = hkcu
            .open_subkey_with_flags(
                r"Software\Classes\exefile\shell",
                winreg::enums::KEY_ALL_ACCESS,
            )
            .or_else(|_| {
                hkcu.create_subkey(r"Software\Classes\exefile\shell")
                    .map(|pair| pair.0)
            })
            .map_err(|e| format!("Не удалось открыть интеграцию проводника: {e}"))?;
        if !enabled {
            match root.delete_subkey_all("NimboRun") {
                Ok(()) => return Ok(false),
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(false),
                Err(error) => return Err(format!("Не удалось убрать пункт проводника: {error}")),
            }
        }

        let exe = std::env::current_exe()
            .map_err(|e| format!("Не удалось определить путь Nimbo: {e}"))?;
        let exe_text = exe.to_string_lossy();
        let (menu, _) = root
            .create_subkey("NimboRun")
            .map_err(|e| format!("Не удалось создать пункт проводника: {e}"))?;
        menu.set_value("", &"Запустить через Nimbo")
            .map_err(|e| format!("Не удалось записать название пункта: {e}"))?;
        menu.set_value("Icon", &exe_text.as_ref())
            .map_err(|e| format!("Не удалось записать иконку пункта: {e}"))?;
        let (command, _) = menu
            .create_subkey("command")
            .map_err(|e| format!("Не удалось создать команду проводника: {e}"))?;
        command
            .set_value("", &format!("\"{}\" --run-through \"%1\"", exe.display()))
            .map_err(|e| format!("Не удалось записать команду проводника: {e}"))?;
        Ok(true)
    }
}

pub fn builtin_routing_profiles() -> Vec<RoutingProfile> {
    vec![
        RoutingProfile {
            id: "global".into(),
            name: "Глобальный".into(),
            description: "Весь трафик через VPN".into(),
            builtin: true,
            domain_strategy: "AsIs".into(),
            rule_order: "block-proxy-direct".into(),
            global_proxy: true,
            bypass_local_ip: true,
            fake_dns: false,
            remote_dns_ip: "1.1.1.1".into(),
            local_dns_ip: "8.8.8.8".into(),
            remote_dns_url: "https://1.1.1.1/dns-query".into(),
            direct_domains: vec![],
            direct_ips: vec![],
            proxy_domains: vec![],
            proxy_ips: vec![],
            block_domains: vec!["geosite:category-ads".into()],
            block_ips: vec![],
            source_url: None,
            update_interval_hours: 24,
            last_updated_at: None,
        },
        RoutingProfile {
            id: "bypass_lan".into(),
            name: "Обход LAN".into(),
            description: "Локальные адреса напрямую".into(),
            builtin: true,
            domain_strategy: "AsIs".into(),
            rule_order: "block-proxy-direct".into(),
            global_proxy: true,
            bypass_local_ip: true,
            fake_dns: false,
            remote_dns_ip: "1.1.1.1".into(),
            local_dns_ip: "8.8.8.8".into(),
            remote_dns_url: "https://1.1.1.1/dns-query".into(),
            direct_domains: vec![],
            direct_ips: vec![
                "10.0.0.0/8".into(),
                "172.16.0.0/12".into(),
                "192.168.0.0/16".into(),
                "127.0.0.0/8".into(),
                "fc00::/7".into(),
                "fe80::/10".into(),
                "::1/128".into(),
            ],
            proxy_domains: vec![],
            proxy_ips: vec![],
            block_domains: vec!["geosite:category-ads".into()],
            block_ips: vec![],
            source_url: None,
            update_interval_hours: 24,
            last_updated_at: None,
        },
        RoutingProfile {
            id: "china_direct".into(),
            name: "Китай".into(),
            description: "Китайские сайты напрямую".into(),
            builtin: true,
            domain_strategy: "IPIfNonMatch".into(),
            rule_order: "block-proxy-direct".into(),
            global_proxy: true,
            bypass_local_ip: true,
            fake_dns: false,
            remote_dns_ip: "1.1.1.1".into(),
            local_dns_ip: "223.5.5.5".into(),
            remote_dns_url: "https://1.1.1.1/dns-query".into(),
            direct_domains: vec![
                "geosite:cn".into(),
                "geosite:apple-cn".into(),
                "geosite:google-cn".into(),
                "geosite:microsoft@cn".into(),
            ],
            direct_ips: vec![
                "geoip:cn".into(),
                "geoip:private".into(),
                "223.5.5.5/32".into(),
                "119.29.29.29/32".into(),
            ],
            proxy_domains: vec![],
            proxy_ips: vec![],
            block_domains: vec!["geosite:category-ads-all".into()],
            block_ips: vec![],
            source_url: None,
            update_interval_hours: 24,
            last_updated_at: None,
        },
        RoutingProfile {
            id: "russia_direct".into(),
            name: "Россия".into(),
            description: "Российские ресурсы напрямую".into(),
            builtin: true,
            domain_strategy: "IPIfNonMatch".into(),
            rule_order: "block-proxy-direct".into(),
            global_proxy: true,
            bypass_local_ip: true,
            fake_dns: false,
            remote_dns_ip: "1.1.1.1".into(),
            local_dns_ip: "77.88.8.8".into(),
            remote_dns_url: "https://1.1.1.1/dns-query".into(),
            direct_domains: vec![
                "domain:ru".into(),
                "domain:su".into(),
                "domain:yandex.ru".into(),
                "domain:mail.ru".into(),
                "domain:vk.com".into(),
                "domain:vk.ru".into(),
                "domain:ok.ru".into(),
                "domain:sberbank.ru".into(),
                "domain:gosuslugi.ru".into(),
                "domain:tinkoff.ru".into(),
                "domain:rt.com".into(),
                "domain:wildberries.ru".into(),
                "domain:ozon.ru".into(),
                "domain:avito.ru".into(),
                "domain:hh.ru".into(),
                "domain:2gis.ru".into(),
                "domain:rutube.ru".into(),
                "domain:dzen.ru".into(),
                "domain:kinopoisk.ru".into(),
                "domain:ivi.ru".into(),
                "domain:kion.ru".into(),
                "domain:wink.ru".into(),
                "domain:rbc.ru".into(),
                "domain:lenta.ru".into(),
                "domain:tass.ru".into(),
                "domain:ria.ru".into(),
                "domain:1tv.ru".into(),
                "domain:vesti.ru".into(),
                "domain:meduza.io".into(),
                "domain:tinkoff.com".into(),
            ],
            direct_ips: vec!["geoip:ru".into(), "geoip:private".into()],
            proxy_domains: vec![],
            proxy_ips: vec![],
            block_domains: vec!["geosite:category-ads-all".into()],
            block_ips: vec![],
            source_url: None,
            update_interval_hours: 24,
            last_updated_at: None,
        },
        RoutingProfile {
            id: "roscomvpn".into(),
            name: "RoscomVPN".into(),
            description: "Заблокированные в РФ ресурсы — через VPN, остальное напрямую".into(),
            builtin: true,
            domain_strategy: "IPIfNonMatch".into(),
            rule_order: "block-direct-proxy".into(),
            global_proxy: false,
            bypass_local_ip: true,
            fake_dns: false,
            remote_dns_ip: "1.1.1.1".into(),
            local_dns_ip: "77.88.8.8".into(),
            remote_dns_url: "https://1.1.1.1/dns-query".into(),
            direct_domains: vec!["domain:ru".into(), "geoip:ru".into()],
            direct_ips: vec!["geoip:ru".into(), "geoip:private".into()],
            proxy_domains: vec![
                "domain:openai.com".into(),
                "domain:chatgpt.com".into(),
                "domain:anthropic.com".into(),
                "domain:claude.ai".into(),
                "domain:notion.so".into(),
                "domain:linkedin.com".into(),
                "domain:tradingview.com".into(),
                "domain:patreon.com".into(),
                "domain:onlyfans.com".into(),
                "domain:medium.com".into(),
                "domain:soundcloud.com".into(),
                "domain:spotify.com".into(),
                "domain:bbc.com".into(),
                "domain:dw.com".into(),
                "domain:bandcamp.com".into(),
                "domain:itch.io".into(),
                "domain:speedtest.net".into(),
                "domain:fast.com".into(),
                "domain:figma.com".into(),
                "domain:behance.net".into(),
                "domain:dribbble.com".into(),
                "domain:proton.me".into(),
                "domain:protonmail.com".into(),
                "domain:tutanota.com".into(),
                "domain:cloudflare.com".into(),
                "domain:cloudflareclient.com".into(),
            ],
            proxy_ips: vec![],
            block_domains: vec!["geosite:category-ads-all".into()],
            block_ips: vec![],
            source_url: Some(
                "https://raw.githubusercontent.com/hydraponique/roscomvpn-routing/main/profile.json"
                    .into(),
            ),
            update_interval_hours: 24,
            last_updated_at: None,
        },
    ]
}

fn ensure_routing_profiles(snapshot: &mut PersistedState) {
    let deleted: HashSet<String> = snapshot.deleted_builtin_profiles.iter().cloned().collect();
    if snapshot.routing_profiles.is_empty() {
        snapshot.routing_profiles = builtin_routing_profiles()
            .into_iter()
            .filter(|profile| !deleted.contains(&profile.id))
            .collect();
        return;
    }
    for builtin in builtin_routing_profiles() {
        if deleted.contains(&builtin.id) {
            continue;
        }
        if let Some(existing) = snapshot
            .routing_profiles
            .iter_mut()
            .find(|profile| profile.id == builtin.id && profile.builtin)
        {
            if existing.name == "RosKomVPN" {
                existing.name = builtin.name.clone();
            }
            if existing.id == "roscomvpn" {
                existing.source_url = builtin.source_url.clone();
            }
        } else {
            snapshot.routing_profiles.push(builtin);
        }
    }
}

fn count_rules(profile: &RoutingProfile) -> u32 {
    (profile.direct_domains.len()
        + profile.direct_ips.len()
        + profile.proxy_domains.len()
        + profile.proxy_ips.len()
        + profile.block_domains.len()
        + profile.block_ips.len()) as u32
}

#[derive(Debug, Clone, Serialize)]
pub struct TrafficStats {
    pub session_available: bool,
    pub route_traffic: Option<nimbo_xray_config::telemetry::RouteTraffic>,
    pub tcp_connections: Option<u64>,
    pub udp_connections: Option<u64>,
    pub ad_blocking_active: bool,
    pub session_upload: u64,
    pub session_download: u64,
    pub upload_speed: f64,
    pub download_speed: f64,
    pub speed_available: bool,
    pub all_time_upload: u64,
    pub all_time_download: u64,
    pub monthly_upload: u64,
    pub monthly_download: u64,
    pub monthly_period: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct TunnelLogEntry {
    pub source: String,
    pub level: String,
    pub timestamp: Option<String>,
    pub message: String,
}

pub fn get_device_info() -> DeviceInfo {
    device_info()
}

pub fn reset_device_id() -> Result<DeviceInfo, String> {
    reset_cache().map_err(|e| format!("Не удалось сбросить кеш HWID: {e}"))?;
    // нельзя пересоздать OnceLock, так что новый HWID применится после рестарта приложения
    Ok(device_info())
}

pub fn read_clipboard_text() -> Result<String, String> {
    let mut clipboard =
        arboard::Clipboard::new().map_err(|e| format!("Не удалось открыть буфер обмена: {e}"))?;
    clipboard
        .get_text()
        .map_err(|e| format!("В буфере нет текста или он недоступен: {e}"))
}

pub fn write_clipboard_text(text: String) -> Result<(), String> {
    let mut clipboard =
        arboard::Clipboard::new().map_err(|e| format!("Не удалось открыть буфер обмена: {e}"))?;
    clipboard
        .set_text(text)
        .map_err(|e| format!("Не удалось записать текст в буфер: {e}"))
}

pub fn app_ready(app: AppHandle) {
    let state = app.state();
    let preferences = state.snapshot().preferences;
    if !preferences.start_minimized {
        app.show_main_window();
    }
}

pub fn get_status(state: &AppState) -> AppStatus {
    let snapshot = state.snapshot();
    let server_count: usize = snapshot.subscriptions.iter().map(|s| s.servers.len()).sum();
    let mihomo_port = state.runtime(|r| {
        r.mihomo
            .as_mut()
            .and_then(|m| {
                if m.is_running() {
                    nimbo_mihomo::wire::loopback_address(&m.info.mixed_address).ok()
                } else {
                    None
                }
            })
            .map(|a| a.port())
    });
    AppStatus {
        state: if snapshot.connected {
            ConnectionState::Connected
        } else {
            ConnectionState::Disconnected
        },
        connected_at: snapshot.connected_at,
        active_server_id: snapshot.active_server_id,
        active_subscription_url: snapshot.active_subscription_url,
        auto_subscription_url: snapshot.auto_subscription_url,
        subscription_count: snapshot.subscriptions.len(),
        server_count,
        service_protocol: PROTOCOL_VERSION,
        connection_mode: snapshot.connection_mode,
        socks_port: mihomo_port.unwrap_or(ProxyPorts::default().socks),
        http_port: mihomo_port.unwrap_or(ProxyPorts::default().http),
        socks_username: if mihomo_port.is_some() {
            String::new()
        } else {
            snapshot.socks_username
        },
        socks_password: if mihomo_port.is_some() {
            String::new()
        } else {
            snapshot.socks_password
        },
        require_socks_auth: mihomo_port.is_none() && snapshot.require_socks_auth,
        block_socks_udp: mihomo_port.is_some() || snapshot.block_socks_udp,
        server_pings: snapshot.server_pings,
    }
}

pub fn get_preferences(state: &AppState) -> AppPreferences {
    let mut preferences = state.snapshot().preferences;
    if preferences.ui_style != "signal" {
        let _ = state.mutate(|s| s.preferences.ui_style = "signal".into());
        preferences.ui_style = "signal".into();
    }
    if let Ok(enabled) = is_launch_at_login_enabled() {
        if preferences.launch_at_login != enabled {
            let _ = state.mutate(|s| s.preferences.launch_at_login = enabled);
            preferences.launch_at_login = enabled;
        }
    }
    preferences
}

pub async fn set_preferences(
    app: AppHandle,
    state: &AppState,
    mut preferences: AppPreferences,
) -> Result<AppPreferences, String> {
    let _operation = CONNECTION_OPERATION.lock().await;
    if preferences.connection_kill_switch != state.snapshot().preferences.connection_kill_switch
        && state.runtime(|r| r.mihomo.is_some())
    {
        return Err("DISCONNECT_BEFORE_CORE_CHANGE".into());
    }
    preferences.accent_color = normalize_accent_color(&preferences.accent_color);
    preferences.ui_style = normalize_ui_style(&preferences.ui_style);
    preferences.interface_panel_brightness = preferences.interface_panel_brightness.clamp(60, 140);
    preferences.interface_transparency = preferences.interface_transparency.clamp(0, 80);
    preferences.interface_blur = preferences.interface_blur.clamp(0, 48);
    preferences.interface_rounding = preferences.interface_rounding.clamp(50, 180);
    preferences.latency_protocol = normalize_latency_protocol(&preferences.latency_protocol);
    preferences.latency_test_url = normalize_latency_test_url(&preferences.latency_test_url);
    preferences.latency_timeout_ms = normalize_latency_timeout_ms(preferences.latency_timeout_ms);
    preferences.latency_display_format =
        normalize_latency_display_format(&preferences.latency_display_format);
    preferences.app_routing_mode = normalize_app_routing_mode(&preferences.app_routing_mode);
    preferences.tunnel_mux_concurrency = preferences.tunnel_mux_concurrency.clamp(1, 1024);
    preferences.tunnel_xudp_concurrency = preferences.tunnel_xudp_concurrency.clamp(-1, 1024);
    preferences.tunnel_xudp_udp443 = normalize_xudp_udp443_mode(&preferences.tunnel_xudp_udp443);
    preferences.lan_tcp_idle_timeout_sec = preferences.lan_tcp_idle_timeout_sec.clamp(5, 3600);
    preferences.lan_max_tcp_connections = preferences.lan_max_tcp_connections.clamp(1, 100_000);
    preferences.lan_max_udp_connections = preferences.lan_max_udp_connections.clamp(1, 100_000);
    preferences.lan_preferred_ip_family =
        normalize_preferred_ip_family(&preferences.lan_preferred_ip_family);
    preferences.subscriptions_update_interval_hours = preferences
        .subscriptions_update_interval_hours
        .clamp(1, 168);
    preferences.subscriptions_expiration_threshold_days = preferences
        .subscriptions_expiration_threshold_days
        .clamp(1, 365);
    preferences.servers_sorting = normalize_server_sorting(&preferences.servers_sorting);
    preferences.servers_connect_button =
        normalize_connect_button_style(&preferences.servers_connect_button);
    preferences.home_view = if preferences.home_view.trim() == "map" {
        "map".into()
    } else {
        "button".into()
    };
    preferences.servers_ui_scale = preferences.servers_ui_scale.clamp(80, 125);
    set_launch_at_login(&app, preferences.launch_at_login)?;
    state
        .mutate(|s| {
            if !same_latency_settings(&s.preferences, &preferences) {
                cancel_pings();
                s.server_pings.clear();
            }
            s.preferences = preferences.clone();
        })
        .map_err(|e| format!("Не удалось сохранить настройки приложения: {e}"))?;
    app.refresh_tray()
        .map_err(|e| format!("Не удалось обновить меню трея: {e}"))?;
    app.apply_window_background();
    Ok(preferences)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct AppBackup {
    schema: String,
    app: String,
    exported_at: u64,
    state: PersistedState,
}

pub fn export_app_backup(state: &AppState) -> Result<String, String> {
    let mut snapshot = state.snapshot();
    snapshot.connected = false;
    snapshot.connected_at = None;
    snapshot.pending_system_proxy_snapshot = None;
    snapshot.pending_mihomo_kill_switch = false;
    snapshot.on_demand = crate::on_demand::Config::default();
    snapshot.pending_mihomo_proxy_port = None;
    snapshot.pending_tun_snapshot = None;
    let exported_at = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .unwrap_or_default();
    let backup = AppBackup {
        schema: "nimbo-backup-v1".into(),
        app: "Nimbo".into(),
        exported_at,
        state: snapshot,
    };
    serde_json::to_string_pretty(&backup)
        .map_err(|e| format!("Не удалось собрать резервную копию: {e}"))
}

pub async fn import_app_backup(
    state: &AppState,
    payload: String,
) -> Result<PersistedState, String> {
    let _operation = CONNECTION_OPERATION.lock().await;
    if state.runtime(|r| r.mihomo.is_some()) {
        return Err("DISCONNECT_BEFORE_IMPORT".into());
    }
    let raw: serde_json::Value = serde_json::from_str(payload.trim())
        .map_err(|e| format!("Не удалось прочитать JSON резервной копии: {e}"))?;
    let state_value = raw.get("state").cloned().unwrap_or(raw);
    let mut imported: PersistedState = serde_json::from_value(state_value)
        .map_err(|e| format!("Не удалось применить резервную копию: {e}"))?;
    imported.normalize_runtime_defaults();
    imported.on_demand = crate::on_demand::Config::default();
    imported.connected = false;
    imported.connected_at = None;
    imported.pending_system_proxy_snapshot = None;
    imported.pending_mihomo_kill_switch = false;
    imported.pending_mihomo_proxy_port = None;
    imported.pending_tun_snapshot = None;
    for profile in &imported.core_profiles.profiles {
        profile.verify().map_err(String::from)?;
    }

    state
        .mutate(|snapshot| {
            *snapshot = imported.clone();
        })
        .map_err(|e| format!("Не удалось сохранить резервную копию: {e}"))?;
    Ok(state.snapshot())
}

pub fn refresh_tray_menu(app: AppHandle) -> Result<(), String> {
    app.refresh_tray()
        .map_err(|e| format!("Не удалось обновить меню трея: {e}"))
}

pub fn list_subscriptions(state: &AppState) -> Vec<Subscription> {
    state.snapshot().subscriptions
}

pub async fn inspect_subscription_headers(
    url: String,
) -> Result<SubscriptionHeaderMetadata, String> {
    let source = url.trim();
    if source.is_empty() {
        return Err("Вставьте URL подписки".into());
    }

    let resp = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(15))
        .build()
        .map_err(|e| format!("Не удалось создать HTTP-клиент: {e}"))?
        .get(source)
        .send()
        .await
        .map_err(|e| format!("Не удалось загрузить подписку: {e}"))?;

    let status = resp.status().as_u16();
    let mut headers = Vec::new();
    for (name, value) in resp.headers() {
        let value = value
            .to_str()
            .map(ToString::to_string)
            .unwrap_or_else(|_| format!("{:?}", value.as_bytes()));
        tracing::debug!(
            header = name.as_str(),
            value,
            "subscription response header"
        );
        headers.push(SubscriptionHeader {
            name: name.as_str().to_string(),
            value,
        });
    }

    let subscription_userinfo = header_value(&headers, "subscription-userinfo");
    let parsed_userinfo = subscription_userinfo
        .as_deref()
        .map(parse_subscription_userinfo)
        .unwrap_or_default();
    let profile_update_interval = header_value(&headers, "profile-update-interval");

    Ok(SubscriptionHeaderMetadata {
        url: source.to_string(),
        status,
        subscription_userinfo,
        upload: parsed_userinfo.upload,
        download: parsed_userinfo.download,
        total: parsed_userinfo.total,
        expire: parsed_userinfo.expire,
        profile_title: header_value(&headers, "profile-title"),
        support_url: header_value(&headers, "support-url"),
        profile_update_interval_seconds: profile_update_interval
            .as_deref()
            .and_then(|value| value.trim().parse::<u64>().ok()),
        profile_update_interval,
        announce: find_announce_header(&headers).map(|header| header.value.clone()),
        announce_headers: headers
            .iter()
            .filter(|header| is_announce_header(&header.name))
            .cloned()
            .collect(),
        headers,
    })
}

pub async fn add_subscription(
    state: &AppState,
    url: String,
    name: Option<String>,
) -> Result<Subscription, String> {
    let url = crate::import_link::unwrap(url)?;
    if nimbo_mihomo::looks_like_mihomo(&url) {
        return Err(
            "MIHOMO_FULL_PROFILE_REQUIRED: use import_mihomo_profile; source must not be flattened"
                .into(),
        );
    }
    let snapshot_before = state.snapshot();
    // Ссылка может нести домены-зеркала: ?mirrors=sub2.example.com,sub3.example.net
    // Их запоминаем отдельно, а из URL подписки вырезаем.
    let link = extract_mirrors_from_url(url.trim());
    // A TrustTunnel deep link may carry the endpoint's own subscription URL
    // (format v2). It becomes the refreshable source; any static parameters in
    // the link are only a fallback for the first fetch (DEEP_LINK.md rule 6).
    let trusttunnel_link = link.url.trim().to_string();
    let trusttunnel_subscription =
        nimbo_subscription::parser::trusttunnel::subscription_url(&trusttunnel_link);
    let source_owned = trusttunnel_subscription
        .clone()
        .unwrap_or_else(|| link.url.trim().to_string());
    let source = source_owned.as_str();
    let link_mirrors = link.mirrors.clone();

    if let Some(existing) = snapshot_before
        .subscriptions
        .iter()
        .find(|s| s.url == source)
    {
        // Повторный импорт той же ссылки с новыми зеркалами — не ошибка, а штатный
        // способ выдать пользователю запасной домен, когда основной уже недоступен.
        if link_mirrors.is_empty() {
            return Err("Подписка с таким URL уже добавлена".into());
        }
        let merged = merge_mirrors(&existing.meta.mirrors, &link_mirrors);
        state
            .mutate(|s| {
                if let Some(item) = s.subscriptions.iter_mut().find(|item| item.url == source) {
                    item.meta.mirrors = merged.clone();
                }
            })
            .map_err(|e| format!("Не удалось сохранить: {e}"))?;
        return state
            .snapshot()
            .subscriptions
            .into_iter()
            .find(|item| item.url == source)
            .ok_or_else(|| "Подписка не найдена".to_string());
    }

    if source.is_empty() {
        return Err("Вставьте ссылку подписки или proxy-конфиг".into());
    }

    let fetched = if is_remote_subscription(source) {
        let opts = build_fetch_options(&snapshot_before);
        match fetch_subscription_with_mirrors(source, &opts, &link_mirrors, None).await {
            Ok(fetched) => fetched,
            Err(error) => {
                let fallback = trusttunnel_subscription
                    .as_ref()
                    .and_then(|_| parse_aggregate(&trusttunnel_link).ok());
                let Some(servers) = fallback else {
                    return Err(format!("Не удалось загрузить: {error}"));
                };
                tracing::warn!("TrustTunnel subscription fetch failed; using link parameters");
                Fetched {
                    raw_body: String::new(),
                    servers,
                    info: None,
                    suggested_name: None,
                    description: None,
                    support_url: None,
                    website_url: None,
                    app_proxy_rules: Vec::new(),
                    logo_url: None,
                    theme: None,
                    tls_fragment: None,
                    xray_templates: Default::default(),
                    mirrors: Vec::new(),
                    source_url: source.to_string(),
                }
            }
        }
    } else {
        let servers =
            parse_aggregate(source).map_err(|e| format!("Не удалось распарсить конфиг: {e}"))?;
        let xray_templates = serde_json::from_str::<serde_json::Value>(source.trim())
            .ok()
            .map(|json| extract_xray_templates_from_value(&json))
            .unwrap_or_default();
        Fetched {
            raw_body: source.to_string(),
            servers,
            info: None,
            suggested_name: None,
            description: None,
            support_url: None,
            website_url: None,
            app_proxy_rules: Vec::new(),
            logo_url: None,
            theme: None,
            tls_fragment: None,
            xray_templates,
            mirrors: Vec::new(),
            source_url: source.to_string(),
        }
    };

    let companion = prepare_subscription_companion(&snapshot_before, source, &fetched)?;
    let xray_templates = collect_subscription_xray_templates(
        &fetched,
        source,
        snapshot_before.user_agent_override.as_deref(),
    )
    .await;
    let mut subscription = build_subscription(source, fetched, name);
    subscription.meta.mihomo_profile_id = companion.as_ref().map(|p| p.id.clone());
    // Зеркала из ссылки живут дальше вместе с подпиской, даже если панель их
    // не продублировала заголовком.
    subscription.meta.mirrors = merge_mirrors(&subscription.meta.mirrors, &link_mirrors);

    state
        .transaction(|s| {
            if s.core_profiles.preferred_core != snapshot_before.core_profiles.preferred_core {
                return Err("STALE_GENERATION".into());
            }
            if s.subscriptions.iter().any(|sub| sub.url == source) {
                return Err("SUBSCRIPTION_ALREADY_EXISTS".into());
            }
            if companion.is_some() && s.core_profiles.profiles.len() >= 1024 {
                return Err("PROFILE_LIMIT".into());
            }
            remove_xray_templates_for_subscription(&mut s.xray_templates, source);
            merge_xray_template_cache(&mut s.xray_templates, source, xray_templates);
            if let Some(profile) = companion.clone() {
                s.core_profiles.profiles.push(profile);
            }
            s.subscriptions.push(subscription.clone());
            Ok(())
        })
        .map_err(|e| format!("Не удалось сохранить: {e}"))?;

    Ok(subscription)
}

pub async fn refresh_subscription(state: &AppState, url: String) -> Result<Subscription, String> {
    refresh_subscription_inner(state, url).await
}

pub(crate) async fn refresh_subscription_inner(
    state: &AppState,
    url: String,
) -> Result<Subscription, String> {
    let snapshot_before = state.snapshot();
    let source = url.trim();
    let opts = build_fetch_options(&snapshot_before);
    // Мультидомен: зеркала и последний рабочий домен берём из сохранённой
    // подписки — после блокировки основного домена заголовок уже не прочитать.
    let saved = snapshot_before
        .subscriptions
        .iter()
        .find(|item| item.url == source);
    if saved.is_none() {
        return Err("PROFILE_NOT_FOUND".into());
    }
    let known_mirrors: Vec<String> = saved
        .map(|item| item.meta.mirrors.clone())
        .unwrap_or_default();
    let preferred_url = saved.and_then(|item| item.meta.active_url.clone());
    let fetched = if is_remote_subscription(source) {
        fetch_subscription_with_mirrors(source, &opts, &known_mirrors, preferred_url.as_deref())
            .await
            .map_err(|e| format!("Не удалось обновить: {e}"))?
    } else {
        let servers =
            parse_aggregate(source).map_err(|e| format!("Не удалось распарсить конфиг: {e}"))?;
        let xray_templates = serde_json::from_str::<serde_json::Value>(source)
            .ok()
            .map(|json| extract_xray_templates_from_value(&json))
            .unwrap_or_default();
        Fetched {
            raw_body: source.to_string(),
            servers,
            info: None,
            suggested_name: None,
            description: None,
            support_url: None,
            website_url: None,
            app_proxy_rules: Vec::new(),
            logo_url: None,
            theme: None,
            tls_fragment: None,
            xray_templates,
            mirrors: Vec::new(),
            source_url: source.to_string(),
        }
    };

    let companion = prepare_subscription_companion(&snapshot_before, source, &fetched)?;
    let xray_templates =
        collect_subscription_xray_templates(&fetched, source, opts.user_agent.as_deref()).await;
    state
        .transaction(|s| {
            if s.core_profiles.preferred_core != snapshot_before.core_profiles.preferred_core {
                return Err("STALE_GENERATION".into());
            }
            if snapshot_before
                .subscriptions
                .iter()
                .any(|sub| sub.url == source)
                && !s.subscriptions.iter().any(|sub| sub.url == source)
            {
                return Err("PROFILE_NOT_FOUND".into());
            }
            if let Some(profile) = companion.clone() {
                let old_link = snapshot_before
                    .subscriptions
                    .iter()
                    .find(|sub| sub.url == source)
                    .and_then(|sub| sub.meta.mihomo_profile_id.as_deref());
                let current_link = s
                    .subscriptions
                    .iter()
                    .find(|sub| sub.url == source)
                    .and_then(|sub| sub.meta.mihomo_profile_id.as_deref());
                if old_link != current_link {
                    return Err("STALE_REVISION".into());
                }
                if !s.core_profiles.profiles.iter().any(|p| p.id == profile.id)
                    && s.core_profiles.profiles.len() >= 1024
                {
                    return Err("PROFILE_LIMIT".into());
                }
                let previous = snapshot_before
                    .core_profiles
                    .profiles
                    .iter()
                    .find(|p| p.id == profile.id);
                let current = s.core_profiles.profiles.iter().find(|p| p.id == profile.id);
                if previous.map(|p| p.revision) != current.map(|p| p.revision) {
                    return Err("STALE_REVISION".into());
                }
                if s.connected
                    && s.core_profiles.active_profile_id.as_deref() == Some(&profile.id)
                    && s.core_profiles
                        .profile(&profile.id)
                        .is_ok_and(|old| old.source_digest != profile.source_digest)
                {
                    return Err("PROFILE_ACTIVE".into());
                }
                s.core_profiles.profiles.retain(|p| p.id != profile.id);
                s.core_profiles.profiles.push(profile);
            }
            remove_xray_templates_for_subscription(&mut s.xray_templates, source);
            merge_xray_template_cache(&mut s.xray_templates, source, xray_templates);
            let existing = s
                .subscriptions
                .iter()
                .find(|sub| sub.url == source)
                .cloned();
            let existing_name = existing.as_ref().and_then(|sub| sub.name.clone());
            let existing_show_on_home = existing.as_ref().and_then(|sub| sub.meta.show_on_home);
            let existing_update_interval = existing
                .as_ref()
                .and_then(|sub| sub.meta.update_interval_minutes);
            let mut updated = build_subscription(source, fetched.clone(), existing_name.clone());
            updated.meta.show_on_home = existing_show_on_home.or(Some(true));
            updated.meta.update_interval_minutes = existing_update_interval;
            updated.meta.mihomo_profile_id =
                companion.as_ref().map(|p| p.id.clone()).or_else(|| {
                    existing
                        .as_ref()
                        .and_then(|sub| sub.meta.mihomo_profile_id.clone())
                });
            let mut active_was_in_servers = true;
            if companion.is_some() {
                // Keep the legacy representation for a future switch back. Never flatten provider rules.
                updated.servers = existing
                    .as_ref()
                    .map(|sub| sub.servers.clone())
                    .unwrap_or_default();
            } else {
                active_was_in_servers =
                    preserve_subscription_pings_on_refresh(s, existing.as_ref(), &updated, source);
            }
            if let Some(pos) = s.subscriptions.iter().position(|sub| sub.url == source) {
                s.subscriptions[pos] = updated.clone();
            } else {
                s.subscriptions.push(updated.clone());
            }
            if !s.connected && companion.is_none() && !active_was_in_servers {
                s.active_server_id = None;
            }
            Ok(())
        })
        .map_err(|e| format!("Не удалось сохранить: {e}"))?;

    let snap = state.snapshot();
    snap.subscriptions
        .into_iter()
        .find(|sub| sub.url == source)
        .ok_or_else(|| "Подписка не найдена после обновления".into())
}

/// Rebuilds legacy subscriptions with the current parser. This is deliberately
/// separate from scheduled auto-refresh: it runs silently, preserves ordering
/// and user settings, and never touches subscriptions while the tunnel is active.
pub async fn migrate_subscriptions(
    state: &AppState,
) -> Result<SubscriptionMigrationResult, String> {
    let snapshot = state.snapshot();
    let pending_urls = snapshot
        .subscriptions
        .iter()
        .filter(|sub| sub.parser_revision < CURRENT_SUBSCRIPTION_PARSER_REVISION)
        .map(|sub| sub.url.clone())
        .collect::<Vec<_>>();

    if pending_urls.is_empty() {
        return Ok(SubscriptionMigrationResult {
            attempted: 0,
            migrated: 0,
            failed: 0,
            deferred: false,
            completed: true,
        });
    }
    if snapshot.connected {
        return Ok(SubscriptionMigrationResult {
            attempted: 0,
            migrated: 0,
            failed: 0,
            deferred: true,
            completed: false,
        });
    }

    let mut attempted = 0;
    let mut migrated = 0;
    let mut failed = 0;
    let mut deferred = false;
    for url in pending_urls {
        if state.snapshot().connected {
            deferred = true;
            break;
        }
        attempted += 1;
        match refresh_subscription_inner(state, url).await {
            Ok(_) => migrated += 1,
            Err(_) => {
                failed += 1;
                // Never log a subscription URL/key: it may contain a private token.
                tracing::warn!("subscription parser migration remains pending");
            }
        }
    }

    let completed = !deferred
        && state
            .snapshot()
            .subscriptions
            .iter()
            .all(|sub| sub.parser_revision >= CURRENT_SUBSCRIPTION_PARSER_REVISION);
    Ok(SubscriptionMigrationResult {
        attempted,
        migrated,
        failed,
        deferred,
        completed,
    })
}

pub fn update_subscription_settings(
    state: &AppState,
    url: String,
    settings: SubscriptionSettingsPatch,
) -> Result<Subscription, String> {
    let updated = state
        .mutate(|s| {
            let sub = s.subscriptions.iter_mut().find(|sub| sub.url == url)?;

            if let Some(name) = settings.name {
                let name = name.trim().to_string();
                sub.name = if name.is_empty() { None } else { Some(name) };
            }
            if let Some(show_on_home) = settings.show_on_home {
                sub.meta.show_on_home = Some(show_on_home);
            }
            if let Some(update_interval_minutes) = settings.update_interval_minutes {
                sub.meta.update_interval_minutes = Some(update_interval_minutes);
            }

            Some(sub.clone())
        })
        .map_err(|e| format!("Не удалось сохранить настройки подписки: {e}"))?;

    updated.ok_or_else(|| "Подписка не найдена".into())
}

pub fn remove_subscription(state: &AppState, url: String) -> Result<PersistedState, String> {
    state
        .transaction(|s| {
            let companion_id = s
                .subscriptions
                .iter()
                .find(|sub| sub.url == url)
                .and_then(|sub| sub.meta.mihomo_profile_id.clone());
            if s.connected
                && companion_id
                    .as_deref()
                    .is_some_and(|id| s.core_profiles.active_profile_id.as_deref() == Some(id))
            {
                return Err("PROFILE_ACTIVE".into());
            }
            if let Some(id) = companion_id {
                s.core_profiles.profiles.retain(|profile| profile.id != id);
                if s.core_profiles.active_profile_id.as_deref() == Some(&id) {
                    s.core_profiles.active_profile_id = None;
                }
            }
            s.subscriptions.retain(|sub| sub.url != url);
            let valid_server_ids = s
                .subscriptions
                .iter()
                .flat_map(|sub| sub.servers.iter().map(|server| server.id.clone()))
                .collect::<HashSet<_>>();
            s.server_pings
                .retain(|server_id, _| valid_server_ids.contains(server_id));
            if let Some(active) = &s.active_server_id {
                let still_present = s
                    .subscriptions
                    .iter()
                    .any(|sub| sub.servers.iter().any(|srv| &srv.id == active));
                if !still_present {
                    s.active_server_id = None;
                }
            }
            if let Some(active_url) = &s.active_subscription_url {
                let still_present = s.subscriptions.iter().any(|sub| &sub.url == active_url);
                if !still_present {
                    s.active_subscription_url = None;
                }
            }
            Ok(())
        })
        .map_err(|e| format!("Не удалось сохранить: {e}"))?;
    Ok(state.snapshot())
}

pub fn reorder_subscriptions(
    state: &AppState,
    urls: Vec<String>,
) -> Result<PersistedState, String> {
    state
        .mutate(|s| {
            let order: HashMap<String, usize> = urls
                .iter()
                .enumerate()
                .map(|(index, url)| (url.trim().to_lowercase(), index))
                .collect();
            s.subscriptions.sort_by_key(|sub| {
                order
                    .get(&sub.url.trim().to_lowercase())
                    .copied()
                    .unwrap_or(usize::MAX)
            });
        })
        .map_err(|e| format!("Не удалось изменить порядок подписок: {e}"))?;
    Ok(state.snapshot())
}

pub fn set_user_agent_override(
    state: &AppState,
    user_agent: Option<String>,
) -> Result<PersistedState, String> {
    let cleaned = user_agent.and_then(|s| {
        let trimmed = s.trim().to_string();
        if trimmed.is_empty() {
            None
        } else {
            Some(trimmed)
        }
    });
    state
        .mutate(|s| s.user_agent_override = cleaned)
        .map_err(|e| format!("Не удалось сохранить: {e}"))?;
    Ok(state.snapshot())
}

pub fn get_user_agent_override(state: &AppState) -> Option<String> {
    state.snapshot().user_agent_override
}

pub fn list_app_proxy_rules(state: &AppState) -> Vec<AppProxyRule> {
    state.snapshot().app_proxy_rules
}

pub fn list_subscription_app_proxy_rules(state: &AppState) -> Vec<AppProxyRule> {
    let snap = state.snapshot();
    subscription_app_proxy_rules_for_display(&snap)
}

pub fn list_installed_apps() -> Vec<InstalledApp> {
    platform_installed_apps()
}

pub async fn list_conflicting_processes() -> Result<Vec<ConflictingProcess>, String> {
    tokio::task::spawn_blocking(detect_conflicting_processes)
        .await
        .map_err(|e| format!("Не удалось дождаться проверки конфликтующих процессов: {e}"))?
}

pub async fn stop_conflicting_processes(
    app: AppHandle,
    pids: Option<Vec<u32>>,
) -> Result<Vec<ConflictingProcess>, String> {
    #[cfg(not(windows))]
    let _ = app;

    tokio::task::spawn_blocking(move || {
        #[cfg(windows)]
        {
            stop_conflicting_processes_blocking(app, pids)
        }
        #[cfg(not(windows))]
        {
            stop_conflicting_processes_blocking(pids)
        }
    })
    .await
    .map_err(|e| format!("Не удалось дождаться выгрузки конфликтующих процессов: {e}"))?
}

fn stop_conflicting_processes_blocking(
    #[cfg(windows)] app: AppHandle,
    pids: Option<Vec<u32>>,
) -> Result<Vec<ConflictingProcess>, String> {
    let detected = detect_conflicting_processes()?;
    let detected_pids: HashSet<u32> = detected
        .iter()
        .flat_map(|process| process.pids.iter().copied())
        .collect();
    let requested: HashSet<u32> = match pids {
        Some(list) => list.into_iter().collect(),
        None => detected_pids.iter().copied().collect(),
    };
    let mut safe_pids: Vec<u32> = requested
        .into_iter()
        .filter(|pid| detected_pids.contains(pid))
        .collect();
    safe_pids.sort_unstable();
    safe_pids.dedup();

    if safe_pids.is_empty() {
        return detect_conflicting_processes();
    }

    let target_names = target_conflict_names(&detected, &safe_pids);

    #[cfg(windows)]
    {
        let helper = crate::helper::status(&app);
        if helper.running {
            // Route through the privileged helper — no UAC prompt, can kill SYSTEM processes.
            let remaining =
                stop_conflicts_with_retries(&target_names, safe_pids.clone(), |pids| {
                    let _ = crate::helper::kill_processes(pids);
                    Ok(())
                })?;
            let remaining_pids = target_pids_from_conflicts(&remaining, &target_names);
            if remaining_pids.is_empty() {
                return Ok(remaining);
            }
            safe_pids = remaining_pids;
        }
    }

    #[cfg(windows)]
    let mut remaining = stop_conflicts_with_retries(
        &target_names,
        safe_pids.clone(),
        stop_conflicting_process_ids,
    )?;
    #[cfg(not(windows))]
    let remaining = stop_conflicts_with_retries(
        &target_names,
        safe_pids.clone(),
        stop_conflicting_process_ids,
    )?;

    #[cfg(windows)]
    {
        let remaining_pids = target_pids_from_conflicts(&remaining, &target_names);
        if !remaining_pids.is_empty() && !is_running_as_admin() {
            remaining = stop_conflicts_with_retries(
                &target_names,
                remaining_pids,
                stop_conflicting_process_ids_elevated,
            )?;
        }
    }

    Ok(remaining)
}

fn stop_conflicts_with_retries<F>(
    target_names: &HashSet<String>,
    initial_pids: Vec<u32>,
    mut stop: F,
) -> Result<Vec<ConflictingProcess>, String>
where
    F: FnMut(&[u32]) -> Result<(), String>,
{
    let mut pids = initial_pids;
    let mut remaining = detect_conflicting_processes()?;

    for attempt in 0..CONFLICT_STOP_ATTEMPTS {
        if pids.is_empty() {
            break;
        }

        let stop_error = stop(&pids).err();
        let wait_ms = if attempt == 0 {
            CONFLICT_STOP_INITIAL_SETTLE_MS
        } else {
            CONFLICT_STOP_RETRY_SETTLE_MS
        };
        std::thread::sleep(std::time::Duration::from_millis(wait_ms));

        remaining = detect_conflicting_processes()?;
        pids = target_pids_from_conflicts(&remaining, target_names);
        if let Some(error) = stop_error {
            if pids.is_empty() {
                break;
            }
            return Err(error);
        }
    }

    Ok(remaining)
}

fn target_conflict_names(
    detected: &[ConflictingProcess],
    requested_pids: &[u32],
) -> HashSet<String> {
    let requested: HashSet<u32> = requested_pids.iter().copied().collect();
    detected
        .iter()
        .filter(|process| {
            conflict_process_pids(process)
                .into_iter()
                .any(|pid| requested.contains(&pid))
        })
        .map(|process| process.name.clone())
        .collect()
}

fn target_pids_from_conflicts(
    conflicts: &[ConflictingProcess],
    target_names: &HashSet<String>,
) -> Vec<u32> {
    let mut pids = conflicts
        .iter()
        .filter(|process| target_names.contains(&process.name))
        .flat_map(conflict_process_pids)
        .collect::<HashSet<_>>()
        .into_iter()
        .collect::<Vec<_>>();
    pids.sort_unstable();
    pids
}

fn conflict_process_pids(process: &ConflictingProcess) -> Vec<u32> {
    if process.pids.is_empty() {
        vec![process.pid]
    } else {
        process.pids.clone()
    }
}

#[cfg(windows)]
pub fn helper_status(app: AppHandle) -> crate::helper::HelperStatus {
    crate::helper::status(&app)
}

#[cfg(not(any(windows, target_os = "linux")))]
pub fn helper_status() -> serde_json::Value {
    serde_json::json!({
        "installed": false,
        "running": false,
        "version": null,
        "exe_present": false,
        "exe_path": null,
    })
}

#[cfg(windows)]
pub fn install_helper(app: AppHandle) -> Result<crate::helper::HelperStatus, String> {
    crate::helper::install(&app)?;
    Ok(crate::helper::status(&app))
}

#[cfg(not(any(windows, target_os = "linux")))]
pub fn install_helper() -> Result<(), String> {
    Err("Хелпер доступен только на Windows.".into())
}

#[cfg(windows)]
pub fn uninstall_helper(app: AppHandle) -> Result<crate::helper::HelperStatus, String> {
    crate::helper::uninstall(&app)?;
    Ok(crate::helper::status(&app))
}

#[cfg(not(any(windows, target_os = "linux")))]
pub fn uninstall_helper() -> Result<(), String> {
    Err("Хелпер доступен только на Windows.".into())
}

#[cfg(target_os = "linux")]
pub fn helper_status(app: AppHandle) -> serde_json::Value {
    crate::helper_linux::helper_status(&app)
}

#[cfg(target_os = "linux")]
pub async fn install_helper(app: AppHandle) -> Result<serde_json::Value, String> {
    crate::platform::async_runtime::spawn_blocking(move || {
        crate::helper_linux::ensure_service(&app)?;
        Ok(crate::helper_linux::helper_status(&app))
    })
    .await
    .map_err(|e| format!("Не удалось установить службу TUN: {e}"))?
}

#[cfg(target_os = "linux")]
pub async fn uninstall_helper(app: AppHandle) -> Result<serde_json::Value, String> {
    crate::platform::async_runtime::spawn_blocking(move || {
        crate::helper_linux::uninstall_service(&app)?;
        Ok(crate::helper_linux::helper_status(&app))
    })
    .await
    .map_err(|e| format!("Не удалось удалить службу TUN: {e}"))?
}

pub fn get_app_icon(path: String) -> Option<String> {
    platform_get_app_icon(&path)
}

pub async fn get_subscription_logo(
    app: AppHandle,
    subscription_url: String,
    logo_url: Option<String>,
    fetched_at: u64,
) -> Result<Option<String>, String> {
    let Some(logo_url) = logo_url
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
    else {
        return Ok(None);
    };

    let lower = logo_url.to_ascii_lowercase();
    if lower.starts_with("data:image/") {
        return Ok(Some(logo_url));
    }
    if lower.starts_with("data:") {
        return Ok(None);
    }

    let parsed = match url::Url::parse(&logo_url) {
        Ok(url) if matches!(url.scheme(), "http" | "https") => url,
        _ => return Ok(None),
    };

    let subscription_key = cache_key(&subscription_url);
    let logo_key = cache_key(&format!("{logo_url}\n{fetched_at}"));
    let cache_dir = app
        .path()
        .app_cache_dir()
        .map_err(|e| format!("Не удалось открыть папку кеша: {e}"))?
        .join(SUBSCRIPTION_LOGO_CACHE_DIR)
        .join(subscription_key);
    let cache_file = cache_dir.join(format!("{logo_key}.txt"));

    if let Ok(cached) = std::fs::read_to_string(&cache_file) {
        if cached.starts_with("data:image/") {
            return Ok(Some(cached));
        }
    }

    std::fs::create_dir_all(&cache_dir)
        .map_err(|e| format!("Не удалось создать папку кеша логотипов: {e}"))?;
    cleanup_subscription_logo_cache(&cache_dir, &cache_file);

    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(12))
        .user_agent(USER_AGENT)
        .build()
        .map_err(|e| format!("Не удалось подготовить загрузку логотипа: {e}"))?;

    let response = match client
        .get(parsed)
        .header(
            reqwest::header::ACCEPT,
            "image/avif,image/webp,image/apng,image/svg+xml,image/*,*/*;q=0.8",
        )
        .send()
        .await
    {
        Ok(response) => response,
        Err(error) => {
            tracing::warn!(?error, "failed to download subscription logo");
            return Ok(Some(logo_url));
        }
    };

    if !response.status().is_success() {
        return Ok(Some(logo_url));
    }
    if response
        .content_length()
        .is_some_and(|length| length > SUBSCRIPTION_LOGO_CACHE_BYTES as u64)
    {
        return Ok(Some(logo_url));
    }

    let content_type = response
        .headers()
        .get(reqwest::header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .map(str::to_string);
    let bytes = match response.bytes().await {
        Ok(bytes) => bytes,
        Err(error) => {
            tracing::warn!(?error, "failed to read subscription logo");
            return Ok(Some(logo_url));
        }
    };

    if bytes.len() > SUBSCRIPTION_LOGO_CACHE_BYTES {
        return Ok(Some(logo_url));
    }

    let Some(mime) = subscription_logo_mime(content_type.as_deref(), &bytes) else {
        return Ok(Some(logo_url));
    };
    let data_url = format!("data:{mime};base64,{}", simple_base64(&bytes));
    if let Err(error) = std::fs::write(&cache_file, data_url.as_bytes()) {
        tracing::warn!(?error, "failed to write subscription logo cache");
    }

    Ok(Some(data_url))
}

pub fn pick_app_executable() -> Result<Option<String>, String> {
    platform_pick_app_executable()
}

pub fn export_app_proxy_rules_file(
    contents: String,
    file_name: String,
) -> Result<Option<String>, String> {
    let file_name = sanitize_export_file_name(&file_name);
    let Some(path) = platform_pick_app_rules_export_path(&file_name)? else {
        return Ok(None);
    };

    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("Не удалось создать папку экспорта: {e}"))?;
    }
    std::fs::write(&path, contents.as_bytes())
        .map_err(|e| format!("Не удалось сохранить файл правил приложений: {e}"))?;
    Ok(Some(path_to_string(path)))
}

/// Read `AppProxyRule` entries from a JSON file picked by the user.
///
/// Accepts either a bare array or the persisted `{ "app_proxy_rules": [...] }`
/// shape so an exported Nimbo backup can be reused directly.
pub fn pick_mihomo_profile_file() -> Result<Option<(String, String)>, String> {
    let Some(path) = platform_pick_mihomo_profile()? else {
        return Ok(None);
    };
    let source =
        std::fs::read_to_string(&path).map_err(|e| format!("Не удалось прочитать профиль: {e}"))?;
    let name = path
        .file_stem()
        .map(|stem| stem.to_string_lossy().to_string())
        .filter(|stem| !stem.is_empty())
        .unwrap_or_else(|| "Mihomo".to_owned());
    Ok(Some((name, source)))
}

#[cfg(windows)]
fn platform_pick_mihomo_profile() -> Result<Option<PathBuf>, String> {
    let script = r#"
[Console]::OutputEncoding = [System.Text.Encoding]::UTF8
$OutputEncoding = [System.Text.Encoding]::UTF8
Add-Type -AssemblyName System.Windows.Forms
$dialog = New-Object System.Windows.Forms.OpenFileDialog
$dialog.Title = 'Импорт профиля Mihomo'
$dialog.Filter = 'Mihomo (*.yaml;*.yml)|*.yaml;*.yml|Все файлы (*.*)|*.*'
$dialog.CheckFileExists = $true
if ($dialog.ShowDialog() -eq [System.Windows.Forms.DialogResult]::OK) {
  [Console]::Out.Write($dialog.FileName)
}
"#;

    let output = hidden_output_command("powershell")
        .arg("-NoProfile")
        .arg("-ExecutionPolicy")
        .arg("Bypass")
        .arg("-STA")
        .arg("-Command")
        .arg(script)
        .output()
        .map_err(|e| format!("Не удалось открыть импорт профиля: {e}"))?;
    if !output.status.success() {
        return Err("Не удалось открыть импорт профиля".into());
    }
    let selected = String::from_utf8_lossy(&output.stdout).trim().to_string();
    Ok(if selected.is_empty() {
        None
    } else {
        Some(PathBuf::from(selected))
    })
}

#[cfg(not(windows))]
fn platform_pick_mihomo_profile() -> Result<Option<PathBuf>, String> {
    Ok(None)
}

pub fn import_app_proxy_rules_file() -> Result<Option<Vec<AppProxyRule>>, String> {
    let Some(path) = platform_pick_app_rules_import_path()? else {
        return Ok(None);
    };
    let data = std::fs::read_to_string(&path)
        .map_err(|e| format!("Не удалось прочитать файл правил приложений: {e}"))?;
    let rules = parse_app_proxy_rules_json(&data)?;
    Ok(Some(rules))
}

fn parse_app_proxy_rules_json(data: &str) -> Result<Vec<AppProxyRule>, String> {
    if let Ok(rules) = serde_json::from_str::<Vec<AppProxyRule>>(data) {
        return Ok(rules);
    }
    #[derive(Deserialize)]
    struct Wrapper {
        #[serde(default)]
        app_proxy_rules: Vec<AppProxyRule>,
    }
    if let Ok(wrapper) = serde_json::from_str::<Wrapper>(data) {
        if !wrapper.app_proxy_rules.is_empty() {
            return Ok(wrapper.app_proxy_rules);
        }
    }
    Err("Файл не содержит правил приложений Nimbo".into())
}

const CONFLICTING_PROCESS_NAMES: &[&str] = &[
    "Cloudflare WARP",
    "CloudflareWARP",
    "warp",
    "winws",
    "zapret",
    "FlClash",
    "FlClashCore",
    "FlClashHelperService",
    "clash",
    "clash-meta",
    "clash-verge",
    "clash-verge-service",
    "Clash Verge",
    "Clash Verge Rev",
    "Clash for Windows",
    "mihomo",
    "mihomo-windows-amd64",
    "sing-box",
    "singbox",
    "Happ",
    "HappDesktop",
    "HappService",
    "Hiddify",
    "hiddify",
    "v2rayN",
    "Nekoray",
    "nekoray",
    "nekobox",
    "Outline",
    "OutlineService",
    "WireGuard",
    "wireguard",
    "wg",
    "OpenVPN",
    "openvpn",
    "OpenVPNConnect",
    "OpenVPNConnectAgent",
    "ProtonVPN",
    "ProtonVPNService",
    "NordVPN",
    "NordVPNService",
    "Incy",
    "incy",
    "IncyService",
    "IncyHelper",
];

const CONFLICTING_PROCESS_PARTIAL_KEYS: &[&str] = &[
    "cloudflarewarp",
    "zapret",
    "winws",
    "flclash",
    "clashverge",
    "clash",
    "mihomo",
    "singbox",
    "happdesktop",
    "happservice",
    "hiddify",
    "v2rayn",
    "nekoray",
    "nekobox",
    "outline",
    "wireguard",
    "openvpn",
    "protonvpn",
    "nordvpn",
    "incy",
];

#[cfg(windows)]
#[derive(Debug, Deserialize)]
struct PowershellProcess {
    #[serde(rename = "ProcessName")]
    process_name: String,
    #[serde(rename = "Id")]
    id: u32,
    #[serde(rename = "Path")]
    path: Option<String>,
    #[serde(rename = "CommandLine")]
    command_line: Option<String>,
}

#[cfg(windows)]
fn detect_conflicting_processes() -> Result<Vec<ConflictingProcess>, String> {
    let script = r#"
[Console]::OutputEncoding = [System.Text.Encoding]::UTF8
$OutputEncoding = [System.Text.Encoding]::UTF8
$items = try {
  foreach ($p in Get-Process -ErrorAction Stop) {
    if ($null -eq $p.Id -or [string]::IsNullOrWhiteSpace($p.ProcessName)) {
      continue
    }
    $path = $null
    try { $path = $p.Path } catch {}
    [PSCustomObject]@{
      ProcessName = $p.ProcessName
      Id = [uint32]$p.Id
      Path = $path
      CommandLine = $null
    }
  }
} catch {
  @()
}
[Console]::Out.Write((ConvertTo-Json -InputObject @($items) -Compress -Depth 3))
"#;

    let mut command = hidden_output_command("powershell");
    command
        .arg("-NoProfile")
        .arg("-ExecutionPolicy")
        .arg("Bypass")
        .arg("-Command")
        .arg(script)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let output = command_output_with_timeout(command, std::time::Duration::from_secs(4))
        .map_err(|e| format!("Не удалось проверить конфликтующие процессы: {e}"))?;

    if !output.status.success() {
        return Err(format!(
            "Не удалось проверить конфликтующие процессы: {}",
            output.status
        ));
    }

    let text = String::from_utf8_lossy(&output.stdout).trim().to_string();
    if text.is_empty() {
        return Ok(Vec::new());
    }

    let json: serde_json::Value = serde_json::from_str(&text)
        .map_err(|e| format!("Не удалось прочитать список конфликтующих процессов: {e}"))?;
    let raw = match json {
        serde_json::Value::Array(items) => items
            .into_iter()
            .filter_map(|value| serde_json::from_value::<PowershellProcess>(value).ok())
            .collect::<Vec<_>>(),
        serde_json::Value::Object(_) => serde_json::from_value::<PowershellProcess>(json)
            .map(|item| vec![item])
            .unwrap_or_default(),
        _ => Vec::new(),
    };

    let flat = raw
        .into_iter()
        .filter(is_conflicting_process)
        .map(|process| {
            let display = conflict_display_name(
                &process.process_name,
                process.path.as_deref(),
                process.command_line.as_deref(),
            );
            let exe = process_exe_name(&process.process_name);
            let path = process.path.and_then(|path| {
                let trimmed = path.trim().to_string();
                if trimmed.is_empty() {
                    None
                } else {
                    Some(trimmed)
                }
            });
            (display, exe, process.id, path)
        })
        .collect::<Vec<_>>();

    let mut order: Vec<String> = Vec::new();
    let mut groups: HashMap<String, ConflictingProcess> = HashMap::new();
    let mut seen_pids: HashSet<u32> = HashSet::new();
    for (display, exe, pid, path) in flat {
        if !seen_pids.insert(pid) {
            continue;
        }
        let entry = groups.entry(display.clone()).or_insert_with(|| {
            order.push(display.clone());
            ConflictingProcess {
                name: display.clone(),
                process_name: exe.clone(),
                pid,
                path: path.clone(),
                pids: Vec::new(),
            }
        });
        entry.pids.push(pid);
        if process_exe_priority(&exe) < process_exe_priority(&entry.process_name)
            || (process_exe_priority(&exe) == process_exe_priority(&entry.process_name)
                && pid < entry.pid)
        {
            entry.process_name = exe;
            entry.pid = pid;
            entry.path = path;
        }
    }

    let mut conflicts: Vec<ConflictingProcess> = order
        .into_iter()
        .filter_map(|key| groups.remove(&key))
        .map(|mut group| {
            group.pids.sort_unstable();
            group.pids.dedup();
            group
        })
        .collect();
    conflicts.sort_by(|a, b| {
        a.name
            .to_ascii_lowercase()
            .cmp(&b.name.to_ascii_lowercase())
    });
    Ok(conflicts)
}

fn process_exe_priority(exe: &str) -> u8 {
    let lower = exe.to_ascii_lowercase();
    let stem = lower.strip_suffix(".exe").unwrap_or(&lower);
    if stem.ends_with("helperservice") || stem.ends_with("helper") {
        return 3;
    }
    if stem.ends_with("service") || stem.ends_with("svc") {
        return 2;
    }
    if stem.ends_with("core") {
        return 1;
    }
    0
}

#[cfg(not(windows))]
fn detect_conflicting_processes() -> Result<Vec<ConflictingProcess>, String> {
    Ok(Vec::new())
}

#[cfg(windows)]
fn stop_conflicting_process_ids(pids: &[u32]) -> Result<(), String> {
    let ids = pids
        .iter()
        .map(u32::to_string)
        .collect::<Vec<_>>()
        .join(",");
    let script = format!(
        r#"
[Console]::OutputEncoding = [System.Text.Encoding]::UTF8
$OutputEncoding = [System.Text.Encoding]::UTF8
$ErrorActionPreference = 'SilentlyContinue'
$ids = @({ids})
foreach ($id in $ids) {{
  Stop-Process -Id $id -Force -ErrorAction SilentlyContinue
  taskkill.exe /PID $id /T /F 1>$null 2>$null
}}
exit 0
"#
    );

    let mut command = hidden_output_command("powershell");
    command
        .arg("-NoProfile")
        .arg("-ExecutionPolicy")
        .arg("Bypass")
        .arg("-Command")
        .arg(script)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let output = command_output_with_timeout(command, std::time::Duration::from_secs(4))
        .map_err(|e| format!("Не удалось выгрузить конфликтующие процессы: {e}"))?;

    if !output.status.success() {
        return Err("Не удалось запустить выгрузку конфликтующих процессов.".into());
    }

    Ok(())
}

#[cfg(not(windows))]
fn stop_conflicting_process_ids(_pids: &[u32]) -> Result<(), String> {
    Ok(())
}

#[cfg(windows)]
fn stop_conflicting_process_ids_elevated(pids: &[u32]) -> Result<(), String> {
    let ids = pids
        .iter()
        .map(u32::to_string)
        .collect::<Vec<_>>()
        .join(",");
    let inner = format!(
        "$ErrorActionPreference='SilentlyContinue'; $ids=@({ids}); foreach($id in $ids) {{ try {{ Stop-Process -Id $id -Force -ErrorAction SilentlyContinue }} catch {{}}; & taskkill.exe /PID $id /T /F *> $null }}; exit 0"
    );
    let inner_escaped = inner.replace('\'', "''");
    let outer = format!(
        "try {{ $p = Start-Process -FilePath 'powershell' -ArgumentList @('-NoProfile','-WindowStyle','Hidden','-ExecutionPolicy','Bypass','-Command','{inner_escaped}') -Verb RunAs -Wait -PassThru -ErrorAction Stop; exit $p.ExitCode }} catch {{ exit 1223 }}"
    );

    let status = hidden_command("powershell")
        .arg("-NoProfile")
        .arg("-ExecutionPolicy")
        .arg("Bypass")
        .arg("-Command")
        .arg(&outer)
        .status()
        .map_err(|e| format!("Не удалось запустить выгрузку с правами администратора: {e}"))?;

    if !status.success() {
        if status.code() == Some(1223) {
            return Err("Выгрузка от имени администратора отменена.".into());
        }
        return Err("Не удалось завершить выгрузку с правами администратора.".into());
    }
    Ok(())
}

#[cfg(windows)]
fn is_ignored_conflicting_process(process: &PowershellProcess) -> bool {
    let name_key = compact_process_identity(&process.process_name);

    // Cloudflare keeps this background service resident and often restarts it
    // with a new PID. The service alone is not a reliable active-TUN signal.
    name_key == "warpsvc"
}

#[cfg(windows)]
fn is_conflicting_process(process: &PowershellProcess) -> bool {
    let name_key = compact_process_identity(&process.process_name);
    if name_key.is_empty() {
        return false;
    }
    if is_ignored_conflicting_process(process) {
        return false;
    }

    if CONFLICTING_PROCESS_NAMES
        .iter()
        .map(|name| compact_process_identity(name))
        .any(|known| known == name_key)
    {
        return true;
    }

    let mut search = name_key;
    if let Some(path) = process.path.as_deref() {
        search.push_str(&compact_text_identity(path));
    }
    if let Some(command_line) = process.command_line.as_deref() {
        search.push_str(&compact_text_identity(command_line));
    }

    CONFLICTING_PROCESS_PARTIAL_KEYS
        .iter()
        .any(|key| search.contains(key))
}

fn conflict_display_name(
    process_name: &str,
    path: Option<&str>,
    command_line: Option<&str>,
) -> String {
    let mut identity = compact_process_identity(process_name);
    if let Some(path) = path {
        identity.push_str(&compact_text_identity(path));
    }
    if let Some(command_line) = command_line {
        identity.push_str(&compact_text_identity(command_line));
    }

    if identity.contains("cloudflarewarp") || identity.contains("warpsvc") || identity == "warp" {
        return "Cloudflare WARP".to_string();
    }
    if identity.contains("clashverge") {
        return "Clash Verge".to_string();
    }
    if identity.contains("flclash") {
        return "FlClash".to_string();
    }
    if identity.contains("clash") || identity.contains("mihomo") {
        return "Clash/Mihomo".to_string();
    }
    if identity.contains("singbox") {
        return "sing-box".to_string();
    }
    if identity.contains("zapret") || identity.contains("winws") {
        return "zapret".to_string();
    }
    let process_key = compact_process_identity(process_name);
    if process_key == "happ" || identity.contains("happdesktop") || identity.contains("happservice")
    {
        return "Happ".to_string();
    }
    if identity.contains("hiddify") {
        return "Hiddify".to_string();
    }
    if identity.contains("v2rayn") {
        return "v2rayN".to_string();
    }
    if identity.contains("nekoray") {
        return "Nekoray".to_string();
    }
    if identity.contains("nekobox") {
        return "NekoBox".to_string();
    }
    if identity.contains("outline") {
        return "Outline".to_string();
    }
    if identity.contains("wireguard") || identity == "wg" {
        return "WireGuard".to_string();
    }
    if identity.contains("openvpn") {
        return "OpenVPN".to_string();
    }
    if identity.contains("protonvpn") {
        return "Proton VPN".to_string();
    }
    if identity.contains("nordvpn") {
        return "NordVPN".to_string();
    }
    if identity.contains("incy") {
        return "Incy".to_string();
    }

    match normalized_process_name(process_name).as_str() {
        "cloudflare warp" | "cloudflarewarp" | "warp" | "warp-svc" => "Cloudflare WARP".to_string(),
        "winws" | "zapret" => "zapret".to_string(),
        "flclash" | "flclashcore" | "flclashhelperservice" => "FlClash".to_string(),
        "clash-verge" | "clash-verge-service" | "clash verge" | "clash verge rev" => {
            "Clash Verge".to_string()
        }
        "clash" | "clash-meta" | "clash for windows" | "mihomo" | "mihomo-windows-amd64" => {
            "Clash/Mihomo".to_string()
        }
        "sing-box" | "singbox" => "sing-box".to_string(),
        "happ" | "happdesktop" | "happservice" => "Happ".to_string(),
        "hiddify" => "Hiddify".to_string(),
        "v2rayn" => "v2rayN".to_string(),
        "nekoray" => "Nekoray".to_string(),
        "nekobox" => "NekoBox".to_string(),
        "outline" | "outlineservice" => "Outline".to_string(),
        "wireguard" | "wg" => "WireGuard".to_string(),
        "openvpn" | "openvpnconnect" | "openvpnconnectagent" => "OpenVPN".to_string(),
        "protonvpn" | "protonvpnservice" => "Proton VPN".to_string(),
        "nordvpn" | "nordvpnservice" => "NordVPN".to_string(),
        "incy" | "incyservice" | "incyhelper" => "Incy".to_string(),
        _ => process_name.trim_end_matches(".exe").to_string(),
    }
}

fn process_exe_name(process_name: &str) -> String {
    let trimmed = process_name.trim();
    if trimmed.to_ascii_lowercase().ends_with(".exe") {
        trimmed.to_string()
    } else {
        format!("{trimmed}.exe")
    }
}

fn normalized_process_name(process_name: &str) -> String {
    let trimmed = process_name.trim();
    let lower = trimmed.to_ascii_lowercase();
    lower.strip_suffix(".exe").unwrap_or(&lower).to_string()
}

fn compact_process_identity(process_name: &str) -> String {
    compact_text_identity(&normalized_process_name(process_name))
}

fn compact_text_identity(value: &str) -> String {
    value
        .chars()
        .filter(|char| char.is_ascii_alphanumeric())
        .map(|char| char.to_ascii_lowercase())
        .collect()
}

#[cfg(windows)]
fn platform_get_app_icon(exe_path: &str) -> Option<String> {
    use std::ffi::OsStr;
    use std::mem;
    use std::os::windows::ffi::OsStrExt;
    use winapi::ctypes::c_void;
    use winapi::shared::guiddef::GUID;
    use winapi::shared::minwindef::UINT;
    use winapi::shared::windef::HICON;
    use winapi::um::libloaderapi::{FreeLibrary, GetProcAddress, LoadLibraryW};
    use winapi::um::shellapi::{SHGetFileInfoW, SHFILEINFOW, SHGFI_SYSICONINDEX};
    use winapi::um::wingdi::{
        CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, SelectObject, BITMAPINFO,
        BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS,
    };
    use winapi::um::winuser::{DestroyIcon, DrawIconEx};

    // Render at 64×64 — looks sharp even on HiDPI, keeps PNG small
    const SIZE: i32 = 64;
    const DI_NORMAL: UINT = 0x0003;
    const SHIL_JUMBO: i32 = 4;
    const ILD_TRANSPARENT: UINT = 0x00000001;

    // IImageList IID: {46EB5926-582E-4017-9FDF-E8998DAA0950}
    let iid_imagelist = GUID {
        Data1: 0x46EB5926,
        Data2: 0x582E,
        Data3: 0x4017,
        Data4: [0x9F, 0xDF, 0xE8, 0x99, 0x8D, 0xAA, 0x09, 0x50],
    };

    unsafe {
        let wide: Vec<u16> = OsStr::new(exe_path)
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();

        // Step 1: get the system image list icon index (no HICON allocated yet)
        let mut sfinfo: SHFILEINFOW = mem::zeroed();
        let ok = SHGetFileInfoW(
            wide.as_ptr(),
            0,
            &mut sfinfo,
            mem::size_of::<SHFILEINFOW>() as UINT,
            SHGFI_SYSICONINDEX,
        );
        if ok == 0 {
            return None;
        }
        let icon_index = sfinfo.iIcon as i32;

        // Step 2: get the SHIL_JUMBO (256×256) image list via SHGetImageList
        let shell32_name: Vec<u16> = OsStr::new("shell32.dll")
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();
        let shell32 = LoadLibraryW(shell32_name.as_ptr());
        if shell32.is_null() {
            return None;
        }
        let fn_ptr = GetProcAddress(shell32, c"SHGetImageList".as_ptr());
        if fn_ptr.is_null() {
            FreeLibrary(shell32);
            return None;
        }

        // HRESULT SHGetImageList(int iImageList, REFIID riid, void **ppvObj)
        type SHGetImageListFn =
            unsafe extern "system" fn(i32, *const GUID, *mut *mut c_void) -> i32;
        let sh_get_image_list: SHGetImageListFn = mem::transmute(fn_ptr);

        let mut image_list: *mut c_void = std::ptr::null_mut();
        let hr = sh_get_image_list(SHIL_JUMBO, &iid_imagelist, &mut image_list);
        FreeLibrary(shell32);
        if hr < 0 || image_list.is_null() {
            return None;
        }

        // Step 3: call IImageList::GetIcon via vtable
        // IUnknown: 0=QueryInterface, 1=AddRef, 2=Release
        // IImageList: 3=Add, 4=ReplaceIcon, 5=SetOverlayImage, 6=Replace,
        //             7=AddMasked, 8=Draw, 9=Remove, 10=GetIcon
        type GetIconFn = unsafe extern "system" fn(*mut c_void, i32, UINT, *mut HICON) -> i32;
        type ReleaseFn = unsafe extern "system" fn(*mut c_void) -> u32;

        let vtable = *(image_list as *mut *mut *const ());
        let get_icon: GetIconFn = mem::transmute(*vtable.add(10));
        let release: ReleaseFn = mem::transmute(*vtable.add(2));

        let mut hicon: HICON = std::ptr::null_mut();
        let hr2 = get_icon(image_list, icon_index, ILD_TRANSPARENT, &mut hicon);
        release(image_list);

        if hr2 < 0 || hicon.is_null() {
            return None;
        }

        // Step 4: render HICON into a SIZE×SIZE DIB
        let mem_dc = CreateCompatibleDC(std::ptr::null_mut());
        if mem_dc.is_null() {
            DestroyIcon(hicon);
            return None;
        }

        let mut bmi: BITMAPINFO = mem::zeroed();
        bmi.bmiHeader.biSize = mem::size_of::<BITMAPINFOHEADER>() as u32;
        bmi.bmiHeader.biWidth = SIZE;
        bmi.bmiHeader.biHeight = -SIZE;
        bmi.bmiHeader.biPlanes = 1;
        bmi.bmiHeader.biBitCount = 32;
        bmi.bmiHeader.biCompression = BI_RGB;

        let mut bits_ptr: *mut c_void = std::ptr::null_mut();
        let hbm = CreateDIBSection(
            mem_dc,
            &bmi,
            DIB_RGB_COLORS,
            &mut bits_ptr,
            std::ptr::null_mut(),
            0,
        );
        if hbm.is_null() || bits_ptr.is_null() {
            DeleteDC(mem_dc);
            DestroyIcon(hicon);
            return None;
        }

        let pixel_count = (SIZE * SIZE) as usize;
        std::ptr::write_bytes(bits_ptr as *mut u8, 0, pixel_count * 4);

        let prev = SelectObject(mem_dc, hbm as _);
        DrawIconEx(
            mem_dc,
            0,
            0,
            hicon,
            SIZE,
            SIZE,
            0,
            std::ptr::null_mut(),
            DI_NORMAL,
        );

        let bgra = std::slice::from_raw_parts(bits_ptr as *const u8, pixel_count * 4);

        // BGRA → RGBA
        let mut rgba = Vec::with_capacity(pixel_count * 4);
        for px in bgra.chunks_exact(4) {
            rgba.push(px[2]);
            rgba.push(px[1]);
            rgba.push(px[0]);
            rgba.push(px[3]);
        }

        SelectObject(mem_dc, prev);
        DeleteObject(hbm as _);
        DeleteDC(mem_dc);
        DestroyIcon(hicon);

        let rgba = normalize_icon_rgba(&rgba, SIZE as usize, SIZE as usize);
        encode_rgba_png_base64(&rgba, SIZE as u32, SIZE as u32)
    }
}

#[cfg(not(windows))]
fn platform_get_app_icon(_exe_path: &str) -> Option<String> {
    None
}

#[cfg(windows)]
fn platform_pick_app_executable() -> Result<Option<String>, String> {
    let script = r#"
[Console]::OutputEncoding = [System.Text.Encoding]::UTF8
$OutputEncoding = [System.Text.Encoding]::UTF8
Add-Type -AssemblyName System.Windows.Forms
$dialog = New-Object System.Windows.Forms.OpenFileDialog
$dialog.Title = 'Выберите приложение или ярлык'
$dialog.Filter = 'Приложения и ярлыки (*.exe;*.lnk)|*.exe;*.lnk|Приложения (*.exe)|*.exe|Ярлыки (*.lnk)|*.lnk|Все файлы (*.*)|*.*'
$dialog.Multiselect = $false
if ($dialog.ShowDialog() -eq [System.Windows.Forms.DialogResult]::OK) {
  $selected = $dialog.FileName
  if ([System.IO.Path]::GetExtension($selected).Equals('.lnk', [System.StringComparison]::OrdinalIgnoreCase)) {
    try {
      $shell = New-Object -ComObject WScript.Shell
      $shortcut = $shell.CreateShortcut($selected)
      if ($shortcut.TargetPath) {
        $selected = $shortcut.TargetPath
      }
    } catch {}
  }
  [Console]::Out.Write($selected)
}
"#;

    let output = hidden_output_command("powershell")
        .arg("-NoProfile")
        .arg("-ExecutionPolicy")
        .arg("Bypass")
        .arg("-STA")
        .arg("-Command")
        .arg(script)
        .output()
        .map_err(|e| format!("Не удалось открыть выбор приложения: {e}"))?;

    if !output.status.success() {
        return Err("Не удалось открыть выбор приложения".into());
    }

    let selected = String::from_utf8_lossy(&output.stdout).trim().to_string();
    Ok(if selected.is_empty() {
        None
    } else {
        Some(selected)
    })
}

#[cfg(not(windows))]
fn platform_pick_app_executable() -> Result<Option<String>, String> {
    Ok(None)
}

fn sanitize_export_file_name(file_name: &str) -> String {
    let mut cleaned = file_name
        .trim()
        .chars()
        .map(|ch| {
            if ch.is_control() || matches!(ch, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*')
            {
                '_'
            } else {
                ch
            }
        })
        .collect::<String>();

    cleaned = cleaned.trim_matches(&[' ', '.'][..]).to_string();
    if cleaned.is_empty() {
        cleaned = "nimbo-app-rules.json".into();
    }
    if !cleaned.to_ascii_lowercase().ends_with(".json") {
        cleaned.push_str(".json");
    }
    cleaned
}

#[cfg(windows)]
fn platform_pick_app_rules_export_path(default_file_name: &str) -> Result<Option<PathBuf>, String> {
    let default_file_name = default_file_name.replace('\'', "''");
    let script = r#"
[Console]::OutputEncoding = [System.Text.Encoding]::UTF8
$OutputEncoding = [System.Text.Encoding]::UTF8
Add-Type -AssemblyName System.Windows.Forms
$dialog = New-Object System.Windows.Forms.SaveFileDialog
$dialog.Title = 'Экспорт правил приложений'
$dialog.Filter = 'JSON (*.json)|*.json|Все файлы (*.*)|*.*'
$dialog.DefaultExt = 'json'
$dialog.AddExtension = $true
$dialog.OverwritePrompt = $true
$dialog.FileName = '__NIMBO_DEFAULT_FILE_NAME__'
if ($dialog.ShowDialog() -eq [System.Windows.Forms.DialogResult]::OK) {
  [Console]::Out.Write($dialog.FileName)
}
"#
    .replace("__NIMBO_DEFAULT_FILE_NAME__", &default_file_name);

    let output = hidden_output_command("powershell")
        .arg("-NoProfile")
        .arg("-ExecutionPolicy")
        .arg("Bypass")
        .arg("-STA")
        .arg("-Command")
        .arg(script)
        .output()
        .map_err(|e| format!("Не удалось открыть экспорт правил приложений: {e}"))?;

    if !output.status.success() {
        return Err("Не удалось открыть экспорт правил приложений".into());
    }

    let selected = String::from_utf8_lossy(&output.stdout).trim().to_string();
    Ok(if selected.is_empty() {
        None
    } else {
        Some(PathBuf::from(selected))
    })
}

#[cfg(windows)]
fn platform_pick_app_rules_import_path() -> Result<Option<PathBuf>, String> {
    let script = r#"
[Console]::OutputEncoding = [System.Text.Encoding]::UTF8
$OutputEncoding = [System.Text.Encoding]::UTF8
Add-Type -AssemblyName System.Windows.Forms
$dialog = New-Object System.Windows.Forms.OpenFileDialog
$dialog.Title = 'Импорт правил приложений'
$dialog.Filter = 'JSON (*.json)|*.json|Все файлы (*.*)|*.*'
$dialog.CheckFileExists = $true
if ($dialog.ShowDialog() -eq [System.Windows.Forms.DialogResult]::OK) {
  [Console]::Out.Write($dialog.FileName)
}
"#;

    let output = hidden_output_command("powershell")
        .arg("-NoProfile")
        .arg("-ExecutionPolicy")
        .arg("Bypass")
        .arg("-STA")
        .arg("-Command")
        .arg(script)
        .output()
        .map_err(|e| format!("Не удалось открыть импорт правил приложений: {e}"))?;

    if !output.status.success() {
        return Err("Не удалось открыть импорт правил приложений".into());
    }

    let selected = String::from_utf8_lossy(&output.stdout).trim().to_string();
    Ok(if selected.is_empty() {
        None
    } else {
        Some(PathBuf::from(selected))
    })
}

#[cfg(not(windows))]
fn platform_pick_app_rules_import_path() -> Result<Option<PathBuf>, String> {
    Ok(None)
}

#[cfg(not(windows))]
fn platform_pick_app_rules_export_path(default_file_name: &str) -> Result<Option<PathBuf>, String> {
    let dir = nimbo_data_dir()?.join("exports");
    std::fs::create_dir_all(&dir).map_err(|e| format!("Не удалось создать папку экспорта: {e}"))?;
    Ok(Some(dir.join(default_file_name)))
}

fn normalize_icon_rgba(rgba: &[u8], width: usize, height: usize) -> Vec<u8> {
    const ALPHA_THRESHOLD: u8 = 8;
    const PADDING: usize = 4;

    if width == 0 || height == 0 || rgba.len() < width * height * 4 {
        return rgba.to_vec();
    }

    let mut min_x = width;
    let mut min_y = height;
    let mut max_x = 0usize;
    let mut max_y = 0usize;
    let mut found = false;

    for y in 0..height {
        for x in 0..width {
            let alpha = rgba[(y * width + x) * 4 + 3];
            if alpha > ALPHA_THRESHOLD {
                min_x = min_x.min(x);
                min_y = min_y.min(y);
                max_x = max_x.max(x);
                max_y = max_y.max(y);
                found = true;
            }
        }
    }

    if !found {
        return rgba.to_vec();
    }

    let crop_w = max_x - min_x + 1;
    let crop_h = max_y - min_y + 1;
    let target = width.min(height).saturating_sub(PADDING * 2).max(1);
    let scale = target as f32 / crop_w.max(crop_h) as f32;
    let dst_w = ((crop_w as f32 * scale).round() as usize).clamp(1, width);
    let dst_h = ((crop_h as f32 * scale).round() as usize).clamp(1, height);
    let dst_x = (width - dst_w) / 2;
    let dst_y = (height - dst_h) / 2;
    let mut out = vec![0u8; width * height * 4];

    for y in 0..dst_h {
        for x in 0..dst_w {
            let src_x = min_x as f32 + ((x as f32 + 0.5) * crop_w as f32 / dst_w as f32) - 0.5;
            let src_y = min_y as f32 + ((y as f32 + 0.5) * crop_h as f32 / dst_h as f32) - 0.5;
            let px = sample_rgba_bilinear(rgba, width, height, src_x, src_y);
            let out_idx = ((dst_y + y) * width + dst_x + x) * 4;
            out[out_idx..out_idx + 4].copy_from_slice(&px);
        }
    }

    out
}

fn sample_rgba_bilinear(rgba: &[u8], width: usize, height: usize, x: f32, y: f32) -> [u8; 4] {
    let x = x.clamp(0.0, (width - 1) as f32);
    let y = y.clamp(0.0, (height - 1) as f32);
    let x0 = x.floor() as usize;
    let y0 = y.floor() as usize;
    let x1 = (x0 + 1).min(width - 1);
    let y1 = (y0 + 1).min(height - 1);
    let tx = x - x0 as f32;
    let ty = y - y0 as f32;
    let mut out = [0u8; 4];

    for channel in 0..4 {
        let c00 = rgba[(y0 * width + x0) * 4 + channel] as f32;
        let c10 = rgba[(y0 * width + x1) * 4 + channel] as f32;
        let c01 = rgba[(y1 * width + x0) * 4 + channel] as f32;
        let c11 = rgba[(y1 * width + x1) * 4 + channel] as f32;
        let top = c00 + (c10 - c00) * tx;
        let bottom = c01 + (c11 - c01) * tx;
        out[channel] = (top + (bottom - top) * ty).round().clamp(0.0, 255.0) as u8;
    }

    out
}

fn encode_rgba_png_base64(rgba: &[u8], width: u32, height: u32) -> Option<String> {
    use png::{BitDepth, ColorType, Encoder};
    let mut buf = Vec::new();
    {
        let mut enc = Encoder::new(&mut buf, width, height);
        enc.set_color(ColorType::Rgba);
        enc.set_depth(BitDepth::Eight);
        let mut writer = enc.write_header().ok()?;
        writer.write_image_data(rgba).ok()?;
    }
    Some(format!("data:image/png;base64,{}", simple_base64(&buf)))
}

fn cache_key(value: &str) -> String {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    value.hash(&mut hasher);
    format!("{:016x}", hasher.finish())
}

fn cleanup_subscription_logo_cache(cache_dir: &Path, keep_file: &Path) {
    let Ok(entries) = std::fs::read_dir(cache_dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path == keep_file {
            continue;
        }
        if path.extension().and_then(|value| value.to_str()) == Some("txt") {
            let _ = std::fs::remove_file(path);
        }
    }
}

fn subscription_logo_mime(content_type: Option<&str>, bytes: &[u8]) -> Option<&'static str> {
    let declared = content_type
        .and_then(|value| value.split(';').next())
        .map(str::trim)
        .unwrap_or("")
        .to_ascii_lowercase();
    match declared.as_str() {
        "image/png" => return Some("image/png"),
        "image/jpeg" | "image/jpg" => return Some("image/jpeg"),
        "image/webp" => return Some("image/webp"),
        "image/gif" => return Some("image/gif"),
        "image/svg+xml" => return Some("image/svg+xml"),
        "image/avif" => return Some("image/avif"),
        "image/bmp" => return Some("image/bmp"),
        "image/x-icon" | "image/vnd.microsoft.icon" => return Some("image/x-icon"),
        _ => {}
    }

    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        return Some("image/png");
    }
    if bytes.starts_with(b"\xff\xd8\xff") {
        return Some("image/jpeg");
    }
    if bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a") {
        return Some("image/gif");
    }
    if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        return Some("image/webp");
    }
    if bytes.len() >= 12 && &bytes[4..12] == b"ftypavif" {
        return Some("image/avif");
    }
    if bytes.starts_with(b"BM") {
        return Some("image/bmp");
    }
    if bytes.starts_with(b"\0\0\x01\0") {
        return Some("image/x-icon");
    }
    let prefix = std::str::from_utf8(&bytes[..bytes.len().min(256)])
        .ok()?
        .trim_start()
        .to_ascii_lowercase();
    if prefix.starts_with("<svg") || (prefix.starts_with("<?xml") && prefix.contains("<svg")) {
        return Some("image/svg+xml");
    }

    None
}

fn simple_base64(data: &[u8]) -> String {
    const T: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    for c in data.chunks(3) {
        let b0 = c[0] as usize;
        let b1 = if c.len() > 1 { c[1] as usize } else { 0 };
        let b2 = if c.len() > 2 { c[2] as usize } else { 0 };
        out.push(T[b0 >> 2] as char);
        out.push(T[((b0 & 3) << 4) | (b1 >> 4)] as char);
        out.push(if c.len() > 1 {
            T[((b1 & 15) << 2) | (b2 >> 6)] as char
        } else {
            '='
        });
        out.push(if c.len() > 2 { T[b2 & 63] as char } else { '=' });
    }
    out
}

pub async fn reapply_runtime_config(app: AppHandle, state: &AppState) -> Result<bool, String> {
    let snapshot = state.snapshot();
    if !snapshot.connected {
        return Ok(false);
    }
    let Some(server_id) = snapshot.active_server_id.clone() else {
        return Ok(false);
    };
    let _operation = CONNECTION_OPERATION.lock().await;
    let session = state.session_snapshot();
    preflight_server_connection(&app, &session, &server_id)?;
    if let Err(error) =
        connect_server_inner(app, state, server_id, session.core_profiles.preferred_core).await
    {
        let _ = stop_runtime(state);
        let _ = state.mutate(|s| {
            s.connected = false;
            s.connected_at = None;
        });
        return Err(error);
    }
    Ok(true)
}

pub fn set_app_proxy_rules(
    state: &AppState,
    rules: Vec<AppProxyRule>,
) -> Result<PersistedState, String> {
    let cleaned = rules
        .into_iter()
        .filter_map(|mut rule| {
            rule.id = rule.id.trim().to_string();
            rule.name = rule.name.trim().to_string();
            rule.executable_path = rule.executable_path.trim().to_string();
            if rule.id.is_empty() || rule.executable_path.is_empty() {
                return None;
            }
            if rule.name.is_empty() {
                rule.name = executable_name(&rule.executable_path);
            }
            Some(rule)
        })
        .collect::<Vec<_>>();

    let mut seen = HashMap::<String, usize>::new();
    let mut deduped: Vec<AppProxyRule> = Vec::with_capacity(cleaned.len());
    for rule in cleaned {
        let key = canonical_app_rule_key(&rule.executable_path);
        if key.is_empty() {
            continue;
        }
        if let Some(&index) = seen.get(&key) {
            deduped[index] = rule;
        } else {
            seen.insert(key, deduped.len());
            deduped.push(rule);
        }
    }

    state
        .mutate(|s| s.app_proxy_rules = deduped)
        .map_err(|e| format!("Не удалось сохранить правила приложений: {e}"))?;
    Ok(state.snapshot())
}

pub async fn set_connection_mode(
    app: AppHandle,
    state: &AppState,
    mode: ConnectionMode,
) -> Result<PersistedState, String> {
    let _operation = CONNECTION_OPERATION.lock().await;
    let snapshot = state.session_snapshot();
    if snapshot.connection_mode == mode {
        return Ok(state.snapshot());
    }

    if !snapshot.connected {
        state
            .mutate(|s| s.connection_mode = mode)
            .map_err(|e| format!("Не удалось сохранить режим подключения: {e}"))?;
        return Ok(state.snapshot());
    }

    if snapshot.core_profiles.active_profile_id.is_some() {
        return Err("DISCONNECT_BEFORE_CORE_CHANGE".into());
    }
    let server_id = snapshot
        .active_server_id
        .clone()
        .ok_or_else(|| "Активный сервер для переподключения не найден".to_string())?;

    preflight_server_connection(&app, &snapshot, &server_id)?;

    if mode.uses_tun() {
        let status = ensure_tun_dependencies(&app)
            .await
            .map_err(|e| format!("Новый режим не применён: не удалось подготовить TUN: {e}"))?;
        if !status.installed {
            return Err(format!("Новый режим не применён: {}", status.message));
        }
        if tun_requires_local_elevation() && !is_running_as_admin() {
            return Err(
                "Новый режим не применён: для TUN перезапусти Nimbo от имени администратора."
                    .into(),
            );
        }
    }

    CONNECTION_INTENT.fetch_add(1, Ordering::SeqCst);
    disconnect_server_inner(app.clone(), state).await?;
    state
        .mutate(|s| s.connection_mode = mode)
        .map_err(|e| format!("Не удалось сохранить режим подключения: {e}"))?;

    let result = connect_server_inner(
        app.clone(),
        state,
        server_id,
        snapshot.core_profiles.preferred_core,
    )
    .await;
    if result.is_err() {
        let _ = stop_runtime(state);
        let _ = state.mutate(|s| {
            s.connected = false;
            s.connected_at = None;
        });
    }
    let _ = app.refresh_tray();
    result.map_err(|e| format!("Режим подключения сохранён, но переподключиться не удалось: {e}"))
}

pub fn get_tun_status(app: AppHandle) -> Result<TunInstallStatus, String> {
    tun_status(&app)
}

pub async fn install_tun(app: AppHandle) -> Result<TunInstallStatus, String> {
    ensure_tun_dependencies(&app).await?;
    tun_status(&app)
}

pub fn restart_as_admin(app: AppHandle) -> Result<(), String> {
    relaunch_as_admin()?;
    app.exit(0);
    Ok(())
}

pub fn set_proxy_settings(
    state: &AppState,
    settings: ProxySettingsPatch,
) -> Result<PersistedState, String> {
    state
        .mutate(|s| {
            if let Some(username) = settings.socks_username {
                let username = username.trim();
                if !username.is_empty() {
                    s.socks_username = username.to_string();
                }
            }
            if let Some(password) = settings.socks_password {
                let password = password.trim();
                if !password.is_empty() {
                    s.socks_password = password.to_string();
                }
            }
            if let Some(require) = settings.require_socks_auth {
                s.require_socks_auth = require;
            }
            if let Some(block) = settings.block_socks_udp {
                s.block_socks_udp = block;
            }
            s.normalize_runtime_defaults();
        })
        .map_err(|e| format!("Не удалось сохранить настройки прокси: {e}"))?;
    Ok(state.snapshot())
}

/// Test named subscription routes in disposable cores. No reconnects, changes
/// to the user's routes, or measurements through an already running Nimbo VPN.
pub async fn gaming_check(
    app: AppHandle,
    ids: Vec<String>,
    cancel: std::sync::Arc<std::sync::atomic::AtomicBool>,
    on_baseline: impl FnOnce(crate::gaming::Sample) + Send,
    on_result: impl Fn(String, Option<crate::gaming::Sample>) + Send + Sync,
) -> Result<(), String> {
    let state = app.state();
    let intent = CONNECTION_INTENT.load(Ordering::SeqCst);
    let snap = state.snapshot();
    if snap.connected || ids.len() > 12 || ids.is_empty() {
        return Err("Gaming test requires 1–12 servers and a disconnected session".into());
    }
    let target = crate::gaming::target().await?;
    if let Ok(baseline) = crate::gaming::sample(target).await {
        if cancel.load(Ordering::Relaxed) || intent != CONNECTION_INTENT.load(Ordering::SeqCst) {
            return Err("CONNECTION_CANCELLED".into());
        }
        on_baseline(baseline);
    }
    let binary = ensure_xray_binary(&app).await?;
    let parent = nimbo_data_dir()?.join("diagnostics");
    let valid =
        || !cancel.load(Ordering::Relaxed) && intent == CONNECTION_INTENT.load(Ordering::SeqCst);
    let mut tasks = tokio::task::JoinSet::new();
    for batch in ids.chunks(4) {
        if !valid() {
            return Err("CONNECTION_CANCELLED".into());
        }
        for id in batch {
            let Some(server) = find_server(&snap, id) else {
                on_result(id.clone(), None);
                continue;
            };
            if is_sidecar_protocol(&server.protocol)
                || (server
                    .xray_json_template_uuid
                    .as_deref()
                    .is_some_and(|k| !k.trim().is_empty())
                    && diagnostic_template_for(&snap, &server).is_none())
            {
                on_result(id.clone(), None);
                continue;
            }
            let template = diagnostic_transport_template(&snap, &server);
            let identity = diagnostic_identity(&snap, &server);
            let (id, bin, dir) = (id.clone(), binary.clone(), parent.clone());
            tasks.spawn(async move {
                let test = crate::diagnostics::gaming_sample(server, template, &bin, &dir, target);
                let result = tokio::time::timeout(std::time::Duration::from_secs(8), test)
                    .await
                    .ok()
                    .and_then(Result::ok);
                (id, identity, result)
            });
        }
        while !tasks.is_empty() {
            tokio::select! {
                _ = tokio::time::sleep(std::time::Duration::from_millis(100)) => {},
                Some(r) = tasks.join_next() => {
                    let (id, identity, value) = r.map_err(|_| "Game probe interrupted")?;
                    let current = state.snapshot();
                    let now = find_server(&current, &id)
                        .and_then(|s| diagnostic_identity(&current, &s));
                    if current.connected || !valid() || identity.is_none() || now != identity {
                        return Err("CONNECTION_CANCELLED".into());
                    }
                    on_result(id, value);
                }
            }
            if !valid() {
                return Err("CONNECTION_CANCELLED".into());
            }
        }
    }
    Ok(())
}

pub async fn ping_server(
    app: AppHandle,
    state: &AppState,
    server_id: String,
) -> Result<ServerPing, String> {
    let snap = state.snapshot();
    let Some(server) = find_server(&snap, &server_id) else {
        return Err("Сервер не найден в подписках".into());
    };
    Ok(measure_server_latency(&app, state, &snap, &server, true).await)
}

pub async fn ping_servers(
    app: AppHandle,
    state: &AppState,
    server_ids: Vec<String>,
) -> Result<Vec<ServerPing>, String> {
    ping_servers_with_progress(app, state, server_ids, |_| {}).await
}

pub async fn ping_servers_with_progress(
    app: AppHandle,
    state: &AppState,
    server_ids: Vec<String>,
    on_progress: impl Fn(ServerPing) + Send + Sync + 'static,
) -> Result<Vec<ServerPing>, String> {
    let snap = state.snapshot();
    let mut seen = HashSet::new();
    let ids: Vec<_> = server_ids
        .into_iter()
        .filter(|id| seen.insert(id.clone()))
        .collect();
    let batch_intent = PING_INTENT.load(Ordering::SeqCst);
    let conn_intent = CONNECTION_INTENT.load(Ordering::SeqCst);
    let protocol = normalize_latency_protocol(&snap.preferences.latency_protocol);
    let timeout_ms = normalize_latency_timeout_ms(snap.preferences.latency_timeout_ms);
    let test_url = normalize_latency_test_url(&snap.preferences.latency_test_url);
    let context = crate::auto_route::probe_context(state, &snap);

    let mut out = Vec::with_capacity(ids.len());
    let mut pending_persist: Vec<(String, Option<u64>)> = Vec::with_capacity(12);
    let on_progress = std::sync::Arc::new(on_progress);

    let flush_persist = |buf: &mut Vec<(String, Option<u64>)>| {
        if buf.is_empty() {
            return;
        }
        let _ = state.mutate(|saved| {
            if !same_latency_settings(&saved.preferences, &snap.preferences)
                || CONNECTION_INTENT.load(Ordering::SeqCst) != conn_intent
                || PING_INTENT.load(Ordering::SeqCst) != batch_intent
            {
                return;
            }
            for (sid, ms_opt) in buf.iter() {
                if let Some(ms) = ms_opt {
                    saved.server_pings.insert(sid.clone(), *ms);
                } else {
                    saved.server_pings.remove(sid);
                }
            }
        });
        buf.clear();
    };

    if protocol == "nimbo" {
        let mut batchable: Vec<(nimbo_subscription::Server, Option<serde_json::Value>)> =
            Vec::new();
        let mut fallback_ids: Vec<String> = Vec::new();
        for id in &ids {
            let Some(server) = find_server(&snap, id) else {
                let failure = ping_failure(id, "Server not found");
                on_progress(failure.clone());
                out.push(failure);
                continue;
            };
            let template = diagnostic_template_for(&snap, &server).cloned();
            let missing_tpl = !is_sidecar_protocol(&server.protocol)
                && server
                    .xray_json_template_uuid
                    .as_deref()
                    .is_some_and(|key| !key.trim().is_empty())
                && template.is_none();
            if missing_tpl {
                let failure = ping_failure(
                    &server.id,
                    "Selected node template unavailable; refresh subscription",
                );
                pending_persist.push((server.id.clone(), None));
                on_progress(failure.clone());
                out.push(failure);
                continue;
            }
            let has_full_template = diagnostic_transport_template(&snap, &server)
                .as_ref()
                .and_then(|v| v.get("outbounds"))
                .is_some();
            if !is_sidecar_protocol(&server.protocol) && !has_full_template {
                batchable.push((
                    server.clone(),
                    diagnostic_transport_template(&snap, &server),
                ));
            } else {
                fallback_ids.push(id.clone());
            }
        }

        if !batchable.is_empty() {
            let parent = nimbo_data_dir().map(|p| p.join("diagnostics"));
            let xray_res = ensure_xray_binary(&app).await;
            if let (Ok(parent), Ok(xray)) = (parent, xray_res) {
                let binaries = crate::diagnostics::Binaries {
                    xray,
                    awg: None,
                    naive: None,
                    trusttunnel: None,
                };
                for chunk in batchable.chunks(10) {
                    if PING_INTENT.load(Ordering::SeqCst) != batch_intent {
                        break;
                    }
                    let results_map =
                        std::sync::Arc::new(std::sync::Mutex::new(Vec::<ServerPing>::new()));
                    let completed_ids =
                        std::sync::Arc::new(std::sync::Mutex::new(HashSet::<String>::new()));
                    let snap_clone = snap.clone();
                    let state_ref = state;
                    let valid: std::sync::Arc<dyn Fn() -> bool + Send + Sync> = {
                        // Poll atomic intent flags for fast zero-lock cancellation.
                        std::sync::Arc::new(move || {
                            PING_INTENT.load(Ordering::SeqCst) == batch_intent
                                && CONNECTION_INTENT.load(Ordering::SeqCst) == conn_intent
                        })
                    };
                    let on_progress_clone = on_progress.clone();
                    let results_ref = results_map.clone();
                    let completed_ref = completed_ids.clone();
                    let batch_res = crate::diagnostics::measure_batch(
                        chunk.to_vec(),
                        &binaries,
                        &parent,
                        &test_url,
                        timeout_ms,
                        valid,
                        &move |server_id, res| {
                            if let Ok(mut set) = completed_ref.lock() {
                                set.insert(server_id.clone());
                            }
                            let ping = match res {
                                Ok(ms) => ServerPing {
                                    server_id,
                                    latency_ms: Some(ms),
                                    error: None,
                                },
                                Err(error) => ping_failure(&server_id, &error),
                            };
                            on_progress_clone(ping.clone());
                            if let Ok(mut list) = results_ref.lock() {
                                list.push(ping);
                            }
                        },
                    )
                    .await;

                    if let Ok(list) = results_map.lock() {
                        for item in list.iter() {
                            if let Some(srv) = find_server(&snap_clone, &item.server_id) {
                                if let Some(cfg) = diagnostic_identity(&snap_clone, &srv) {
                                    results_state_record_evidence(
                                        state_ref,
                                        &srv.id,
                                        context.clone(),
                                        cfg,
                                        item.latency_ms,
                                        conn_intent,
                                        batch_intent,
                                    );
                                }
                            }
                            pending_persist.push((item.server_id.clone(), item.latency_ms));
                            out.push(item.clone());
                        }
                    }
                    if pending_persist.len() >= 10 {
                        flush_persist(&mut pending_persist);
                    }
                    if batch_res.is_err() && PING_INTENT.load(Ordering::SeqCst) == batch_intent {
                        if let Ok(done_set) = completed_ids.lock() {
                            for (srv, _) in chunk {
                                if !done_set.contains(&srv.id) {
                                    fallback_ids.push(srv.id.clone());
                                }
                            }
                        }
                    }
                }
            } else {
                fallback_ids.extend(batchable.into_iter().map(|(s, _)| s.id));
            }
        }

        for chunk in fallback_ids.chunks(6) {
            if PING_INTENT.load(Ordering::SeqCst) != batch_intent {
                break;
            }
            let measure = |index: usize| {
                let state = &*state;
                let snap = &snap;
                let app = &app;
                let on_progress = on_progress.clone();
                async move {
                    let id = chunk.get(index)?;
                    let res = match find_server(snap, id) {
                        Some(server) => {
                            measure_server_latency(app, state, snap, &server, false).await
                        }
                        None => ping_failure(id, "Server not found"),
                    };
                    on_progress(res.clone());
                    Some(res)
                }
            };
            let (a, b, c, d, e, f) = tokio::join!(
                measure(0),
                measure(1),
                measure(2),
                measure(3),
                measure(4),
                measure(5)
            );
            for item in [a, b, c, d, e, f].into_iter().flatten() {
                pending_persist.push((item.server_id.clone(), item.latency_ms));
                out.push(item);
            }
            if pending_persist.len() >= 10 {
                flush_persist(&mut pending_persist);
            }
        }
    } else {
        // Bounded concurrency for non-nimbo pings without sharing a result between different IDs.
        for chunk in ids.chunks(6) {
            if PING_INTENT.load(Ordering::SeqCst) != batch_intent {
                break; // Queued nodes were not measured; never erase their saved values.
            }
            let measure = |index: usize| {
                let state = &*state;
                let snap = &snap;
                let app = &app;
                let on_progress = on_progress.clone();
                async move {
                    let id = chunk.get(index)?;
                    let res = match find_server(snap, id) {
                        Some(server) => {
                            measure_server_latency(app, state, snap, &server, false).await
                        }
                        None => ping_failure(id, "Server not found"),
                    };
                    on_progress(res.clone());
                    Some(res)
                }
            };
            let (a, b, c, d, e, f) = tokio::join!(
                measure(0),
                measure(1),
                measure(2),
                measure(3),
                measure(4),
                measure(5)
            );
            for item in [a, b, c, d, e, f].into_iter().flatten() {
                pending_persist.push((item.server_id.clone(), item.latency_ms));
                out.push(item);
            }
            if pending_persist.len() >= 10 {
                flush_persist(&mut pending_persist);
            }
        }
    }

    flush_persist(&mut pending_persist);
    Ok(out)
}

fn results_state_record_evidence(
    state: &AppState,
    server_id: &str,
    context: crate::auto_route::ProbeContext,
    config: [u8; 32],
    latency_ms: Option<u64>,
    conn_intent: u64,
    ping_intent: u64,
) {
    state.runtime(|runtime| {
        if CONNECTION_INTENT.load(Ordering::SeqCst) == conn_intent
            && PING_INTENT.load(Ordering::SeqCst) == ping_intent
        {
            crate::auto_route::evidence::record(
                &mut runtime.auto_route_evidence,
                server_id.to_string(),
                crate::auto_route::evidence::Sample {
                    context,
                    config,
                    at: std::time::Instant::now(),
                    latency_ms,
                },
            );
        }
    });
}

pub fn cancel_pings() {
    let revision = PING_INTENT.fetch_add(1, Ordering::SeqCst) + 1;
    PING_CANCEL.send_replace(revision);
}

pub(crate) fn ping_generation() -> u64 {
    PING_INTENT.load(Ordering::SeqCst)
}

fn same_latency_settings(a: &AppPreferences, b: &AppPreferences) -> bool {
    a.latency_protocol == b.latency_protocol
        && a.latency_test_url == b.latency_test_url
        && a.latency_timeout_ms == b.latency_timeout_ms
}

fn ping_failure(server_id: &str, error: &str) -> ServerPing {
    ServerPing {
        server_id: server_id.into(),
        latency_ms: None,
        error: Some(error.into()),
    }
}

fn verified_ping_route(
    state: &AppState,
    snap: &PersistedState,
    server_id: &str,
) -> Option<crate::latency::PingRoute> {
    if CONNECTION_OPERATION.try_lock().is_err() {
        return None;
    }
    let config = find_server(snap, server_id).and_then(|node| diagnostic_identity(snap, &node))?;
    state.runtime(|runtime| {
        if runtime.ping_config_identity != Some(config) {
            return None;
        }
        let route = runtime.ping_route.as_ref()?;
        if !route.accepts(snap.connected, snap.active_server_id.as_deref(), server_id) {
            return None;
        }
        #[allow(unused_mut)]
        let mut live = runtime
            .xray
            .as_mut()
            .is_some_and(|child| matches!(child.try_wait(), Ok(None)));
        #[cfg(target_os = "linux")]
        {
            live |= runtime.tun_session.is_some();
        }
        if live {
            Some(route.clone())
        } else {
            None
        }
    })
}

async fn measure_server_latency(
    app: &AppHandle,
    state: &AppState,
    snap: &PersistedState,
    server: &Server,
    persist_immediately: bool,
) -> ServerPing {
    // Keep the last completed sample while pending; cancellation is not a failed measurement.
    let intent = CONNECTION_INTENT.load(Ordering::SeqCst);
    let ping_intent = PING_INTENT.load(Ordering::SeqCst);
    let context = crate::auto_route::probe_context(state, snap);
    let config = diagnostic_identity(snap, server);
    let protocol = normalize_latency_protocol(&snap.preferences.latency_protocol);
    let timeout_ms = normalize_latency_timeout_ms(snap.preferences.latency_timeout_ms);
    let is_nimbo = protocol == "nimbo";
    let is_http = !is_nimbo && crate::latency::http_method(&protocol).is_some();
    let route = if is_http {
        verified_ping_route(state, snap, &server.id)
    } else {
        None
    };
    let result = if is_nimbo {
        let parent = match nimbo_data_dir() {
            Ok(path) => path.join("diagnostics"),
            Err(_) => return ping_failure(&server.id, "Diagnostic directory unavailable"),
        };
        let template = diagnostic_template_for(snap, server).cloned();
        if !is_sidecar_protocol(&server.protocol)
            && server
                .xray_json_template_uuid
                .as_deref()
                .is_some_and(|key| !key.trim().is_empty())
            && template.is_none()
        {
            return ping_failure(
                &server.id,
                "Selected node template unavailable; refresh subscription",
            );
        }
        let identity = serde_json::to_value(server).ok();
        let valid = || {
            if PING_INTENT.load(Ordering::SeqCst) != ping_intent
                || CONNECTION_INTENT.load(Ordering::SeqCst) != intent
            {
                return false;
            }
            let current = state.snapshot();
            crate::auto_route::probe_context(state, &current) == context
                && same_latency_settings(&current.preferences, &snap.preferences)
                && find_server(&current, &server.id)
                    .is_some_and(|value| serde_json::to_value(&value).ok() == identity)
                && same_diagnostic_config(&current, snap, server)
        };
        let resolve = async {
            let xray = ensure_xray_binary(app).await?;
            let _sidecars = SIDECAR_RESOLUTION.lock().await;
            let awg = if matches!(server.protocol, nimbo_subscription::Protocol::Awg(_)) {
                Some(crate::awg_runtime::binary(app)?)
            } else {
                None
            };
            let naive = if matches!(server.protocol, nimbo_subscription::Protocol::Naive(_)) {
                Some(ensure_naive_binary(app)?)
            } else {
                None
            };
            let trusttunnel = if matches!(
                server.protocol,
                nimbo_subscription::Protocol::TrustTunnel(_)
            ) {
                Some(crate::trusttunnel_runtime::binary(app)?)
            } else {
                None
            };
            Ok(crate::diagnostics::Binaries {
                xray,
                awg,
                naive,
                trusttunnel,
            })
        };
        match crate::diagnostics::measure(
            server.clone(),
            resolve,
            &parent,
            &normalize_latency_test_url(&snap.preferences.latency_test_url),
            timeout_ms,
            valid,
            diagnostic_transport_template(snap, server),
        )
        .await
        {
            Ok(ms) => ServerPing {
                server_id: server.id.clone(),
                latency_ms: Some(ms),
                error: None,
            },
            Err(error) => ping_failure(&server.id, &error),
        }
    } else if is_http {
        match route.as_ref() {
            Some(route) => {
                let url = normalize_latency_test_url(&snap.preferences.latency_test_url);
                let measurement = crate::latency::measure_http_guarded(
                    route,
                    &protocol,
                    &url,
                    timeout_ms,
                    || {
                        let current = state.snapshot();
                        CONNECTION_INTENT.load(Ordering::SeqCst) == intent
                            && PING_INTENT.load(Ordering::SeqCst) == ping_intent
                            && crate::auto_route::probe_context(state, &current) == context
                            && find_server(&current, &server.id)
                                .and_then(|node| diagnostic_identity(&current, &node))
                                == config
                            && same_latency_settings(&current.preferences, &snap.preferences)
                            && verified_ping_route(state, &current, &server.id).as_ref()
                                == Some(route)
                    },
                )
                .await;
                match measurement {
                    Ok(ms) => ServerPing {
                        server_id: server.id.clone(),
                        latency_ms: Some(ms),
                        error: None,
                    },
                    Err(error) => ping_failure(&server.id, &error),
                }
            }
            None => ping_failure(
                &server.id,
                "HTTP ping requires this server's active VPN route; connect first",
            ),
        }
    } else {
        tokio::select! {
            value = latency_ping_server(server, timeout_ms, &protocol) => value,
            _ = ping_cancelled(ping_intent) => return ping_failure(&server.id, "Ping cancelled"),
        }
    };
    let current = state.snapshot();
    let stale = CONNECTION_INTENT.load(Ordering::SeqCst) != intent
        || crate::auto_route::probe_context(state, &current) != context
        || config.is_none()
        || find_server(&current, &server.id).and_then(|node| diagnostic_identity(&current, &node))
            != config
        || PING_INTENT.load(Ordering::SeqCst) != ping_intent
        || !same_latency_settings(&current.preferences, &snap.preferences)
        || (is_nimbo
            && (!find_server(&current, &server.id).is_some_and(|value| {
                serde_json::to_value(&value).ok() == serde_json::to_value(server).ok()
            }) || !same_diagnostic_config(&current, snap, server)))
        || (is_http
            && route.is_some()
            && verified_ping_route(state, &current, &server.id) != route);
    if stale {
        // Cancellation/context replacement is not a negative route observation.
        return ping_failure(
            &server.id,
            "VPN route or ping settings changed; run the check again",
        );
    }
    if is_nimbo || (is_http && route.is_some()) {
        if let Some(config) = config {
            state.runtime(|runtime| {
                if CONNECTION_INTENT.load(Ordering::SeqCst) == intent
                    && PING_INTENT.load(Ordering::SeqCst) == ping_intent
                {
                    crate::auto_route::evidence::record(
                        &mut runtime.auto_route_evidence,
                        server.id.clone(),
                        crate::auto_route::evidence::Sample {
                            context,
                            config,
                            at: std::time::Instant::now(),
                            latency_ms: result.latency_ms,
                        },
                    );
                }
            });
        }
    }
    if persist_immediately {
        let _ = state.mutate(|saved| {
            if same_latency_settings(&saved.preferences, &snap.preferences)
                && CONNECTION_INTENT.load(Ordering::SeqCst) == intent
                && PING_INTENT.load(Ordering::SeqCst) == ping_intent
                && find_server(saved, &server.id).and_then(|node| diagnostic_identity(saved, &node))
                    == config
            {
                if let Some(ms) = result.latency_ms {
                    saved.server_pings.insert(server.id.clone(), ms);
                } else {
                    saved.server_pings.remove(&server.id);
                }
            }
        });
    }
    result
}

pub fn get_memory_usage(state: &AppState) -> MemoryUsage {
    let mut pids: Vec<u32> = Vec::new();
    state.runtime(|runtime| {
        if let Some(child) = runtime.xray.as_ref() {
            pids.push(child.id());
        }
        if let Some(child) = runtime.tun2socks.as_ref() {
            pids.push(child.id());
        }
    });
    let mut total: u64 = current_process_memory();
    for pid in pids {
        total = total.saturating_add(process_memory_by_pid(pid));
    }
    MemoryUsage { bytes: total }
}

#[cfg(windows)]
fn current_process_memory() -> u64 {
    use windows_sys::Win32::System::ProcessStatus::{
        GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS,
    };
    use windows_sys::Win32::System::Threading::GetCurrentProcess;

    unsafe {
        let handle = GetCurrentProcess();
        let mut counters: PROCESS_MEMORY_COUNTERS = std::mem::zeroed();
        let size = std::mem::size_of::<PROCESS_MEMORY_COUNTERS>() as u32;
        if GetProcessMemoryInfo(handle, &mut counters, size) != 0 {
            counters.WorkingSetSize as u64
        } else {
            0
        }
    }
}

#[cfg(windows)]
fn process_memory_by_pid(pid: u32) -> u64 {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::ProcessStatus::{
        GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS,
    };
    use windows_sys::Win32::System::Threading::{
        OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_VM_READ,
    };

    unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_VM_READ, 0, pid);
        if handle.is_null() {
            return 0;
        }
        let mut counters: PROCESS_MEMORY_COUNTERS = std::mem::zeroed();
        let size = std::mem::size_of::<PROCESS_MEMORY_COUNTERS>() as u32;
        let ok = GetProcessMemoryInfo(handle, &mut counters, size);
        CloseHandle(handle);
        if ok != 0 {
            counters.WorkingSetSize as u64
        } else {
            0
        }
    }
}

#[cfg(not(windows))]
fn current_process_memory() -> u64 {
    0
}

#[cfg(not(windows))]
fn process_memory_by_pid(_pid: u32) -> u64 {
    0
}

#[cfg(windows)]
#[derive(Debug)]
struct WindowsNetworkConnection {
    protocol: String,
    state: String,
    local_address: String,
    local_port: u16,
    remote_address: String,
    remote_port: u16,
    pid: u32,
    process_name: Option<String>,
    path: Option<String>,
}

#[derive(Debug, Clone)]
struct ActiveConnectionDecision {
    route: ActiveConnectionRoute,
    rule: String,
    server_id: Option<String>,
    server_name: Option<String>,
    server_protocol: Option<String>,
}

pub async fn list_active_connections(state: &AppState) -> Result<Vec<ActiveConnection>, String> {
    let snapshot = state.snapshot();
    if !snapshot.connected {
        return Ok(Vec::new());
    }
    let active_server = snapshot
        .active_server_id
        .as_deref()
        .and_then(|server_id| find_server(&snapshot, server_id));
    let tunnel_server_ips = state.runtime(|runtime| {
        runtime
            .tun_snapshot
            .as_ref()
            .map(|snapshot| snapshot.bypass_ips.clone())
            .unwrap_or_default()
    });

    tokio::task::spawn_blocking(move || {
        platform_active_connections(&snapshot, active_server.as_ref(), &tunnel_server_ips)
    })
    .await
    .map_err(|e| format!("Не удалось дождаться списка соединений: {e}"))?
}

#[cfg(windows)]
fn platform_active_connections(
    snapshot: &PersistedState,
    active_server: Option<&Server>,
    tunnel_server_ips: &[String],
) -> Result<Vec<ActiveConnection>, String> {
    let raw = windows_network_connections()
        .map_err(|e| format!("Не удалось получить активные соединения: {e}"))?;

    let ports = ProxyPorts::default();
    let profile_rules = xray_routing_profile_rules(snapshot, &[]);
    let app_rules = active_server
        .map(|server| combined_app_proxy_rules(snapshot, server))
        .unwrap_or_default();

    let mut out = Vec::new();
    for item in raw {
        let process = item
            .process_name
            .as_deref()
            .map(str::trim)
            .filter(|name| !name.is_empty())
            .map(process_exe_name)
            .unwrap_or_else(|| {
                if item.pid == 4 {
                    "System".into()
                } else {
                    "Unknown process".into()
                }
            });
        let process_path = item.path.as_ref().and_then(|path| {
            let trimmed = path.trim();
            (!trimmed.is_empty()).then(|| trimmed.to_string())
        });
        if should_hide_internal_connection(
            &process,
            &item.local_address,
            &item.remote_address,
            item.remote_port,
            ports,
        ) {
            continue;
        }

        let decision = classify_active_connection(
            snapshot,
            active_server,
            tunnel_server_ips,
            &app_rules,
            &profile_rules,
            &process,
            process_path.as_deref(),
            &item.remote_address,
            item.remote_port,
            ports,
        );

        let udp_endpoint = item.protocol.eq_ignore_ascii_case("udp") && item.remote_port == 0;
        out.push(ActiveConnection {
            id: format!(
                "{}:{}-{}:{}-{}",
                item.local_address,
                item.local_port,
                item.remote_address,
                item.remote_port,
                item.pid
            ),
            protocol: item.protocol.to_ascii_uppercase(),
            state: item.state,
            source: format!("{}:{}", item.local_address, item.local_port),
            destination: if udp_endpoint {
                "*".into()
            } else {
                format!("{}:{}", item.remote_address, item.remote_port)
            },
            remote_address: item.remote_address,
            remote_port: item.remote_port,
            process,
            process_path,
            pid: item.pid,
            route: decision.route,
            rule: decision.rule,
            server_id: decision.server_id,
            server_name: decision.server_name,
            server_protocol: decision.server_protocol,
        });
    }

    out.sort_by(|a, b| {
        route_sort_weight(a.route)
            .cmp(&route_sort_weight(b.route))
            .then_with(|| a.process.cmp(&b.process))
            .then_with(|| a.destination.cmp(&b.destination))
    });
    Ok(out)
}

#[cfg(windows)]
#[derive(Clone, Copy)]
enum WindowsNetworkTable {
    Tcp,
    Udp,
}

#[cfg(windows)]
fn windows_network_connections() -> Result<Vec<WindowsNetworkConnection>, String> {
    use windows_sys::Win32::NetworkManagement::IpHelper::{
        MIB_TCP6ROW_OWNER_PID, MIB_TCPROW_OWNER_PID, MIB_TCP_STATE_ESTAB, MIB_UDP6ROW_OWNER_PID,
        MIB_UDPROW_OWNER_PID,
    };

    const AF_INET: u32 = 2;
    const AF_INET6: u32 = 23;

    let mut connections = Vec::new();
    let mut errors = Vec::new();
    let mut successful_tables = 0usize;

    match windows_ip_helper_table(WindowsNetworkTable::Tcp, AF_INET) {
        Ok(buffer) => {
            successful_tables += 1;
            for row in windows_table_rows::<MIB_TCPROW_OWNER_PID>(&buffer)? {
                if row.dwState != MIB_TCP_STATE_ESTAB as u32 {
                    continue;
                }
                let remote_address = Ipv4Addr::from(row.dwRemoteAddr.to_ne_bytes());
                let remote_port = windows_network_port(row.dwRemotePort);
                if remote_address.is_unspecified() || remote_port == 0 {
                    continue;
                }
                connections.push(WindowsNetworkConnection {
                    protocol: "tcp".into(),
                    state: "Established".into(),
                    local_address: Ipv4Addr::from(row.dwLocalAddr.to_ne_bytes()).to_string(),
                    local_port: windows_network_port(row.dwLocalPort),
                    remote_address: remote_address.to_string(),
                    remote_port,
                    pid: row.dwOwningPid,
                    process_name: None,
                    path: None,
                });
            }
        }
        Err(error) => errors.push(format!("TCP/IPv4: {error}")),
    }

    match windows_ip_helper_table(WindowsNetworkTable::Tcp, AF_INET6) {
        Ok(buffer) => {
            successful_tables += 1;
            for row in windows_table_rows::<MIB_TCP6ROW_OWNER_PID>(&buffer)? {
                if row.dwState != MIB_TCP_STATE_ESTAB as u32 {
                    continue;
                }
                let remote_address = Ipv6Addr::from(row.ucRemoteAddr);
                let remote_port = windows_network_port(row.dwRemotePort);
                if remote_address.is_unspecified() || remote_port == 0 {
                    continue;
                }
                connections.push(WindowsNetworkConnection {
                    protocol: "tcp".into(),
                    state: "Established".into(),
                    local_address: Ipv6Addr::from(row.ucLocalAddr).to_string(),
                    local_port: windows_network_port(row.dwLocalPort),
                    remote_address: remote_address.to_string(),
                    remote_port,
                    pid: row.dwOwningPid,
                    process_name: None,
                    path: None,
                });
            }
        }
        Err(error) => errors.push(format!("TCP/IPv6: {error}")),
    }

    match windows_ip_helper_table(WindowsNetworkTable::Udp, AF_INET) {
        Ok(buffer) => {
            successful_tables += 1;
            for row in windows_table_rows::<MIB_UDPROW_OWNER_PID>(&buffer)? {
                let local_port = windows_network_port(row.dwLocalPort);
                if row.dwOwningPid == 0 || local_port == 0 {
                    continue;
                }
                connections.push(WindowsNetworkConnection {
                    protocol: "udp".into(),
                    state: "Bound".into(),
                    local_address: Ipv4Addr::from(row.dwLocalAddr.to_ne_bytes()).to_string(),
                    local_port,
                    remote_address: "*".into(),
                    remote_port: 0,
                    pid: row.dwOwningPid,
                    process_name: None,
                    path: None,
                });
            }
        }
        Err(error) => errors.push(format!("UDP/IPv4: {error}")),
    }

    match windows_ip_helper_table(WindowsNetworkTable::Udp, AF_INET6) {
        Ok(buffer) => {
            successful_tables += 1;
            for row in windows_table_rows::<MIB_UDP6ROW_OWNER_PID>(&buffer)? {
                let local_port = windows_network_port(row.dwLocalPort);
                if row.dwOwningPid == 0 || local_port == 0 {
                    continue;
                }
                connections.push(WindowsNetworkConnection {
                    protocol: "udp".into(),
                    state: "Bound".into(),
                    local_address: Ipv6Addr::from(row.ucLocalAddr).to_string(),
                    local_port,
                    remote_address: "*".into(),
                    remote_port: 0,
                    pid: row.dwOwningPid,
                    process_name: None,
                    path: None,
                });
            }
        }
        Err(error) => errors.push(format!("UDP/IPv6: {error}")),
    }

    if successful_tables == 0 {
        return Err(errors.join("; "));
    }

    let mut process_cache: HashMap<u32, (Option<String>, Option<String>)> = HashMap::new();
    for connection in &mut connections {
        let metadata = process_cache
            .entry(connection.pid)
            .or_insert_with(|| windows_process_metadata(connection.pid));
        connection.process_name = metadata.0.clone();
        connection.path = metadata.1.clone();
    }

    Ok(connections)
}

#[cfg(windows)]
fn windows_ip_helper_table(kind: WindowsNetworkTable, family: u32) -> Result<Vec<u32>, String> {
    use std::ffi::c_void;
    use windows_sys::Win32::NetworkManagement::IpHelper::{
        GetExtendedTcpTable, GetExtendedUdpTable, TCP_TABLE_OWNER_PID_ALL, UDP_TABLE_OWNER_PID,
    };

    const ERROR_INSUFFICIENT_BUFFER: u32 = 122;
    let mut size = 0u32;
    let mut result = unsafe {
        match kind {
            WindowsNetworkTable::Tcp => GetExtendedTcpTable(
                std::ptr::null_mut(),
                &mut size,
                0,
                family,
                TCP_TABLE_OWNER_PID_ALL,
                0,
            ),
            WindowsNetworkTable::Udp => GetExtendedUdpTable(
                std::ptr::null_mut(),
                &mut size,
                0,
                family,
                UDP_TABLE_OWNER_PID,
                0,
            ),
        }
    };
    if result != 0 && result != ERROR_INSUFFICIENT_BUFFER {
        return Err(format!("Windows API вернул код {result}"));
    }

    for _ in 0..3 {
        let word_count = (size as usize).div_ceil(std::mem::size_of::<u32>()).max(1);
        let mut buffer = vec![0u32; word_count];
        let mut actual_size = (buffer.len() * std::mem::size_of::<u32>()) as u32;
        result = unsafe {
            match kind {
                WindowsNetworkTable::Tcp => GetExtendedTcpTable(
                    buffer.as_mut_ptr().cast::<c_void>(),
                    &mut actual_size,
                    0,
                    family,
                    TCP_TABLE_OWNER_PID_ALL,
                    0,
                ),
                WindowsNetworkTable::Udp => GetExtendedUdpTable(
                    buffer.as_mut_ptr().cast::<c_void>(),
                    &mut actual_size,
                    0,
                    family,
                    UDP_TABLE_OWNER_PID,
                    0,
                ),
            }
        };
        if result == 0 {
            return Ok(buffer);
        }
        if result != ERROR_INSUFFICIENT_BUFFER {
            return Err(format!("Windows API вернул код {result}"));
        }
        size = actual_size;
    }

    Err("таблица соединений постоянно меняется".into())
}

#[cfg(windows)]
fn windows_table_rows<T: Copy>(buffer: &[u32]) -> Result<Vec<T>, String> {
    let count = buffer.first().copied().unwrap_or_default() as usize;
    let required = std::mem::size_of::<u32>()
        .checked_add(
            count
                .checked_mul(std::mem::size_of::<T>())
                .ok_or_else(|| "слишком большая таблица соединений".to_string())?,
        )
        .ok_or_else(|| "слишком большая таблица соединений".to_string())?;
    if required > std::mem::size_of_val(buffer) {
        return Err("Windows API вернул неполную таблицу соединений".into());
    }

    let first = unsafe {
        buffer
            .as_ptr()
            .cast::<u8>()
            .add(std::mem::size_of::<u32>())
            .cast::<T>()
    };
    Ok((0..count)
        .map(|index| unsafe { first.add(index).read_unaligned() })
        .collect())
}

#[cfg(windows)]
fn windows_network_port(value: u32) -> u16 {
    u16::from_be(value as u16)
}

#[cfg(windows)]
fn windows_process_metadata(pid: u32) -> (Option<String>, Option<String>) {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::Threading::{
        OpenProcess, QueryFullProcessImageNameW, PROCESS_QUERY_LIMITED_INFORMATION,
    };

    unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if handle.is_null() {
            return (None, None);
        }
        let mut path_buffer = vec![0u16; 32_768];
        let mut path_length = path_buffer.len() as u32;
        let success =
            QueryFullProcessImageNameW(handle, 0, path_buffer.as_mut_ptr(), &mut path_length);
        CloseHandle(handle);
        if success == 0 || path_length == 0 {
            return (None, None);
        }
        path_buffer.truncate(path_length as usize);
        let path = String::from_utf16_lossy(&path_buffer);
        let name = Path::new(&path)
            .file_name()
            .and_then(|value| value.to_str())
            .map(ToOwned::to_owned);
        (name, Some(path))
    }
}

#[cfg(not(windows))]
fn platform_active_connections(
    _snapshot: &PersistedState,
    _active_server: Option<&Server>,
    _tunnel_server_ips: &[String],
) -> Result<Vec<ActiveConnection>, String> {
    Ok(Vec::new())
}

// OS adapters provide this data flat; grouping it would make the call sites less clear.
#[allow(clippy::too_many_arguments)]
fn classify_active_connection(
    snapshot: &PersistedState,
    active_server: Option<&Server>,
    tunnel_server_ips: &[String],
    app_rules: &[AppProxyRule],
    profile_rules: &XrayRoutingProfileRules,
    process: &str,
    process_path: Option<&str>,
    remote_address: &str,
    remote_port: u16,
    ports: ProxyPorts,
) -> ActiveConnectionDecision {
    if let Some(rule) = matching_app_proxy_rule(app_rules, process, process_path) {
        return match rule.mode {
            AppProxyMode::Proxy => proxy_connection_decision(active_server, "process rule"),
            AppProxyMode::Direct => ActiveConnectionDecision {
                route: ActiveConnectionRoute::Direct,
                rule: "process rule".into(),
                server_id: None,
                server_name: None,
                server_protocol: None,
            },
        };
    }

    if snapshot.connected {
        if is_local_proxy_endpoint(remote_address, remote_port, ports) {
            return proxy_connection_decision(active_server, "system proxy");
        }
        if matches_active_server_endpoint(
            active_server,
            tunnel_server_ips,
            remote_address,
            remote_port,
        ) {
            return proxy_connection_decision(active_server, "xray outbound");
        }
    }

    if let Ok(ip) = remote_address.parse::<IpAddr>() {
        if let Some((route, rule)) = matching_profile_ip_rule(profile_rules, &ip) {
            return match route {
                ActiveConnectionRoute::Proxy => proxy_connection_decision(active_server, rule),
                ActiveConnectionRoute::Direct => ActiveConnectionDecision {
                    route,
                    rule: rule.into(),
                    server_id: None,
                    server_name: None,
                    server_protocol: None,
                },
                ActiveConnectionRoute::Block => ActiveConnectionDecision {
                    route,
                    rule: rule.into(),
                    server_id: None,
                    server_name: None,
                    server_protocol: None,
                },
                ActiveConnectionRoute::Unknown => unknown_connection_decision("ip rule"),
            };
        }
    }

    if profile_rules.global_proxy && snapshot.connected {
        proxy_connection_decision(active_server, "fallback")
    } else if !profile_rules.global_proxy {
        ActiveConnectionDecision {
            route: ActiveConnectionRoute::Direct,
            rule: "fallback".into(),
            server_id: None,
            server_name: None,
            server_protocol: None,
        }
    } else {
        unknown_connection_decision("not connected")
    }
}

fn proxy_connection_decision(
    active_server: Option<&Server>,
    rule: impl Into<String>,
) -> ActiveConnectionDecision {
    ActiveConnectionDecision {
        route: ActiveConnectionRoute::Proxy,
        rule: rule.into(),
        server_id: active_server.map(|server| server.id.clone()),
        server_name: active_server.map(|server| server.name.clone()),
        server_protocol: active_server.map(server_protocol_label),
    }
}

fn unknown_connection_decision(rule: impl Into<String>) -> ActiveConnectionDecision {
    ActiveConnectionDecision {
        route: ActiveConnectionRoute::Unknown,
        rule: rule.into(),
        server_id: None,
        server_name: None,
        server_protocol: None,
    }
}

fn route_sort_weight(route: ActiveConnectionRoute) -> u8 {
    match route {
        ActiveConnectionRoute::Proxy => 0,
        ActiveConnectionRoute::Direct => 1,
        ActiveConnectionRoute::Block => 2,
        ActiveConnectionRoute::Unknown => 3,
    }
}

fn should_hide_internal_connection(
    process: &str,
    local_address: &str,
    remote_address: &str,
    remote_port: u16,
    ports: ProxyPorts,
) -> bool {
    if matches!(
        normalized_process_name(process).as_str(),
        "nimbo" | "nimbo-ui" | "xray" | "tun2socks"
    ) {
        return true;
    }

    let remote_is_loopback = remote_address
        .parse::<IpAddr>()
        .is_ok_and(|ip| ip.is_loopback());
    if !remote_is_loopback || is_local_proxy_endpoint(remote_address, remote_port, ports) {
        return false;
    }

    local_address
        .parse::<IpAddr>()
        .map(|ip| ip.is_loopback())
        .unwrap_or(true)
}

fn is_local_proxy_endpoint(remote_address: &str, remote_port: u16, ports: ProxyPorts) -> bool {
    matches!(remote_port, port if port == ports.socks || port == ports.http)
        && remote_address
            .parse::<IpAddr>()
            .is_ok_and(|ip| ip.is_loopback())
}

fn matches_active_server_endpoint(
    active_server: Option<&Server>,
    tunnel_server_ips: &[String],
    remote_address: &str,
    remote_port: u16,
) -> bool {
    let Some(server) = active_server else {
        return false;
    };
    let (host, port) = server_endpoint(server);
    if remote_port != port {
        return false;
    }
    if remote_address.eq_ignore_ascii_case(&host) {
        return true;
    }
    tunnel_server_ips
        .iter()
        .any(|ip| ip.eq_ignore_ascii_case(remote_address))
}

fn matching_app_proxy_rule<'a>(
    rules: &'a [AppProxyRule],
    process: &str,
    process_path: Option<&str>,
) -> Option<&'a AppProxyRule> {
    let process_file = normalize_process_file(process);
    let process_stem = process_file.trim_end_matches(".exe").to_string();
    let normalized_path = process_path.map(normalize_process_key);
    let process_path_file = process_path.map(normalize_process_file);
    let process_path_stem = process_path_file
        .as_deref()
        .map(|file| file.trim_end_matches(".exe").to_string());

    rules.iter().find(|rule| {
        if !rule.enabled {
            return false;
        }
        let rule_key = normalize_process_key(&rule.executable_path);
        if normalized_path.as_deref() == Some(rule_key.as_str()) {
            return true;
        }
        let rule_file = normalize_process_file(&rule.executable_path);
        let rule_stem = rule_file.trim_end_matches(".exe");
        rule_key == process_file
            || rule_file == process_file
            || (!rule_stem.is_empty() && rule_stem == process_stem)
            || process_path_file.as_deref() == Some(rule_file.as_str())
            || (!rule_stem.is_empty() && process_path_stem.as_deref() == Some(rule_stem))
    })
}

fn normalize_process_key(value: &str) -> String {
    value.trim().replace('\\', "/").to_ascii_lowercase()
}

fn normalize_process_file(value: &str) -> String {
    normalize_process_key(value)
        .split('/')
        .next_back()
        .unwrap_or_default()
        .trim()
        .to_string()
}

fn matching_profile_ip_rule(
    profile: &XrayRoutingProfileRules,
    ip: &IpAddr,
) -> Option<(ActiveConnectionRoute, &'static str)> {
    for action in routing_action_order(&profile.rule_order) {
        let (items, route) = match action {
            "block" => (&profile.block_ips, ActiveConnectionRoute::Block),
            "proxy" => (&profile.proxy_ips, ActiveConnectionRoute::Proxy),
            "direct" => (&profile.direct_ips, ActiveConnectionRoute::Direct),
            _ => continue,
        };
        if items.iter().any(|rule| ip_rule_matches(ip, rule)) {
            return Some((route, "ip rule"));
        }
    }

    if profile.bypass_local_ip && is_private_or_local_ip(ip) {
        return Some((ActiveConnectionRoute::Direct, "private ip"));
    }

    None
}

fn routing_action_order(rule_order: &str) -> Vec<&'static str> {
    let mut out = Vec::new();
    for token in rule_order.split('-') {
        match token.trim().to_ascii_lowercase().as_str() {
            "block" if !out.contains(&"block") => out.push("block"),
            "proxy" if !out.contains(&"proxy") => out.push("proxy"),
            "direct" if !out.contains(&"direct") => out.push("direct"),
            _ => {}
        }
    }
    for fallback in ["block", "proxy", "direct"] {
        if !out.contains(&fallback) {
            out.push(fallback);
        }
    }
    out
}

fn ip_rule_matches(ip: &IpAddr, rule: &str) -> bool {
    let rule = rule.trim();
    if rule.is_empty() {
        return false;
    }
    if rule.eq_ignore_ascii_case("geoip:private") {
        return is_private_or_local_ip(ip);
    }
    if let Ok(candidate) = rule.parse::<IpAddr>() {
        return &candidate == ip;
    }
    if rule.contains('/') {
        return ip_matches_cidr(ip, rule);
    }
    false
}

fn ip_matches_cidr(ip: &IpAddr, cidr: &str) -> bool {
    let Some((base, prefix)) = cidr.split_once('/') else {
        return false;
    };
    let Ok(prefix) = prefix.trim().parse::<u8>() else {
        return false;
    };
    let Ok(base) = base.trim().parse::<IpAddr>() else {
        return false;
    };
    match (ip, base) {
        (IpAddr::V4(ip), IpAddr::V4(base)) if prefix <= 32 => {
            let mask = if prefix == 0 {
                0
            } else {
                u32::MAX << (32 - prefix)
            };
            u32::from(*ip) & mask == u32::from(base) & mask
        }
        (IpAddr::V6(ip), IpAddr::V6(base)) if prefix <= 128 => {
            let mask = if prefix == 0 {
                0
            } else {
                u128::MAX << (128 - prefix)
            };
            u128::from(*ip) & mask == u128::from(base) & mask
        }
        _ => false,
    }
}

fn is_private_or_local_ip(ip: &IpAddr) -> bool {
    match ip {
        IpAddr::V4(ip) => {
            ip.is_private()
                || ip.is_loopback()
                || ip.is_link_local()
                || ip.is_broadcast()
                || ip.octets()[0] == 0
        }
        IpAddr::V6(ip) => {
            let first = ip.segments()[0];
            ip.is_loopback()
                || ip.is_unspecified()
                || (first & 0xfe00) == 0xfc00
                || (first & 0xffc0) == 0xfe80
        }
    }
}

fn server_protocol_label(server: &Server) -> String {
    match &server.protocol {
        nimbo_subscription::Protocol::Vless(_) => "VLESS",
        nimbo_subscription::Protocol::Vmess(_) => "VMess",
        nimbo_subscription::Protocol::Trojan(_) => "Trojan",
        nimbo_subscription::Protocol::Shadowsocks(_) => "Shadowsocks",
        nimbo_subscription::Protocol::Hysteria2(_) => "Hysteria2",
        nimbo_subscription::Protocol::Naive(_) => "NaiveProxy",
        nimbo_subscription::Protocol::Awg(_) => "AmneziaWG",
        nimbo_subscription::Protocol::TrustTunnel(_) => "TrustTunnel",
    }
    .into()
}

#[derive(Debug, Clone, Serialize)]
pub struct RoutingProfileSummary {
    pub id: String,
    pub name: String,
    pub description: String,
    pub builtin: bool,
    pub rules_count: u32,
    pub action: String,
    pub strategy: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct RoutingProfileList {
    pub profiles: Vec<RoutingProfileSummary>,
    pub active: String,
}

fn summarize_profile(profile: &RoutingProfile) -> RoutingProfileSummary {
    RoutingProfileSummary {
        id: profile.id.clone(),
        name: profile.name.clone(),
        description: profile.description.clone(),
        builtin: profile.builtin,
        rules_count: count_rules(profile),
        action: profile.rule_order.clone(),
        strategy: profile.domain_strategy.clone(),
    }
}

fn snapshot_with_profiles(state: &AppState) -> PersistedState {
    let mut snapshot = state.snapshot();
    let needs_seed = snapshot.routing_profiles.is_empty();
    if needs_seed {
        ensure_routing_profiles(&mut snapshot);
        let seeded = snapshot.routing_profiles.clone();
        let _ = state.mutate(|s| {
            if s.routing_profiles.is_empty() {
                s.routing_profiles = seeded;
            }
        });
    }
    snapshot
}

fn build_routing_list(snapshot: &PersistedState) -> RoutingProfileList {
    let profiles: Vec<RoutingProfileSummary> = snapshot
        .routing_profiles
        .iter()
        .map(summarize_profile)
        .collect();
    let mut active = snapshot.active_routing_profile.clone();
    if !profiles.iter().any(|p| p.id == active) {
        active = profiles
            .first()
            .map(|p| p.id.clone())
            .unwrap_or_else(|| "global".into());
    }
    RoutingProfileList { profiles, active }
}

pub fn list_routing_profiles(state: &AppState) -> RoutingProfileList {
    let snapshot = snapshot_with_profiles(state);
    build_routing_list(&snapshot)
}

pub fn set_active_routing_profile(
    state: &AppState,
    profile_id: String,
) -> Result<RoutingProfileList, String> {
    let snapshot = snapshot_with_profiles(state);
    let trimmed = profile_id.trim().to_string();
    if !snapshot.routing_profiles.iter().any(|p| p.id == trimmed) {
        return Err(format!("Профиль маршрутизации не найден: {trimmed}"));
    }
    state
        .mutate(|s| s.active_routing_profile = trimmed.clone())
        .map_err(|e| format!("Не удалось сохранить активный профиль: {e}"))?;
    Ok(build_routing_list(&snapshot_with_profiles(state)))
}

pub fn get_routing_profile(state: &AppState, profile_id: String) -> Result<RoutingProfile, String> {
    let snapshot = snapshot_with_profiles(state);
    snapshot
        .routing_profiles
        .into_iter()
        .find(|p| p.id == profile_id)
        .ok_or_else(|| format!("Профиль не найден: {profile_id}"))
}

pub fn update_routing_profile(
    state: &AppState,
    profile: RoutingProfile,
) -> Result<RoutingProfile, String> {
    let trimmed_id = profile.id.trim().to_string();
    if trimmed_id.is_empty() {
        return Err("Профиль должен иметь идентификатор".into());
    }
    state
        .mutate(|s| {
            ensure_routing_profiles(s);
            let mut next = profile.clone();
            next.id = trimmed_id.clone();
            next.name = next.name.trim().to_string();
            if next.name.is_empty() {
                next.name = next.id.clone();
            }
            if let Some(idx) = s.routing_profiles.iter().position(|p| p.id == trimmed_id) {
                let existing_builtin = s.routing_profiles[idx].builtin;
                next.builtin = existing_builtin || next.builtin;
                s.routing_profiles[idx] = next;
            } else {
                s.routing_profiles.push(next);
            }
        })
        .map_err(|e| format!("Не удалось сохранить профиль: {e}"))?;
    let snapshot = state.snapshot();
    snapshot
        .routing_profiles
        .into_iter()
        .find(|p| p.id == trimmed_id)
        .ok_or_else(|| "Профиль не найден после сохранения".into())
}

pub fn delete_routing_profile(
    state: &AppState,
    profile_id: String,
) -> Result<RoutingProfileList, String> {
    let snapshot = snapshot_with_profiles(state);
    let Some(target) = snapshot
        .routing_profiles
        .iter()
        .find(|p| p.id == profile_id)
    else {
        return Err(format!("Профиль не найден: {profile_id}"));
    };
    let was_builtin = target.builtin;
    state
        .mutate(|s| {
            s.routing_profiles.retain(|p| p.id != profile_id);
            if was_builtin && !s.deleted_builtin_profiles.contains(&profile_id) {
                s.deleted_builtin_profiles.push(profile_id.clone());
            }
            if s.active_routing_profile == profile_id {
                s.active_routing_profile = s
                    .routing_profiles
                    .first()
                    .map(|p| p.id.clone())
                    .unwrap_or_else(|| "global".into());
            }
        })
        .map_err(|e| format!("Не удалось удалить профиль: {e}"))?;
    Ok(build_routing_list(&state.snapshot()))
}

pub fn export_routing_profile(state: &AppState, profile_id: String) -> Result<String, String> {
    let profile = get_routing_profile(state, profile_id)?;
    serde_json::to_string_pretty(&profile)
        .map_err(|e| format!("Не удалось сериализовать профиль: {e}"))
}

pub fn import_routing_profile(state: &AppState, payload: String) -> Result<RoutingProfile, String> {
    let trimmed = payload.trim();
    if trimmed.is_empty() {
        return Err("Пустые данные импорта".into());
    }
    let json = if trimmed.starts_with('{') {
        trimmed.to_string()
    } else {
        let cleaned: String = trimmed.chars().filter(|c| !c.is_whitespace()).collect();
        let bytes = decode_base64(&cleaned).ok_or_else(|| {
            "Не удалось декодировать base64. Ожидается JSON или base64.".to_string()
        })?;
        String::from_utf8(bytes)
            .map_err(|_| "base64 декодирован, но это не текст UTF-8".to_string())?
    };
    let parsed: RoutingProfile = serde_json::from_str(&json)
        .map_err(|e| format!("Не удалось разобрать JSON профиля: {e}"))?;

    let mut next = parsed;
    next.id = next.id.trim().to_string();
    if next.id.is_empty() {
        next.id = format!("custom-{}", uuid::Uuid::new_v4().simple());
    }
    next.builtin = false;

    let saved_id = next.id.clone();
    state
        .mutate(|s| {
            ensure_routing_profiles(s);
            if let Some(idx) = s.routing_profiles.iter().position(|p| p.id == next.id) {
                if s.routing_profiles[idx].builtin {
                    next.id = format!("custom-{}", uuid::Uuid::new_v4().simple());
                }
            }
            if let Some(idx) = s.routing_profiles.iter().position(|p| p.id == next.id) {
                s.routing_profiles[idx] = next.clone();
            } else {
                s.routing_profiles.push(next.clone());
            }
        })
        .map_err(|e| format!("Не удалось сохранить импортированный профиль: {e}"))?;

    state
        .snapshot()
        .routing_profiles
        .into_iter()
        .find(|p| p.id == saved_id || p.id.starts_with("custom-"))
        .ok_or_else(|| "Профиль импортирован, но не найден".into())
}

pub fn reset_builtin_routing_profiles(state: &AppState) -> Result<RoutingProfileList, String> {
    state
        .mutate(|s| {
            s.deleted_builtin_profiles.clear();
            let defaults = builtin_routing_profiles();
            let builtin_ids: HashSet<String> = defaults.iter().map(|p| p.id.clone()).collect();
            s.routing_profiles.retain(|p| !builtin_ids.contains(&p.id));
            for profile in defaults {
                s.routing_profiles.insert(0, profile);
            }
        })
        .map_err(|e| format!("Не удалось сбросить профили: {e}"))?;
    Ok(build_routing_list(&state.snapshot()))
}

pub fn open_routing_folder() -> Result<(), String> {
    let dir = nimbo_data_dir().map_err(|e| format!("Не удалось получить путь к данным: {e}"))?;
    std::fs::create_dir_all(&dir).map_err(|e| format!("Не удалось создать папку: {e}"))?;

    #[cfg(windows)]
    {
        let mut command = Command::new("explorer.exe");
        command.arg(&dir);
        command
            .spawn()
            .map_err(|e| format!("Не удалось открыть проводник: {e}"))?;
    }
    #[cfg(target_os = "macos")]
    {
        let _ = Command::new("open").arg(&dir).spawn();
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let _ = Command::new("xdg-open").arg(&dir).spawn();
    }
    Ok(())
}

pub fn open_logs_folder() -> Result<(), String> {
    let dir = nimbo_data_dir()
        .map_err(|e| format!("Не удалось получить путь к данным: {e}"))?
        .join("logs");
    std::fs::create_dir_all(&dir).map_err(|e| format!("Не удалось создать папку логов: {e}"))?;

    #[cfg(windows)]
    Command::new("explorer.exe")
        .arg(&dir)
        .spawn()
        .map_err(|e| format!("Не удалось открыть папку логов: {e}"))?;
    #[cfg(target_os = "macos")]
    Command::new("open")
        .arg(&dir)
        .spawn()
        .map_err(|e| format!("Не удалось открыть папку логов: {e}"))?;
    #[cfg(all(unix, not(target_os = "macos")))]
    Command::new("xdg-open")
        .arg(&dir)
        .spawn()
        .map_err(|e| format!("Не удалось открыть папку логов: {e}"))?;
    Ok(())
}

fn decode_base64(input: &str) -> Option<Vec<u8>> {
    const TABLE: &[u8; 256] = &{
        let mut t = [255u8; 256];
        let chars = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
        let mut i = 0;
        while i < chars.len() {
            t[chars[i] as usize] = i as u8;
            i += 1;
        }
        t[b'-' as usize] = 62;
        t[b'_' as usize] = 63;
        t
    };
    let bytes: Vec<u8> = input.bytes().filter(|b| *b != b'=').collect();
    let mut out = Vec::with_capacity(bytes.len() * 3 / 4);
    let mut buf: u32 = 0;
    let mut bits: u32 = 0;
    for b in bytes {
        let v = TABLE[b as usize];
        if v == 255 {
            return None;
        }
        buf = (buf << 6) | v as u32;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((buf >> bits) as u8);
            buf &= (1 << bits) - 1;
        }
    }
    Some(out)
}

fn current_month_period() -> String {
    use std::time::{SystemTime, UNIX_EPOCH};
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    let days = now / 86_400;
    let (year, month) = days_to_year_month(days);
    format!("{:04}-{:02}", year, month)
}

fn unix_timestamp_millis() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis()
        .min(u64::MAX as u128) as u64
}

fn days_to_year_month(mut days: i64) -> (i32, u32) {
    let mut year: i32 = 1970;
    loop {
        let in_year = if is_leap_year(year) { 366 } else { 365 };
        if days >= in_year {
            days -= in_year;
            year += 1;
        } else {
            break;
        }
    }
    let months_in_year = if is_leap_year(year) {
        [31, 29, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31]
    } else {
        [31, 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31]
    };
    let mut month: u32 = 1;
    for &m in &months_in_year {
        if days < m as i64 {
            break;
        }
        days -= m as i64;
        month += 1;
    }
    (year, month)
}

fn is_leap_year(year: i32) -> bool {
    (year % 4 == 0 && year % 100 != 0) || year % 400 == 0
}

pub async fn get_traffic_stats(app: AppHandle, state: &AppState) -> Result<TrafficStats, String> {
    let snapshot = state.snapshot();
    let mut totals = snapshot.traffic_totals.clone();
    let current = current_month_period();
    if totals.monthly_period != current {
        totals.monthly_period = current.clone();
        totals.monthly_upload = 0;
        totals.monthly_download = 0;
    }

    let telemetry = if snapshot.connected {
        query_runtime_telemetry(&app, state).await?
    } else {
        None
    };
    let session_available = telemetry.is_some();
    let (session, route_traffic, tcp_connections, udp_connections) = telemetry.unwrap_or_default();
    let rate = state.runtime(|runtime| {
        if session_available {
            record_traffic_sample(
                &mut runtime.traffic_samples,
                std::time::Instant::now(),
                &session,
            )
        } else {
            runtime.traffic_samples.clear();
            None
        }
    });
    let (upload_speed, download_speed, speed_available) = rate
        .map(|(up, down)| (up, down, true))
        .unwrap_or((0.0, 0.0, false));
    let ad_blocking_active = snapshot.connected && state.runtime(|r| r.ad_blocking_active);

    Ok(TrafficStats {
        session_available,
        route_traffic,
        tcp_connections,
        udp_connections,
        ad_blocking_active,
        session_upload: session.upload,
        session_download: session.download,
        upload_speed,
        download_speed,
        speed_available,
        all_time_upload: totals.all_time_upload.saturating_add(session.upload),
        all_time_download: totals.all_time_download.saturating_add(session.download),
        monthly_upload: totals.monthly_upload.saturating_add(session.upload),
        monthly_download: totals.monthly_download.saturating_add(session.download),
        monthly_period: current,
    })
}

const TRAFFIC_RATE_WINDOW: Duration = Duration::from_secs(4);

fn record_traffic_sample(
    samples: &mut VecDeque<TrafficRuntimeSample>,
    at: std::time::Instant,
    traffic: &SessionTraffic,
) -> Option<(f64, f64)> {
    if samples.back().is_some_and(|previous| {
        traffic.upload < previous.upload || traffic.download < previous.download
    }) {
        samples.clear();
    }

    samples.push_back(TrafficRuntimeSample {
        at,
        upload: traffic.upload,
        download: traffic.download,
    });
    while samples.len() > 2
        && samples
            .front()
            .is_some_and(|sample| at.duration_since(sample.at) > TRAFFIC_RATE_WINDOW)
    {
        samples.pop_front();
    }
    traffic_rate(samples)
}

fn traffic_rate(samples: &VecDeque<TrafficRuntimeSample>) -> Option<(f64, f64)> {
    let first = samples.front()?;
    let last = samples.back()?;
    let elapsed = last.at.duration_since(first.at).as_secs_f64();
    if elapsed < 0.25 || last.upload < first.upload || last.download < first.download {
        return None;
    }
    Some((
        (last.upload - first.upload) as f64 / elapsed,
        (last.download - first.download) as f64 / elapsed,
    ))
}

pub fn reset_traffic_totals(state: &AppState) -> Result<TrafficTotals, String> {
    state
        .mutate(|s| {
            s.traffic_totals = TrafficTotals {
                all_time_upload: 0,
                all_time_download: 0,
                monthly_upload: 0,
                monthly_download: 0,
                monthly_period: current_month_period(),
            };
        })
        .map_err(|e| format!("Не удалось сбросить счетчики: {e}"))?;
    Ok(state.snapshot().traffic_totals)
}

fn read_log_tail(path: &Path, max_lines: usize) -> Vec<String> {
    let Ok(contents) = std::fs::read_to_string(path) else {
        return Vec::new();
    };
    let lines: Vec<&str> = contents.lines().collect();
    let start = lines.len().saturating_sub(max_lines);
    lines[start..].iter().map(|s| s.to_string()).collect()
}

fn log_sort_key(timestamp: Option<&str>) -> String {
    timestamp
        .unwrap_or_default()
        .replace('/', "-")
        .replace('T', " ")
        .trim_end_matches('Z')
        .to_string()
}

fn strip_ansi_codes(input: &str) -> String {
    let mut result = String::with_capacity(input.len());
    let mut chars = input.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '\u{1b}' && chars.peek() == Some(&'[') {
            chars.next();
            for code in chars.by_ref() {
                if code.is_ascii_alphabetic() {
                    break;
                }
            }
            continue;
        }
        result.push(ch);
    }
    result
}

fn parse_log_line(source: &str, raw: &str) -> Option<TunnelLogEntry> {
    let clean = strip_ansi_codes(raw);
    let trimmed = clean.trim();
    if trimmed.is_empty() {
        return None;
    }

    let mut timestamp: Option<String> = None;
    let mut rest = trimmed.to_string();
    let bytes = trimmed.as_bytes();
    if bytes.len() >= 19
        && bytes[4] == b'/'
        && bytes[7] == b'/'
        && bytes[10] == b' '
        && bytes[13] == b':'
        && bytes[16] == b':'
    {
        timestamp = Some(trimmed[..19].to_string());
        rest = trimmed[19..]
            .trim_start_matches(|c: char| c == '.' || c.is_ascii_digit())
            .trim_start()
            .to_string();
    } else if bytes.len() >= 19
        && bytes[4] == b'-'
        && bytes[7] == b'-'
        && (bytes[10] == b'T' || bytes[10] == b' ')
        && bytes[13] == b':'
        && bytes[16] == b':'
    {
        timestamp = Some(trimmed[..19].replace('T', " "));
        rest = trimmed[19..]
            .trim_start_matches(|c: char| c == '.' || c == 'Z' || c.is_ascii_digit())
            .trim_start()
            .to_string();
    }

    let lower = rest.to_lowercase();
    let level = if lower.starts_with("error ") || lower.contains("[error]") {
        "error"
    } else if lower.starts_with("warn ")
        || lower.starts_with("warning ")
        || lower.contains("[warning]")
        || lower.contains("[warn]")
    {
        "warn"
    } else if lower.starts_with("debug ") || lower.contains("[debug]") {
        "debug"
    } else {
        "info"
    };

    for prefix in ["ERROR ", "WARN ", "WARNING ", "INFO ", "DEBUG ", "TRACE "] {
        if rest.starts_with(prefix) {
            rest = rest[prefix.len()..].trim_start().to_string();
            break;
        }
    }

    Some(TunnelLogEntry {
        source: source.into(),
        level: level.into(),
        timestamp,
        message: rest,
    })
}

pub async fn run_network_check(
    state: &AppState,
) -> Result<crate::network_check::NetworkCheckReport, String> {
    crate::network_check::network_check_run(state).await
}

pub fn get_tunnel_logs(limit: Option<usize>) -> Result<Vec<TunnelLogEntry>, String> {
    let max_lines = limit.unwrap_or(500).min(5000);
    let mut entries: Vec<(String, usize, TunnelLogEntry)> = Vec::new();
    let mut sequence = 0usize;
    if let Ok(dir) = nimbo_data_dir() {
        let runtime = dir.join("runtime");
        let mut sources = vec![
            ("xray", runtime.join("xray.log.1")),
            ("xray", runtime.join("xray.log")),
            ("tun2socks", runtime.join("tun2socks.log.1")),
            ("tun2socks", runtime.join("tun2socks.log")),
        ];
        if let Some(app_log) = crate::logging::app_log_path() {
            sources.push(("nimbo", app_log.with_extension("log.1")));
            sources.push(("nimbo", app_log));
        }
        if let Some(helper_log) = helper_log_path() {
            sources.push(("helper", helper_log.with_extension("log.1")));
            sources.push(("helper", helper_log));
        }

        for (source, path) in sources {
            for raw in read_log_tail(&path, max_lines) {
                if let Some(entry) = parse_log_line(source, &raw) {
                    let sort_key = log_sort_key(entry.timestamp.as_deref());
                    entries.push((sort_key, sequence, entry));
                    sequence += 1;
                }
            }
        }
    }
    entries.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.cmp(&b.1)));
    if entries.len() > max_lines {
        let start = entries.len() - max_lines;
        entries = entries.split_off(start);
    }
    Ok(entries.into_iter().map(|(_, _, entry)| entry).collect())
}

pub fn clear_tunnel_logs() -> Result<(), String> {
    let data_dir = nimbo_data_dir().map_err(|e| format!("Не удалось получить папку логов: {e}"))?;
    let runtime = data_dir.join("runtime");
    let mut paths = vec![
        runtime.join("xray.log"),
        runtime.join("xray.log.1"),
        runtime.join("tun2socks.log"),
        runtime.join("tun2socks.log.1"),
        data_dir.join("logs").join("nimbo.log"),
        data_dir.join("logs").join("nimbo.log.1"),
    ];
    paths.retain(|path| path.exists());
    for path in paths {
        if path.exists() {
            if let Err(e) = std::fs::write(&path, b"") {
                return Err(format!("Не удалось очистить {}: {e}", path.display()));
            }
        }
    }
    tracing::info!("application logs cleared by user");
    Ok(())
}

fn helper_log_path() -> Option<PathBuf> {
    std::env::var_os("ProgramData")
        .map(PathBuf::from)
        .or_else(dirs::data_local_dir)
        .map(|base| base.join("Nimbo").join("helper.log"))
}

pub(crate) fn rotate_runtime_log(path: &Path) -> Result<(), String> {
    let Ok(metadata) = std::fs::metadata(path) else {
        return Ok(());
    };
    if metadata.len() < MAX_RUNTIME_LOG_BYTES {
        return Ok(());
    }

    let rotated = path.with_extension("log.1");
    if rotated.exists() {
        std::fs::remove_file(&rotated)
            .map_err(|e| format!("Не удалось удалить старый лог {}: {e}", rotated.display()))?;
    }
    std::fs::rename(path, &rotated)
        .map_err(|e| format!("Не удалось ротировать лог {}: {e}", path.display()))
}

pub async fn get_session_traffic(
    app: AppHandle,
    state: &AppState,
) -> Result<SessionTraffic, String> {
    let snapshot = state.snapshot();
    if !snapshot.connected {
        return Ok(SessionTraffic::default());
    }

    Ok(query_runtime_telemetry(&app, state)
        .await?
        .map(|t| t.0)
        .unwrap_or_default())
}

type RuntimeTelemetry = (
    SessionTraffic,
    Option<nimbo_xray_config::telemetry::RouteTraffic>,
    Option<u64>,
    Option<u64>,
);
async fn query_runtime_telemetry(
    app: &AppHandle,
    state: &AppState,
) -> Result<Option<RuntimeTelemetry>, String> {
    let intent = CONNECTION_INTENT.load(Ordering::SeqCst);
    let mihomo = state.runtime(|r| {
        r.mihomo
            .as_ref()
            .map(|s| (s.controller(), s.session_id.clone()))
    });
    if let Some((controller, id)) = mihomo {
        let t = controller.telemetry().await?;
        if CONNECTION_INTENT.load(Ordering::SeqCst) != intent
            || !state.runtime(|r| r.mihomo.as_ref().is_some_and(|s| s.session_id == id))
        {
            return Ok(None);
        }
        let routes = t
            .route_available
            .then_some(nimbo_xray_config::telemetry::RouteTraffic {
                proxy_upload: t.proxy_upload,
                proxy_download: t.proxy_download,
                direct_upload: t.direct_upload,
                direct_download: t.direct_download,
            });
        return Ok(Some((
            SessionTraffic {
                upload: t.upload,
                download: t.download,
            },
            routes,
            Some(t.tcp_connections),
            Some(t.udp_connections),
        )));
    }
    let running = state.runtime(|r| {
        let running = r.xray.is_some();
        #[cfg(target_os = "linux")]
        let running = running || r.tun_session.is_some();
        running
    });
    if !running {
        return Ok(None);
    }
    let xray = ensure_xray_binary(app).await?;
    let t = query_xray_telemetry(xray, ProxyPorts::default()).await?;
    if CONNECTION_INTENT.load(Ordering::SeqCst) != intent {
        return Ok(None);
    }
    Ok(Some((
        SessionTraffic {
            upload: t.upload,
            download: t.download,
        },
        t.routes,
        None,
        None,
    )))
}

async fn query_xray_telemetry(
    xray_path: PathBuf,
    ports: ProxyPorts,
) -> Result<nimbo_xray_config::telemetry::TrafficCounters, String> {
    tokio::task::spawn_blocking(move || {
        let _query_guard = XRAY_STATS_QUERY_LOCK
            .lock()
            .map_err(|_| "Блокировка статистики Xray повреждена".to_string())?;
        let mut command = hidden_output_path_command(&xray_path);
        command
            .arg("api")
            .arg("statsquery")
            .arg(format!("--server=127.0.0.1:{}", ports.api))
            .arg("-pattern")
            .arg("")
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        let output = command_output_with_timeout(command, std::time::Duration::from_secs(3))
            .map_err(|e| format!("Не удалось запросить статистику Xray: {e}"))?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
            return Err(if stderr.is_empty() {
                format!("Xray statsquery завершился с кодом {}", output.status)
            } else {
                format!(
                    "Xray statsquery завершился с кодом {}: {stderr}",
                    output.status
                )
            });
        }

        let stdout = String::from_utf8_lossy(&output.stdout);
        nimbo_xray_config::telemetry::parse_traffic_counters(&stdout).map_err(str::to_string)
    })
    .await
    .map_err(|e| format!("Не удалось дождаться статистики Xray: {e}"))?
}

fn command_output_with_timeout(
    mut command: Command,
    timeout: std::time::Duration,
) -> Result<std::process::Output, String> {
    use std::io::Read;

    let mut child = command
        .spawn()
        .map_err(|e| format!("процесс не запустился: {e}"))?;
    let stdout_reader = child.stdout.take().map(|mut stdout| {
        std::thread::spawn(move || {
            let mut buffer = Vec::new();
            stdout.read_to_end(&mut buffer).map(|_| buffer)
        })
    });
    let stderr_reader = child.stderr.take().map(|mut stderr| {
        std::thread::spawn(move || {
            let mut buffer = Vec::new();
            stderr.read_to_end(&mut buffer).map(|_| buffer)
        })
    });
    let start = std::time::Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                let stdout = join_command_output_reader(stdout_reader, "stdout")?;
                let stderr = join_command_output_reader(stderr_reader, "stderr")?;
                return Ok(std::process::Output {
                    status,
                    stdout,
                    stderr,
                });
            }
            Ok(None) if start.elapsed() >= timeout => {
                let _ = child.kill();
                let _ = child.wait();
                let _ = join_command_output_reader(stdout_reader, "stdout");
                let _ = join_command_output_reader(stderr_reader, "stderr");
                return Err("таймаут".into());
            }
            Ok(None) => std::thread::sleep(std::time::Duration::from_millis(80)),
            Err(e) => {
                let _ = child.kill();
                let _ = child.wait();
                let _ = join_command_output_reader(stdout_reader, "stdout");
                let _ = join_command_output_reader(stderr_reader, "stderr");
                return Err(format!("не удалось дождаться процесса: {e}"));
            }
        }
    }
}

fn join_command_output_reader(
    reader: Option<std::thread::JoinHandle<std::io::Result<Vec<u8>>>>,
    stream_name: &str,
) -> Result<Vec<u8>, String> {
    let Some(reader) = reader else {
        return Ok(Vec::new());
    };
    reader
        .join()
        .map_err(|_| format!("поток чтения {stream_name} аварийно завершился"))?
        .map_err(|e| format!("не удалось прочитать {stream_name}: {e}"))
}

fn prepare_subscription_companion(
    snapshot: &PersistedState,
    source: &str,
    fetched: &Fetched,
) -> Result<Option<nimbo_mihomo::FullProfile>, String> {
    if snapshot.core_profiles.preferred_core != Some(nimbo_mihomo::CoreKind::Mihomo) {
        return Ok(None);
    }
    if !is_remote_subscription(source) {
        return Err("SUBSCRIPTION_CORE_UNSUPPORTED".into());
    }
    let existing = snapshot.subscriptions.iter().find(|sub| sub.url == source);
    let previous = existing
        .and_then(|sub| sub.meta.mihomo_profile_id.as_deref())
        .and_then(|id| snapshot.core_profiles.profile(id).ok());
    let name = existing
        .and_then(|sub| sub.name.as_deref())
        .or(fetched.suggested_name.as_deref())
        .unwrap_or("Mihomo");
    nimbo_mihomo::subscription::prepare(name, &fetched.raw_body, previous)
        .map(Some)
        .map_err(String::from)
}

fn build_fetch_options(state: &PersistedState) -> FetchOptions {
    let format = match state.core_profiles.preferred_core {
        Some(nimbo_mihomo::CoreKind::Mihomo) => SubscriptionFormat::Mihomo,
        Some(nimbo_mihomo::CoreKind::Xray) | Some(nimbo_mihomo::CoreKind::Awg) => {
            SubscriptionFormat::Xray
        }
        None => SubscriptionFormat::Auto,
    };
    FetchOptions {
        format,
        user_agent: state.user_agent_override.clone(),
        ..FetchOptions::default()
    }
}

fn is_remote_subscription(source: &str) -> bool {
    source.starts_with("http://") || source.starts_with("https://")
}

fn header_value(headers: &[SubscriptionHeader], name: &str) -> Option<String> {
    headers
        .iter()
        .find(|header| header.name.eq_ignore_ascii_case(name))
        .map(|header| header.value.clone())
}

fn find_announce_header(headers: &[SubscriptionHeader]) -> Option<&SubscriptionHeader> {
    headers
        .iter()
        .find(|header| is_announce_header(&header.name))
}

fn is_announce_header(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    lower == "announce"
        || lower == "profile-announce"
        || lower == "subscription-announce"
        || lower == "happ-announce"
        || lower == "happannounce"
        || lower.contains("announce")
}

fn executable_name(path: &str) -> String {
    std::path::Path::new(path)
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("Приложение")
        .to_string()
}

#[cfg(windows)]
fn platform_installed_apps() -> Vec<InstalledApp> {
    use std::collections::BTreeMap;
    use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ};
    use winreg::RegKey;

    const UNINSTALL: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall";
    const WOW_UNINSTALL: &str = r"Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall";

    let roots = [
        (HKEY_CURRENT_USER, UNINSTALL),
        (HKEY_LOCAL_MACHINE, UNINSTALL),
        (HKEY_LOCAL_MACHINE, WOW_UNINSTALL),
    ];

    let mut apps = BTreeMap::<String, InstalledApp>::new();
    for (root, path) in roots {
        let hive = RegKey::predef(root);
        let Ok(key) = hive.open_subkey_with_flags(path, KEY_READ) else {
            continue;
        };

        for name in key.enum_keys().flatten() {
            let Ok(app_key) = key.open_subkey_with_flags(name, KEY_READ) else {
                continue;
            };
            let Ok(display_name) = app_key.get_value::<String, _>("DisplayName") else {
                continue;
            };
            let executable_path = app_key
                .get_value::<String, _>("DisplayIcon")
                .ok()
                .or_else(|| app_key.get_value::<String, _>("InstallLocation").ok())
                .and_then(|value| normalize_installed_app_path(&value));

            if let Some(executable_path) = executable_path {
                let key = format!(
                    "{}|{}",
                    display_name.to_lowercase(),
                    executable_path.to_lowercase()
                );
                apps.entry(key).or_insert(InstalledApp {
                    name: display_name,
                    executable_path,
                });
            }
        }
    }

    apps.into_values().collect()
}

#[cfg(windows)]
fn normalize_installed_app_path(value: &str) -> Option<String> {
    let trimmed = value.trim().trim_matches('"');
    if trimmed.is_empty() {
        return None;
    }

    let lower = trimmed.to_lowercase();
    let without_args = lower
        .find(".exe")
        .map(|index| trimmed[..index + 4].to_string())
        .unwrap_or_else(|| trimmed.to_string());

    if without_args.to_lowercase().ends_with(".exe") {
        return Some(without_args);
    }

    None
}

#[cfg(not(windows))]
fn platform_installed_apps() -> Vec<InstalledApp> {
    Vec::new()
}

pub fn set_active_server(
    state: &AppState,
    server_id: Option<String>,
) -> Result<PersistedState, String> {
    let subscription_url = if let Some(id) = &server_id {
        let snap = state.snapshot();
        let subscription_url = snap
            .subscriptions
            .iter()
            .find(|sub| sub.servers.iter().any(|srv| &srv.id == id))
            .map(|sub| sub.url.clone())
            .ok_or_else(|| "Сервер не найден в подписках".to_string())?;
        Some(subscription_url)
    } else {
        None
    };
    state
        .mutate(|s| {
            s.active_server_id = server_id;
            s.auto_subscription_url = None;
            if let Some(subscription_url) = subscription_url {
                s.active_subscription_url = Some(subscription_url);
            }
        })
        .map_err(|e| format!("Не удалось сохранить: {e}"))?;
    Ok(state.snapshot())
}

pub fn set_active_subscription(
    state: &AppState,
    url: Option<String>,
) -> Result<PersistedState, String> {
    if let Some(url) = &url {
        let snap = state.snapshot();
        let exists = snap.subscriptions.iter().any(|sub| sub.url == *url);
        if !exists {
            return Err("Подписка не найдена".into());
        }
    }
    state
        .mutate(|s| {
            if s.auto_subscription_url.as_ref() != url.as_ref() {
                s.auto_subscription_url = None;
            }
            s.active_subscription_url = url;
        })
        .map_err(|e| format!("Не удалось сохранить активную подписку: {e}"))?;
    Ok(state.snapshot())
}

/// Validate the requested engine before cancellation, stop/start, TUN setup or
/// failure cleanup. Shared by manual, Auto, mode-change and recovery entrypoints.
pub(crate) fn preflight_server_connection(
    app: &AppHandle,
    snapshot: &PersistedState,
    server_id: &str,
) -> Result<(), String> {
    let (_, server) =
        find_server_with_subscription(snapshot, server_id).ok_or("Сервер не найден в подписках")?;
    let required = if matches!(server.protocol, nimbo_subscription::Protocol::Awg(_)) {
        nimbo_mihomo::CoreKind::Awg
    } else {
        nimbo_mihomo::CoreKind::Xray
    };
    nimbo_mihomo::selection::ensure_compatible(snapshot.core_profiles.preferred_core, required)?;
    crate::xray_release::current().map_err(|_| "XRAY_UNAVAILABLE: this desktop platform is unsupported. The current connection was not changed.")?;
    let awg_available =
        required != nimbo_mihomo::CoreKind::Awg || crate::awg_runtime::binary(app).is_ok();
    nimbo_mihomo::selection::ensure_server_runtime(required, awg_available)
}

pub async fn connect_server(
    app: AppHandle,
    state: &AppState,
    server_id: String,
) -> Result<PersistedState, String> {
    connect_server_with_gaming(app, state, server_id, false).await
}

pub async fn connect_server_with_gaming(
    app: AppHandle,
    state: &AppState,
    server_id: String,
    gaming: bool,
) -> Result<PersistedState, String> {
    preflight_server_connection(&app, &state.snapshot(), &server_id)?;
    let ticket = CONNECTION_INTENT.fetch_add(1, Ordering::SeqCst) + 1;
    let _operation = CONNECTION_OPERATION.lock().await;
    if ticket != CONNECTION_INTENT.load(Ordering::SeqCst) {
        return Err("CONNECTION_CANCELLED".into());
    }
    preflight_server_connection(&app, &state.snapshot(), &server_id)?;
    state
        .mutate(|s| s.auto_subscription_url = None)
        .map_err(|e| format!("Не удалось снять автоматический выбор: {e}"))?;
    // A format/core mismatch is not a failed runtime start: do not tear down an
    // existing Mihomo session just because legacy UI invoked the wrong command.
    let preference = state.snapshot().core_profiles.preferred_core;
    let result = start_server_session(app, state, server_id, preference, gaming).await;
    if result.is_ok() {
        crate::on_demand::manual_connected(state, ticket)?;
    }
    if result.is_err() {
        let _ = stop_runtime(state);
        let _ = state.mutate(|s| {
            s.connected = false;
            s.connected_at = None;
        });
    }
    result
}

/// App lifecycle restoration uses the durable session snapshot. This is separate
/// from a manual connect so a pending settings edit cannot override recovery.
pub async fn resume_saved_connection(app: AppHandle, state: &AppState) -> Result<bool, String> {
    let _operation = CONNECTION_OPERATION.lock().await;
    let snapshot = state.session_snapshot();
    if snapshot.on_demand.settings.enabled {
        return Ok(true);
    }
    if snapshot.connected {
        return Ok(true);
    }
    if snapshot.session_core_preference.is_none() {
        return Ok(false);
    }
    if let Some(profile_id) = snapshot.core_profiles.active_profile_id.clone() {
        let ticket = CONNECTION_INTENT.load(Ordering::SeqCst);
        return crate::mihomo_runtime::connect_profile_inner(
            app, state, profile_id, snapshot, ticket,
        )
        .await
        .map(|_| true);
    }
    let Some(server_id) = snapshot.active_server_id.clone() else {
        return Ok(false);
    };
    preflight_server_connection(&app, &snapshot, &server_id)?;
    CONNECTION_INTENT.fetch_add(1, Ordering::SeqCst);
    let result =
        connect_server_inner(app, state, server_id, snapshot.core_profiles.preferred_core).await;
    if result.is_err() {
        let _ = stop_runtime(state);
        let _ = state.mutate(|s| {
            s.connected = false;
            s.connected_at = None;
        });
    }
    result.map(|_| true)
}

pub(crate) async fn connect_server_inner(
    app: AppHandle,
    state: &AppState,
    server_id: String,
    preference: Option<nimbo_mihomo::CoreKind>,
) -> Result<PersistedState, String> {
    let gaming = state.snapshot().session_gaming;
    start_server_session(app, state, server_id, preference, gaming).await
}

pub(crate) async fn start_server_session(
    app: AppHandle,
    state: &AppState,
    server_id: String,
    preference: Option<nimbo_mihomo::CoreKind>,
    gaming: bool,
) -> Result<PersistedState, String> {
    let mut snap = state.snapshot();
    snap.session_gaming = gaming;
    snap.core_profiles.preferred_core = preference;
    let Some((subscription_url, server)) = find_server_with_subscription(&snap, &server_id) else {
        return Err("Сервер не найден в подписках".into());
    };

    preflight_server_connection(&app, &snap, &server_id)?;
    match snap.connection_mode {
        ConnectionMode::SystemProxy => connect_system_proxy(&app, state, server, &snap).await?,
        ConnectionMode::Tun => {
            let status = ensure_tun_dependencies(&app)
                .await
                .map_err(|e| format!("Не удалось подготовить TUN: {e}"))?;
            if !status.installed {
                return Err(status.message);
            }
            if tun_requires_local_elevation() && !is_running_as_admin() {
                return Err(elevation_required_message());
            }
            connect_tun(&app, state, server, &snap, status).await?;
        }
        ConnectionMode::Both => {
            let status = ensure_tun_dependencies(&app)
                .await
                .map_err(|e| format!("Не удалось подготовить TUN: {e}"))?;
            if !status.installed {
                return Err(status.message);
            }
            if tun_requires_local_elevation() && !is_running_as_admin() {
                return Err(elevation_required_message());
            }
            connect_both(&app, state, server, &snap, status).await?;
        }
    }

    let connected_at = snap.connected_at.unwrap_or_else(unix_timestamp_millis);
    state
        .mutate(|s| {
            s.active_server_id = Some(server_id);
            s.session_gaming = gaming;
            s.session_core_preference =
                Some(nimbo_mihomo::selection::CorePreference::from(preference));
            s.core_profiles.active_profile_id = None;
            s.active_subscription_url = Some(subscription_url);
            s.connected = true;
            s.connected_at = Some(connected_at);
        })
        .map_err(|e| {
            let _ = stop_runtime(state);
            format!("Не удалось сохранить статус подключения: {e}")
        })?;
    Ok(state.snapshot())
}

pub async fn disconnect_server(app: AppHandle, state: &AppState) -> Result<PersistedState, String> {
    // Invalidate recovery immediately, even if a native startup is still finishing.
    CONNECTION_INTENT.fetch_add(1, Ordering::SeqCst);
    crate::on_demand::manual_pause(state)?;
    let _operation = CONNECTION_OPERATION.lock().await;
    disconnect_server_inner(app, state).await
}

// Caller owns CONNECTION_OPERATION so mode changes can validate and reconnect
// atomically with respect to preference changes and other connection commands.
async fn disconnect_server_inner(
    app: AppHandle,
    state: &AppState,
) -> Result<PersistedState, String> {
    state
        .mutate(|s| s.auto_subscription_url = None)
        .map_err(|e| format!("Не удалось отключить автоматический выбор: {e}"))?;
    let snapshot = state.snapshot();
    let final_session = if snapshot.connected {
        query_runtime_telemetry(&app, state)
            .await
            .ok()
            .flatten()
            .map(|t| t.0)
            .unwrap_or_default()
    } else {
        SessionTraffic::default()
    };

    stop_runtime(state)?;
    let current_period = current_month_period();
    state
        .mutate(|s| {
            s.connected = false;
            s.connected_at = None;
            if s.traffic_totals.monthly_period != current_period {
                s.traffic_totals.monthly_period = current_period.clone();
                s.traffic_totals.monthly_upload = 0;
                s.traffic_totals.monthly_download = 0;
            }
            s.traffic_totals.all_time_upload = s
                .traffic_totals
                .all_time_upload
                .saturating_add(final_session.upload);
            s.traffic_totals.all_time_download = s
                .traffic_totals
                .all_time_download
                .saturating_add(final_session.download);
            s.traffic_totals.monthly_upload = s
                .traffic_totals
                .monthly_upload
                .saturating_add(final_session.upload);
            s.traffic_totals.monthly_download = s
                .traffic_totals
                .monthly_download
                .saturating_add(final_session.download);
        })
        .map_err(|e| format!("Не удалось отключиться: {e}"))?;
    Ok(state.snapshot())
}

fn find_server(snapshot: &PersistedState, server_id: &str) -> Option<Server> {
    find_server_with_subscription(snapshot, server_id).map(|(_, server)| server)
}

fn find_server_with_subscription(
    snapshot: &PersistedState,
    server_id: &str,
) -> Option<(String, Server)> {
    snapshot.subscriptions.iter().find_map(|sub| {
        sub.servers
            .iter()
            .find(|server| server.id == server_id)
            .cloned()
            .map(|server| (sub.url.clone(), server))
    })
}

fn merge_xray_template_cache(
    cache: &mut HashMap<String, serde_json::Value>,
    subscription_url: &str,
    templates: HashMap<String, serde_json::Value>,
) {
    for (uuid, template) in templates {
        cache.insert(uuid.clone(), template.clone());
        cache.insert(
            namespaced_xray_template_key(subscription_url, &uuid),
            template,
        );
    }
}

fn remove_xray_templates_for_subscription(
    cache: &mut HashMap<String, serde_json::Value>,
    subscription_url: &str,
) {
    let prefix = format!("{subscription_url}::");
    cache.retain(|key, _| !key.starts_with(&prefix));
}

fn namespaced_xray_template_key(subscription_url: &str, key: &str) -> String {
    format!("{subscription_url}::{key}")
}

async fn fetch_xray_templates_for_subscription(
    subscription_url: &str,
    user_agent_override: Option<&str>,
    servers: &[Server],
) -> HashMap<String, serde_json::Value> {
    let mut out = HashMap::new();

    match build_remnawave_client(user_agent_override) {
        Ok(client) => {
            for (key, template) in
                fetch_public_xray_templates(&client, subscription_url, servers).await
            {
                out.entry(key).or_insert(template);
            }
        }
        Err(error) => {
            tracing::warn!(?error, "xray template cache client init failed");
        }
    }

    for (key, template) in fetch_api_xray_templates(user_agent_override).await {
        out.entry(key).or_insert(template);
    }
    out
}

/// Сначала берём templates прямо из тела подписки, затем дополняем публичными
/// Remnawave endpoints. Так каждый сервер может выбрать свой xrayJsonTemplateUuid.
async fn collect_subscription_xray_templates(
    fetched: &Fetched,
    subscription_url: &str,
    user_agent_override: Option<&str>,
) -> HashMap<String, serde_json::Value> {
    let mut out = extract_xray_templates_with_server_keys(&fetched.raw_body, &fetched.servers);
    for (key, template) in fetched.xray_templates.clone() {
        out.entry(key).or_insert(template);
    }
    let remote = fetch_xray_templates_for_subscription(
        subscription_url,
        user_agent_override,
        &fetched.servers,
    )
    .await;
    for (key, template) in remote {
        out.entry(key).or_insert(template);
    }
    out
}

fn build_remnawave_client(
    user_agent_override: Option<&str>,
) -> Result<reqwest::Client, reqwest::Error> {
    let device = device_info();
    let app_user_agent = user_agent_override.unwrap_or(&device.user_agent);
    let mut headers = reqwest::header::HeaderMap::new();
    insert_request_header(&mut headers, "X-Hwid", &device.hwid);
    insert_request_header(&mut headers, "X-Device-Os", &device.os);
    insert_request_header(&mut headers, "X-Device-Os-Version", &device.os_version);
    insert_request_header(&mut headers, "X-Ver-Os", &device.os_version);
    insert_request_header(&mut headers, "X-Device-Model", &device.hostname);
    insert_request_header(&mut headers, "X-Happ-Device-Os", HAPP_COMPAT_DEVICE_OS);
    insert_request_header(
        &mut headers,
        "X-Happ-Device-Os-Version",
        HAPP_COMPAT_OS_VERSION,
    );
    insert_request_header(
        &mut headers,
        "X-Happ-Device-Model",
        HAPP_COMPAT_DEVICE_MODEL,
    );
    insert_request_header(&mut headers, "X-Nimbo-User-Agent", app_user_agent);
    insert_request_header(&mut headers, "X-Client-User-Agent", app_user_agent);
    insert_request_header(&mut headers, "X-Client-Name", "Nimbo");
    insert_request_header(&mut headers, "X-Client-Version", env!("CARGO_PKG_VERSION"));
    insert_request_header(&mut headers, "X-Nimbo-Device-Os", &device.os);
    insert_request_header(
        &mut headers,
        "X-Nimbo-Device-Os-Version",
        &device.os_version,
    );
    insert_request_header(&mut headers, "X-Nimbo-Device-Model", &device.hostname);

    reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(15))
        .user_agent(happ_compatible_user_agent(app_user_agent))
        .default_headers(headers)
        .build()
}

fn insert_request_header(
    headers: &mut reqwest::header::HeaderMap,
    name: &'static str,
    value: &str,
) {
    if value.is_empty() {
        return;
    }
    if let Ok(value) = reqwest::header::HeaderValue::from_str(value) {
        headers.insert(name, value);
    }
}

#[derive(Debug, Clone)]
struct RemnawaveApiConfig {
    base_url: String,
    api_token: String,
    api_key: Option<String>,
    profile_uuids: Vec<String>,
}

async fn fetch_api_xray_templates(
    user_agent_override: Option<&str>,
) -> HashMap<String, serde_json::Value> {
    let Some(config) = remnawave_api_config() else {
        return HashMap::new();
    };

    let client = match build_remnawave_api_client(&config, user_agent_override) {
        Ok(client) => client,
        Err(error) => {
            tracing::warn!(
                ?error,
                "Remnawave API client init failed for xray template cache"
            );
            return HashMap::new();
        }
    };

    let mut out = HashMap::new();
    let mut profile_uuids = config.profile_uuids.clone();
    if profile_uuids.is_empty() {
        if let Some(json) = get_remnawave_json(
            &client,
            &remnawave_api_url(&config.base_url, "/api/config-profiles"),
        )
        .await
        {
            profile_uuids = collect_config_profile_uuids(&json);
            for (key, template) in extract_xray_templates_from_value(&json) {
                if let Some(template) = runtime_template_sections(&template) {
                    out.entry(key).or_insert(template);
                }
            }
        }
    }

    for uuid in profile_uuids {
        let url = remnawave_api_url(
            &config.base_url,
            &format!("/api/config-profiles/{uuid}/computed-config"),
        );
        let Some(json) = get_remnawave_json(&client, &url).await else {
            continue;
        };
        if let Some(template) = runtime_template_sections(&json) {
            out.entry(uuid.clone()).or_insert(template);
        }
        for (key, template) in extract_xray_templates_from_value(&json) {
            if let Some(template) = runtime_template_sections(&template) {
                out.entry(key).or_insert(template);
            }
        }
    }

    out
}

fn remnawave_api_config() -> Option<RemnawaveApiConfig> {
    let file_values = remnawave_env_file_values();
    let value = |key: &str| -> Option<String> {
        std::env::var(key)
            .ok()
            .and_then(non_empty_string)
            .or_else(|| file_values.get(key).cloned().and_then(non_empty_string))
    };

    let base_url = value(REMNAWAVE_BASE_URL_ENV)?;
    let api_token = value(REMNAWAVE_API_TOKEN_ENV)?;
    let api_key = value(REMNAWAVE_API_KEY_ENV);
    let profile_uuids = value(REMNAWAVE_PROFILE_UUIDS_ENV)
        .map(|value| {
            value
                .split([',', ';', '\n'])
                .filter_map(non_empty_string)
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();

    Some(RemnawaveApiConfig {
        base_url,
        api_token,
        api_key,
        profile_uuids,
    })
}

fn non_empty_string(value: impl AsRef<str>) -> Option<String> {
    let value = value.as_ref().trim();
    if value.is_empty() || value.eq_ignore_ascii_case("null") {
        None
    } else {
        Some(value.to_string())
    }
}

fn remnawave_env_file_values() -> HashMap<String, String> {
    let mut out = HashMap::new();
    for path in remnawave_env_file_candidates() {
        let Ok(contents) = std::fs::read_to_string(&path) else {
            continue;
        };
        for (key, value) in parse_env_file(&contents) {
            out.entry(key).or_insert(value);
        }
    }
    out
}

fn remnawave_env_file_candidates() -> Vec<PathBuf> {
    let mut paths = Vec::new();
    if let Some(path) = std::env::var_os(NIMBO_REMNAWAVE_ENV_ENV).map(PathBuf::from) {
        paths.push(path);
    }
    if let Ok(dir) = nimbo_data_dir() {
        paths.push(dir.join("remnawave.env"));
        paths.push(dir.join(".env"));
    }
    if let Ok(cwd) = std::env::current_dir() {
        for dir in cwd.ancestors() {
            paths.push(dir.join(".env"));
            paths.push(dir.join(".env.local"));
        }
    }

    let mut seen = HashSet::new();
    paths.retain(|path| seen.insert(path.clone()));
    paths
}

fn parse_env_file(contents: &str) -> HashMap<String, String> {
    let mut out = HashMap::new();
    for line in contents.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let key = key.trim();
        if key.is_empty() {
            continue;
        }
        let value = trim_env_value(value.trim());
        out.insert(key.to_string(), value);
    }
    out
}

fn trim_env_value(value: &str) -> String {
    if value.len() >= 2 {
        let bytes = value.as_bytes();
        let quoted = (bytes[0] == b'"' && bytes[value.len() - 1] == b'"')
            || (bytes[0] == b'\'' && bytes[value.len() - 1] == b'\'');
        if quoted {
            return value[1..value.len() - 1].to_string();
        }
    }
    value.to_string()
}

fn build_remnawave_api_client(
    config: &RemnawaveApiConfig,
    user_agent_override: Option<&str>,
) -> Result<reqwest::Client, reqwest::Error> {
    let device = device_info();
    let app_user_agent = user_agent_override.unwrap_or(&device.user_agent);
    let mut headers = reqwest::header::HeaderMap::new();
    insert_request_header(&mut headers, "X-Hwid", &device.hwid);
    insert_request_header(&mut headers, "X-Device-Os", &device.os);
    insert_request_header(&mut headers, "X-Device-Os-Version", &device.os_version);
    insert_request_header(&mut headers, "X-Happ-Device-Os", HAPP_COMPAT_DEVICE_OS);
    insert_request_header(
        &mut headers,
        "X-Happ-Device-Os-Version",
        HAPP_COMPAT_OS_VERSION,
    );
    insert_request_header(
        &mut headers,
        "X-Happ-Device-Model",
        HAPP_COMPAT_DEVICE_MODEL,
    );
    if let Ok(value) =
        reqwest::header::HeaderValue::from_str(&format!("Bearer {}", config.api_token))
    {
        headers.insert(reqwest::header::AUTHORIZATION, value);
    }
    if let Some(api_key) = &config.api_key {
        insert_request_header(&mut headers, "X-Api-Key", api_key);
    }

    reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(15))
        .user_agent(happ_compatible_user_agent(app_user_agent))
        .default_headers(headers)
        .build()
}

fn remnawave_api_url(base_url: &str, api_path: &str) -> String {
    let Ok(mut url) = url::Url::parse(base_url.trim()) else {
        return format!(
            "{}/{}",
            base_url.trim().trim_end_matches('/'),
            api_path.trim_start_matches('/')
        );
    };
    let base_path = url.path().trim_end_matches('/');
    let path = if base_path.ends_with("/api") || base_path == "/api" {
        format!(
            "{}/{}",
            base_path,
            api_path.trim_start_matches("/api/").trim_start_matches('/')
        )
    } else {
        format!("{}/{}", base_path, api_path.trim_start_matches('/'))
    };
    url.set_path(&path);
    url.set_query(None);
    url.set_fragment(None);
    url.to_string()
}

fn collect_config_profile_uuids(value: &serde_json::Value) -> Vec<String> {
    let mut out = Vec::new();
    collect_config_profile_uuids_inner(value, &mut out);
    let mut seen = HashSet::new();
    out.retain(|uuid| seen.insert(uuid.clone()));
    out
}

fn collect_config_profile_uuids_inner(value: &serde_json::Value, out: &mut Vec<String>) {
    match value {
        serde_json::Value::Object(map) => {
            let likely_profile = map.contains_key("uuid")
                && (map.contains_key("name")
                    || map.contains_key("config")
                    || map.contains_key("inbounds")
                    || map.contains_key("createdAt")
                    || map.contains_key("updatedAt"));
            if likely_profile {
                if let Some(uuid) = map.get("uuid").and_then(serde_json::Value::as_str) {
                    if let Some(uuid) = non_empty_string(uuid) {
                        out.push(uuid);
                    }
                }
            }
            for nested in map.values() {
                collect_config_profile_uuids_inner(nested, out);
            }
        }
        serde_json::Value::Array(items) => {
            for nested in items {
                collect_config_profile_uuids_inner(nested, out);
            }
        }
        _ => {}
    }
}

fn runtime_template_sections(value: &serde_json::Value) -> Option<serde_json::Value> {
    let template = find_xray_template_like(value)?;
    let object = template.as_object()?;
    let mut out = serde_json::Map::new();
    for key in ["routing", "dns", "log"] {
        if let Some(section) = object.get(key).cloned() {
            out.insert(key.into(), section);
        }
    }
    if out.is_empty() {
        None
    } else {
        Some(serde_json::Value::Object(out))
    }
}

fn find_xray_template_like(value: &serde_json::Value) -> Option<&serde_json::Value> {
    match value {
        serde_json::Value::Object(map) => {
            if map.contains_key("routing") || map.contains_key("dns") || map.contains_key("log") {
                return Some(value);
            }
            for nested in map.values() {
                if let Some(found) = find_xray_template_like(nested) {
                    return Some(found);
                }
            }
            None
        }
        serde_json::Value::Array(items) => {
            for nested in items {
                if let Some(found) = find_xray_template_like(nested) {
                    return Some(found);
                }
            }
            None
        }
        _ => None,
    }
}

fn extract_xray_templates_with_server_keys(
    body: &str,
    known_servers: &[Server],
) -> HashMap<String, serde_json::Value> {
    let trimmed = body.trim();
    if !trimmed.starts_with('{') && !trimmed.starts_with('[') {
        return HashMap::new();
    }
    let Ok(value) = serde_json::from_str::<serde_json::Value>(trimmed) else {
        return HashMap::new();
    };
    extract_xray_templates_from_json_value(&value, known_servers)
}

fn extract_xray_templates_from_json_value(
    value: &serde_json::Value,
    known_servers: &[Server],
) -> HashMap<String, serde_json::Value> {
    let mut templates = Vec::new();
    collect_full_xray_template_values(value, &mut templates);

    let allow_default_key = templates.len() <= 1;
    let mut out = HashMap::new();
    for template in templates {
        insert_full_xray_template(&mut out, template, known_servers, allow_default_key);
    }
    out
}

fn collect_full_xray_template_values<'a>(
    value: &'a serde_json::Value,
    out: &mut Vec<&'a serde_json::Value>,
) {
    match value {
        serde_json::Value::Object(map) => {
            if is_full_xray_config_template(value) {
                out.push(value);
                return;
            }
            for nested in map.values() {
                collect_full_xray_template_values(nested, out);
            }
        }
        serde_json::Value::Array(items) => {
            for nested in items {
                collect_full_xray_template_values(nested, out);
            }
        }
        _ => {}
    }
}

fn insert_full_xray_template(
    out: &mut HashMap<String, serde_json::Value>,
    template: &serde_json::Value,
    known_servers: &[Server],
    allow_default_key: bool,
) {
    for (key, value) in extract_xray_templates_from_value(template) {
        if allow_default_key || key != DEFAULT_XRAY_TEMPLATE_KEY {
            out.entry(key).or_insert(value);
        }
    }

    let parsed_servers = serde_json::to_string(template)
        .ok()
        .and_then(|json| parse_aggregate(&json).ok())
        .unwrap_or_default();
    for parsed_server in parsed_servers {
        for key in server_xray_template_lookup_keys(&parsed_server) {
            out.entry(key).or_insert_with(|| template.clone());
        }
        if let Some(known_server) = known_servers
            .iter()
            .find(|known_server| same_subscription_server(known_server, &parsed_server))
        {
            for key in server_xray_template_lookup_keys(known_server) {
                out.entry(key).or_insert_with(|| template.clone());
            }
        }
    }
}

fn is_full_xray_config_template(value: &serde_json::Value) -> bool {
    value
        .get("outbounds")
        .and_then(serde_json::Value::as_array)
        .is_some_and(|outbounds| !outbounds.is_empty())
}

fn server_xray_template_lookup_keys(server: &Server) -> Vec<String> {
    let mut keys = Vec::new();
    if !server.id.trim().is_empty() {
        keys.push(server_xray_template_key(&server.id));
    }
    if let Some(host_uuid) = server
        .host_uuid
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
    {
        keys.push(host_xray_template_key(host_uuid));
    }
    if let Some(template_uuid) = server
        .xray_json_template_uuid
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty() && !value.eq_ignore_ascii_case("null"))
    {
        keys.push(template_uuid.to_string());
    }

    let mut seen = HashSet::new();
    keys.retain(|key| seen.insert(key.clone()));
    keys
}

fn server_xray_template_key(server_id: &str) -> String {
    format!("server:{server_id}")
}

fn host_xray_template_key(host_uuid: &str) -> String {
    format!("host:{host_uuid}")
}

fn same_subscription_server(left: &Server, right: &Server) -> bool {
    if let (Some(left_host), Some(right_host)) = (
        left.host_uuid
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty()),
        right
            .host_uuid
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty()),
    ) {
        if left_host.eq_ignore_ascii_case(right_host) {
            return true;
        }
    }
    server_connection_identity(left) == server_connection_identity(right)
}

fn server_connection_identity(server: &Server) -> String {
    match &server.protocol {
        nimbo_subscription::Protocol::Vless(config) => format!(
            "vless:{}:{}:{}:{:?}",
            config.address.trim().to_ascii_lowercase(),
            config.port,
            config.uuid.trim().to_ascii_lowercase(),
            config.stream
        ),
        nimbo_subscription::Protocol::Vmess(config) => format!(
            "vmess:{}:{}:{}:{}:{:?}",
            config.address.trim().to_ascii_lowercase(),
            config.port,
            config.uuid.trim().to_ascii_lowercase(),
            config.security.trim().to_ascii_lowercase(),
            config.stream
        ),
        nimbo_subscription::Protocol::Trojan(config) => format!(
            "trojan:{}:{}:{}:{:?}",
            config.address.trim().to_ascii_lowercase(),
            config.port,
            config.password,
            config.stream
        ),
        nimbo_subscription::Protocol::Shadowsocks(config) => format!(
            "shadowsocks:{}:{}:{}:{}",
            config.address.trim().to_ascii_lowercase(),
            config.port,
            config.method.trim().to_ascii_lowercase(),
            config.password
        ),
        nimbo_subscription::Protocol::Hysteria2(config) => format!(
            "hysteria2:{}:{}:{}:{}:{:?}:{}",
            config.address.trim().to_ascii_lowercase(),
            config.port,
            config.password,
            config.sni.as_deref().unwrap_or_default(),
            config.alpn,
            config.insecure
        ),
        nimbo_subscription::Protocol::Awg(config) => format!("awg:{}", config.config),
        nimbo_subscription::Protocol::Naive(config) => format!(
            "naive:{}:{}:{}:{}:{:?}",
            config.address.trim().to_ascii_lowercase(),
            config.port,
            config.username,
            config.password,
            config.transport
        ),
        nimbo_subscription::Protocol::TrustTunnel(config) => format!(
            "trusttunnel:{}:{}:{}:{}:{:?}",
            config.addresses.join(",").to_ascii_lowercase(),
            config.hostname.trim().to_ascii_lowercase(),
            config.username,
            config.password,
            config.upstream
        ),
    }
}

async fn fetch_public_xray_templates(
    client: &reqwest::Client,
    subscription_url: &str,
    known_servers: &[Server],
) -> HashMap<String, serde_json::Value> {
    let mut out = HashMap::new();
    for url in subscription_xray_template_urls(subscription_url) {
        let Some(json) = get_remnawave_json(client, &url).await else {
            continue;
        };
        for (key, template) in extract_xray_templates_from_json_value(&json, known_servers) {
            out.entry(key).or_insert(template);
        }
    }
    out
}

fn subscription_xray_template_urls(subscription_url: &str) -> Vec<String> {
    let Ok(parsed) = url::Url::parse(subscription_url) else {
        return Vec::new();
    };
    let Some(short_uuid) = subscription_short_uuid(&parsed) else {
        return Vec::new();
    };
    let public_base = subscription_public_base_path(&parsed, &short_uuid);

    let mut urls = Vec::new();
    for base_path in [format!("/api/sub/{short_uuid}"), public_base] {
        for suffix in ["happ", "xray-json", "xray", "json", "nimbo"] {
            let mut url = parsed.clone();
            url.set_path(&format!("{base_path}/{suffix}"));
            url.set_fragment(None);
            urls.push(url.to_string());
        }
    }

    for suffix in ["happ", "xray-json", "xray", "nimbo"] {
        let mut url = parsed.clone();
        url.set_path(&format!("/api/sub/{short_uuid}/{suffix}"));
        url.set_fragment(None);
        urls.push(url.to_string());
    }

    for (key, value) in [
        ("format", "xray-json"),
        ("subscriptionType", "XRAY_JSON"),
        ("type", "xray-json"),
    ] {
        let mut url = parsed.clone();
        url.set_fragment(None);
        url.query_pairs_mut().append_pair(key, value);
        urls.push(url.to_string());
    }

    let mut seen = HashSet::new();
    urls.retain(|url| seen.insert(url.clone()));
    urls
}

fn subscription_public_base_path(parsed: &url::Url, short_uuid: &str) -> String {
    let mut segments = parsed
        .path_segments()
        .map(|items| {
            items
                .filter(|segment| !segment.trim().is_empty())
                .map(ToString::to_string)
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    if let Some(pos) = segments.iter().rposition(|segment| segment == short_uuid) {
        segments.truncate(pos + 1);
    } else {
        segments.push(short_uuid.to_string());
    }
    format!("/{}", segments.join("/"))
}

fn subscription_short_uuid(parsed: &url::Url) -> Option<String> {
    let segments = parsed
        .path_segments()?
        .filter(|segment| !segment.trim().is_empty())
        .collect::<Vec<_>>();
    let candidate = segments
        .windows(2)
        .find_map(|window| {
            if window[0].eq_ignore_ascii_case("sub") {
                Some(window[1])
            } else {
                None
            }
        })
        .or_else(|| segments.last().copied())?;
    let candidate = candidate
        .trim()
        .trim_end_matches(".txt")
        .trim_end_matches(".json");
    if candidate.is_empty() {
        None
    } else {
        Some(candidate.to_string())
    }
}

async fn get_remnawave_json(client: &reqwest::Client, url: &str) -> Option<serde_json::Value> {
    let request = client
        .get(url)
        .header(reqwest::header::ACCEPT, "application/json");
    let response = request.send().await.ok()?;
    if !response.status().is_success() {
        if response.status().as_u16() != 404 {
            tracing::debug!(%url, status = %response.status(), "xray template cache response");
        }
        return None;
    }
    let text = response.text().await.ok()?;
    serde_json::from_str::<serde_json::Value>(&text).ok()
}

async fn tcp_ping_server(server: &Server, timeout_ms: u32) -> ServerPing {
    let (host, port) = server_endpoint(server);
    let start = std::time::Instant::now();
    let result = tokio::time::timeout(
        std::time::Duration::from_millis(timeout_ms as u64),
        tokio::net::TcpStream::connect((host.as_str(), port)),
    )
    .await;

    match result {
        Ok(Ok(_stream)) => ServerPing {
            server_id: server.id.clone(),
            latency_ms: Some(start.elapsed().as_millis().min(u64::MAX as u128) as u64),
            error: None,
        },
        Ok(Err(error)) => ServerPing {
            server_id: server.id.clone(),
            latency_ms: None,
            error: Some(error.to_string()),
        },
        Err(_) => ServerPing {
            server_id: server.id.clone(),
            latency_ms: None,
            error: Some("timeout".into()),
        },
    }
}

async fn latency_ping_server(server: &Server, timeout_ms: u32, protocol: &str) -> ServerPing {
    match protocol {
        "icmp" => icmp_ping_server(server, timeout_ms).await,
        "tcp_connect" => tcp_ping_server(server, timeout_ms).await,
        _ => ping_failure(&server.id, "Unsupported ping method"),
    }
}

async fn icmp_ping_server(server: &Server, timeout_ms: u32) -> ServerPing {
    let (host, _) = server_endpoint(server);
    let mut command = TokioCommand::new("ping");
    if cfg!(windows) {
        command.args(["-n", "1", "-w", &timeout_ms.to_string(), &host]);
    } else {
        let timeout_seconds = ((timeout_ms as f64) / 1000.0).ceil().max(1.0) as u64;
        command.args(["-c", "1", "-W", &timeout_seconds.to_string(), &host]);
    }
    command
        .kill_on_drop(true)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(windows)]
    command.creation_flags(0x08000000);

    let result = tokio::time::timeout(
        std::time::Duration::from_millis(timeout_ms as u64),
        command.output(),
    )
    .await;

    match result {
        Ok(Ok(output)) if output.status.success() => {
            match crate::latency::icmp_rtt(&String::from_utf8_lossy(&output.stdout)) {
                Some(ms) => ServerPing {
                    server_id: server.id.clone(),
                    latency_ms: Some(ms),
                    error: None,
                },
                None => ping_failure(&server.id, "No ICMP echo reply with measurable RTT"),
            }
        }
        Ok(Ok(output)) => {
            let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
            let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
            ServerPing {
                server_id: server.id.clone(),
                latency_ms: None,
                error: Some(if stderr.is_empty() { stdout } else { stderr }),
            }
        }
        Ok(Err(error)) => ServerPing {
            server_id: server.id.clone(),
            latency_ms: None,
            error: Some(error.to_string()),
        },
        Err(_) => ServerPing {
            server_id: server.id.clone(),
            latency_ms: None,
            error: Some("timeout".into()),
        },
    }
}

fn server_endpoint(server: &Server) -> (String, u16) {
    match &server.protocol {
        nimbo_subscription::Protocol::Vless(config) => (config.address.clone(), config.port),
        nimbo_subscription::Protocol::Vmess(config) => (config.address.clone(), config.port),
        nimbo_subscription::Protocol::Trojan(config) => (config.address.clone(), config.port),
        nimbo_subscription::Protocol::Shadowsocks(config) => (config.address.clone(), config.port),
        nimbo_subscription::Protocol::Hysteria2(config) => (config.address.clone(), config.port),
        nimbo_subscription::Protocol::Naive(config) => (config.address.clone(), config.port),
        nimbo_subscription::Protocol::Awg(config) => (config.address.clone(), config.port),
        nimbo_subscription::Protocol::TrustTunnel(config) => (config.address.clone(), config.port),
    }
}

/// Protocols whose remote transport is owned by a local sidecar process.
fn is_sidecar_protocol(protocol: &nimbo_subscription::Protocol) -> bool {
    matches!(
        protocol,
        nimbo_subscription::Protocol::Awg(_)
            | nimbo_subscription::Protocol::Naive(_)
            | nimbo_subscription::Protocol::TrustTunnel(_)
    )
}

fn prepare_naive_runtime(
    app: &AppHandle,
    mut server: Server,
) -> Result<(Server, Option<std::process::Child>), String> {
    let nimbo_subscription::Protocol::Naive(config) = &mut server.protocol else {
        return Ok((server, None));
    };

    let listener = std::net::TcpListener::bind(("127.0.0.1", 0))
        .map_err(|e| format!("Не удалось выбрать локальный порт NaiveProxy: {e}"))?;
    let local_port = listener
        .local_addr()
        .map_err(|e| format!("Не удалось определить локальный порт NaiveProxy: {e}"))?
        .port();
    drop(listener);

    // Подготавливаем бинарник и лог до создания файла с учётными данными.
    // Так пароль не останется на диске, если подготовка окружения завершится ошибкой.
    let binary = ensure_naive_binary(app)?;
    let runtime_dir = nimbo_data_dir()?.join("runtime");
    std::fs::create_dir_all(&runtime_dir)
        .map_err(|e| format!("Не удалось создать папку NaiveProxy: {e}"))?;
    let log_path = runtime_dir.join("naive.log");
    rotate_runtime_log(&log_path)?;
    let stdout = OpenOptions::new()
        .create(true)
        .append(true)
        .open(&log_path)
        .map_err(|e| format!("Не удалось открыть лог NaiveProxy: {e}"))?;
    let stderr = stdout
        .try_clone()
        .map_err(|e| format!("Не удалось открыть лог NaiveProxy: {e}"))?;

    let config_path = runtime_dir.join("naive-config.json");
    let scheme = match config.transport {
        NaiveTransport::Https => "https",
        NaiveTransport::Quic => "quic",
    };
    let host = if config.address.contains(':') && !config.address.starts_with('[') {
        format!("[{}]", config.address)
    } else {
        config.address.clone()
    };
    let mut proxy_url = url::Url::parse(&format!("{scheme}://{host}:{}", config.port))
        .map_err(|e| format!("Некорректный адрес NaiveProxy: {e}"))?;
    proxy_url
        .set_username(&config.username)
        .map_err(|_| "Некорректное имя пользователя NaiveProxy".to_string())?;
    proxy_url
        .set_password(Some(&config.password))
        .map_err(|_| "Некорректный пароль NaiveProxy".to_string())?;
    let bytes = serde_json::to_vec_pretty(&serde_json::json!({
        "listen": format!("socks://127.0.0.1:{local_port}"),
        "proxy": proxy_url.as_str(),
    }))
    .map_err(|e| format!("Не удалось собрать конфиг NaiveProxy: {e}"))?;
    if let Err(error) = std::fs::write(&config_path, bytes) {
        let _ = std::fs::remove_file(&config_path);
        return Err(format!("Не удалось записать конфиг NaiveProxy: {error}"));
    }

    let mut command = Command::new(&binary);
    command
        .arg(&config_path)
        .current_dir(binary.parent().unwrap_or_else(|| Path::new(".")))
        .stdin(Stdio::null())
        .stdout(Stdio::from(stdout))
        .stderr(Stdio::from(stderr));
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x08000000);
    }

    let mut child = match command.spawn() {
        Ok(child) => child,
        Err(error) => {
            let _ = std::fs::remove_file(&config_path);
            return Err(format!("Не удалось запустить NaiveProxy: {error}"));
        }
    };
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(6);
    let mut ready = false;
    while std::time::Instant::now() < deadline {
        if let Ok(Some(status)) = child.try_wait() {
            let _ = std::fs::remove_file(&config_path);
            return Err(format!(
                "NaiveProxy завершился до открытия локального порта: {status}"
            ));
        }
        if TcpStream::connect(("127.0.0.1", local_port)).is_ok() {
            ready = true;
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    // Конфиг содержит пароль и нужен NaiveProxy только во время запуска.
    let _ = std::fs::remove_file(&config_path);
    if !ready {
        let _ = child.kill();
        let _ = child.wait();
        return Err(format!(
            "NaiveProxy запущен, но локальный SOCKS-порт {local_port} не открылся"
        ));
    }

    config.local_port = Some(local_port);
    Ok((server, Some(child)))
}

fn ensure_naive_binary(app: &AppHandle) -> Result<PathBuf, String> {
    if let Some(path) = std::env::var_os("NIMBO_NAIVE_PATH").map(PathBuf::from) {
        if path.is_file() {
            return Ok(path);
        }
    }
    let data_binary = nimbo_data_dir()?.join("bin").join(naive_exe_name());
    if data_binary.is_file() {
        if verify_naive_binary(&data_binary).is_ok() {
            return Ok(data_binary);
        }
        let _ = std::fs::remove_file(&data_binary);
    }

    let source = find_existing_path(naive_candidate_paths(app)?)
        .ok_or_else(|| "Бинарник NaiveProxy не найден в составе Nimbo.".to_string())?;
    verify_naive_binary(&source)?;
    let bin_dir = data_binary
        .parent()
        .ok_or_else(|| "Некорректный путь NaiveProxy.".to_string())?;
    std::fs::create_dir_all(bin_dir)
        .map_err(|e| format!("Не удалось создать папку NaiveProxy: {e}"))?;
    std::fs::copy(&source, &data_binary)
        .map_err(|e| format!("Не удалось установить NaiveProxy: {e}"))?;
    if let Err(error) = verify_naive_binary(&data_binary) {
        let _ = std::fs::remove_file(&data_binary);
        return Err(error);
    }
    mark_naive_executable(&data_binary)?;
    Ok(data_binary)
}

fn verify_naive_binary(path: &Path) -> Result<(), String> {
    let expected = expected_naive_binary_sha256().ok_or_else(|| {
        format!(
            "NaiveProxy пока не собран для {}-{}",
            std::env::consts::OS,
            std::env::consts::ARCH
        )
    })?;
    let bytes = std::fs::read(path).map_err(|e| format!("Не удалось проверить NaiveProxy: {e}"))?;
    let actual = format!("{:x}", Sha256::digest(bytes));
    if actual.eq_ignore_ascii_case(expected) {
        Ok(())
    } else {
        Err("Контрольная сумма NaiveProxy не совпала.".to_string())
    }
}

fn expected_naive_binary_sha256() -> Option<&'static str> {
    #[cfg(all(target_os = "windows", target_arch = "x86_64"))]
    {
        return Some("ecf6f56a834a3e945e703ddb766b32c8c474e9767d472bb0b45177c33300aa79");
    }
    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    {
        return Some("f86c52be454eebc9134aad476f3fe91fcf90df7200c3df262a4d0a3d2de85464");
    }
    #[allow(unreachable_code)]
    None
}

fn naive_candidate_paths(app: &AppHandle) -> Result<Vec<PathBuf>, String> {
    let mut paths = Vec::new();
    let platform = if cfg!(windows) {
        "windows-x64"
    } else {
        "linux-x64"
    };
    if let Ok(resource) = app.path().resource_dir() {
        paths.push(
            resource
                .join("resources")
                .join("naive")
                .join(platform)
                .join(naive_exe_name()),
        );
        paths.push(resource.join("naive").join(platform).join(naive_exe_name()));
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            paths.push(dir.join("bin").join(naive_exe_name()));
            paths.push(
                dir.join("resources")
                    .join("naive")
                    .join(platform)
                    .join(naive_exe_name()),
            );
        }
    }
    if let Ok(cwd) = std::env::current_dir() {
        paths.push(
            cwd.join("resources")
                .join("naive")
                .join(platform)
                .join(naive_exe_name()),
        );
        paths.push(
            cwd.join("apps")
                .join("ui")
                .join("src-tauri")
                .join("resources")
                .join("naive")
                .join(platform)
                .join(naive_exe_name()),
        );
    }
    Ok(paths)
}

fn naive_exe_name() -> &'static str {
    if cfg!(windows) {
        "naive.exe"
    } else {
        "naive"
    }
}

#[cfg(unix)]
fn mark_naive_executable(path: &Path) -> Result<(), String> {
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755))
        .map_err(|e| format!("Не удалось выдать права на запуск NaiveProxy: {e}"))
}

#[cfg(not(unix))]
fn mark_naive_executable(_path: &Path) -> Result<(), String> {
    Ok(())
}

fn stop_child(child: &mut Option<std::process::Child>) {
    if let Some(mut child) = child.take() {
        let _ = child.kill();
        let _ = child.wait();
    }
}

async fn connect_system_proxy(
    app: &AppHandle,
    state: &AppState,
    server: Server,
    snapshot: &PersistedState,
) -> Result<(), String> {
    // Capture the original endpoint before AWG/Naive replace it with a local hop.
    let ping_config_identity = diagnostic_identity(snapshot, &server);
    stop_runtime(state)?;

    let ports = ProxyPorts::default();
    let (server, awg) = crate::awg_runtime::prepare(app, server)?;
    let (server, trusttunnel) = crate::trusttunnel_runtime::prepare(app, server, None)?;
    let (server, mut naive) = prepare_naive_runtime(app, server)?;
    let mut config = match build_runtime_xray_config(&server, snapshot, ports) {
        Ok(value) => value,
        Err(error) => {
            stop_child(&mut naive);
            return Err(error);
        }
    };
    // Diagnostics are optional: prepare commits its cloned config only on
    // success. A busy port/missing capability must not prevent VPN startup.
    let ping_route = prepare_runtime_ping_route(&server, snapshot, &mut config);
    let config_path = match write_xray_config(&config) {
        Ok(path) => path,
        Err(error) => {
            stop_child(&mut naive);
            return Err(error);
        }
    };
    let xray_path = match ensure_xray_binary(app).await {
        Ok(path) => path,
        Err(error) => {
            stop_child(&mut naive);
            return Err(error);
        }
    };

    let mut child = match spawn_xray(&xray_path, &config_path) {
        Ok(child) => child,
        Err(error) => {
            stop_child(&mut naive);
            return Err(error);
        }
    };
    if let Err(error) = wait_for_xray_port(&mut child, ports.socks, XRAY_PORT_TIMEOUT) {
        let _ = child.kill();
        let _ = child.wait();
        stop_child(&mut naive);
        return Err(error);
    }
    let proxy_snapshot = match apply_system_proxy(ports) {
        Ok(snapshot) => snapshot,
        Err(error) => {
            let _ = child.kill();
            let _ = child.wait();
            stop_child(&mut naive);
            return Err(error);
        }
    };
    if let Err(error) = state.mutate(|s| {
        s.pending_system_proxy_snapshot = proxy_snapshot.clone();
    }) {
        let _ = child.kill();
        let _ = child.wait();
        let _ = restore_system_proxy(proxy_snapshot);
        stop_child(&mut naive);
        return Err(format!(
            "Не удалось сохранить снимок системного proxy: {error}"
        ));
    }

    state.runtime(|runtime| {
        runtime.ping_route = ping_route;
        runtime.ping_config_identity = ping_config_identity;
        runtime.ad_blocking_active = snapshot.preferences.ad_blocking_enabled;
        runtime.xray = Some(child);
        runtime.naive = naive;
        runtime.awg = awg;
        runtime.trusttunnel = trusttunnel;
        runtime.system_proxy_snapshot = proxy_snapshot;
    });

    Ok(())
}

async fn connect_both(
    app: &AppHandle,
    state: &AppState,
    server: Server,
    snapshot: &PersistedState,
    status: TunInstallStatus,
) -> Result<(), String> {
    connect_tun(app, state, server, snapshot, status).await?;

    let ports = ProxyPorts::default();
    match apply_system_proxy(ports) {
        Ok(proxy_snapshot) => {
            if let Err(error) = state.mutate(|s| {
                s.pending_system_proxy_snapshot = proxy_snapshot.clone();
            }) {
                let _ = restore_system_proxy(proxy_snapshot);
                stop_runtime(state)?;
                return Err(format!(
                    "Не удалось сохранить снимок системного proxy: {error}"
                ));
            }
            state.runtime(|runtime| {
                runtime.system_proxy_snapshot = proxy_snapshot;
            });
        }
        Err(error) => {
            stop_runtime(state)?;
            return Err(error);
        }
    }
    Ok(())
}

#[cfg(target_os = "linux")]
fn linux_helper_core_matches_pin() -> bool {
    // Service-owned location from apps/service/src/platform_linux.rs; read-only
    // verification. Replacement still uses the existing pkexec install flow.
    std::fs::read("/usr/local/lib/nimbo/xray")
        .ok()
        .is_some_and(|bytes| {
            crate::xray_release::current()
                .is_ok_and(|asset| asset.verify_file("xray", &bytes).is_ok())
        })
}

async fn connect_tun(
    app: &AppHandle,
    state: &AppState,
    server: Server,
    snapshot: &PersistedState,
    _status: TunInstallStatus,
) -> Result<(), String> {
    // Capture the original endpoint before AWG/Naive replace it with a local hop.
    let ping_config_identity = diagnostic_identity(snapshot, &server);
    stop_runtime(state)?;

    let ports = ProxyPorts::default();
    #[cfg_attr(target_os = "linux", allow(unused_variables))]
    let default_route = current_default_ipv4_route();
    let mut server = server;
    if let nimbo_subscription::Protocol::Awg(config) = &mut server.protocol {
        *config = nimbo_subscription::parser::awg::parse_ini(&config.config)
            .map_err(|_| "Некорректная конфигурация AWG")?;
    }
    // The TrustTunnel sidecar must dial exactly the addresses that bypass the
    // tunnel, otherwise its own traffic would loop back into Xray's TUN. Both
    // lists therefore come from one resolution.
    let trusttunnel_pins = match &server.protocol {
        nimbo_subscription::Protocol::TrustTunnel(config) => {
            let pins = trusttunnel_pinned_addresses(config).await;
            if pins.is_empty() {
                return Err(
                    "Для TrustTunnel в режиме TUN нужен доступный IPv4-адрес сервера".into(),
                );
            }
            Some(pins)
        }
        _ => None,
    };
    let bypass_ips = match &trusttunnel_pins {
        Some(pins) => {
            let mut ips: Vec<String> = Vec::new();
            for pin in pins {
                if let Some((ip, _)) = pin.rsplit_once(':') {
                    if !ips.iter().any(|known| known == ip) {
                        ips.push(ip.to_string());
                    }
                }
            }
            ips
        }
        None => resolve_server_ipv4s(&server).await,
    };
    let is_awg = matches!(&server.protocol, nimbo_subscription::Protocol::Awg(_));
    if is_awg {
        let ip = bypass_ips.first().and_then(|value| value.parse::<Ipv4Addr>().ok())
            .ok_or("Для AWG в режиме TUN нужен доступный IPv4 Endpoint; IPv6 Endpoint поддерживается в режиме системного proxy")?;
        crate::awg_runtime::pin(&mut server, IpAddr::V4(ip))?;
    }
    let awg_route = if is_awg {
        Some(crate::awg_routes::AwgBypass::install(&bypass_ips)?)
    } else {
        None
    };
    #[cfg(windows)]
    if let Some(route) = &awg_route {
        let pending = TunRuntimeSnapshot {
            awg_bypass_routes: route.snapshot(),
            bypass_ips: bypass_ips.clone(),
            gateway: None,
            interface_index: None,
            firewall_policy: Vec::new(),
        };
        state
            .mutate(|s| s.pending_tun_snapshot = Some(pending))
            .map_err(|_| "Не удалось сохранить снимок маршрута AWG")?;
    }
    let (server, awg) = crate::awg_runtime::prepare(app, server)?;
    let (server, trusttunnel) =
        crate::trusttunnel_runtime::prepare(app, server, trusttunnel_pins.as_deref())?;
    let (server, mut naive) = prepare_naive_runtime(app, server)?;
    let mut config = match build_runtime_xray_config(&server, snapshot, ports) {
        Ok(value) => value,
        Err(error) => {
            stop_child(&mut naive);
            return Err(error);
        }
    };
    add_native_tun_inbound(
        &mut config,
        snapshot.preferences.tunnel_mtu,
        &snapshot.preferences.tunnel_dns,
    );
    // Diagnostics are optional: prepare commits its cloned config only on
    // success. A busy port/missing capability must not prevent VPN startup.
    let ping_route = prepare_runtime_ping_route(&server, snapshot, &mut config);
    let config_path = match write_xray_config(&config) {
        Ok(path) => path,
        Err(error) => {
            stop_child(&mut naive);
            return Err(error);
        }
    };
    let xray_path = match ensure_xray_binary(app).await {
        Ok(path) => path,
        Err(error) => {
            stop_child(&mut naive);
            return Err(error);
        }
    };
    #[cfg(not(target_os = "linux"))]
    if let Err(error) = prepare_tun_runtime_files(app) {
        stop_child(&mut naive);
        return Err(error);
    }

    // На Linux TUN поднимает привилегированный хелпер: GUI работает под
    // обычным пользователем и не может создать интерфейс. Соединение с
    // хелпером остаётся открытым — если Nimbo упадёт, туннель погаснет сам.
    #[cfg(target_os = "linux")]
    {
        // Служба запускает ядро от root, поэтому берёт его только из своего
        // каталога. Если ядра там ещё нет, один раз просим права и кладём.
        if !crate::helper_linux::status()
            .map(|state| state.core_ready)
            .unwrap_or(false)
            || !linux_helper_core_matches_pin()
        {
            if let Err(error) = crate::helper_linux::install_core(app, &xray_path) {
                stop_child(&mut naive);
                return Err(error);
            }
        }

        if !linux_helper_core_matches_pin() {
            stop_child(&mut naive);
            return Err(format!(
                "The Linux helper kernel does not match verified Xray {}",
                crate::xray_release::release().version
            ));
        }
        let config = match std::fs::read_to_string(&config_path) {
            Ok(config) => config,
            Err(error) => {
                stop_child(&mut naive);
                return Err(format!("Не удалось прочитать конфиг ядра: {error}"));
            }
        };
        let request = nimbo_ipc::TunRequest {
            config,
            interface: TUN_INTERFACE_NAME.to_string(),
            bypass_ips: bypass_ips.clone(),
            dns: vec![TUN_DNS_PRIMARY.to_string(), TUN_DNS_SECONDARY.to_string()],
            kill_switch: snapshot.preferences.connection_kill_switch,
        };
        let session = match crate::helper_linux::TunSession::up(request) {
            Ok(session) => session,
            Err(error) => {
                stop_child(&mut naive);
                return Err(error);
            }
        };
        state.runtime(|runtime| {
            runtime.ping_route = ping_route;
            runtime.ping_config_identity = ping_config_identity;
            runtime.ad_blocking_active = snapshot.preferences.ad_blocking_enabled;
            runtime.tun_session = Some(session);
            runtime.naive = naive.take();
            runtime.awg = awg;
            runtime.trusttunnel = trusttunnel;
            runtime.awg_route = awg_route;
            runtime.tun_snapshot = Some(TunRuntimeSnapshot {
                awg_bypass_routes: Vec::new(),
                bypass_ips: bypass_ips.clone(),
                gateway: None,
                interface_index: None,
                firewall_policy: Vec::new(),
            });
        });
        Ok(())
    }

    #[cfg(not(target_os = "linux"))]
    {
        let mut xray = match spawn_xray(&xray_path, &config_path) {
            Ok(child) => child,
            Err(error) => {
                stop_child(&mut naive);
                return Err(error);
            }
        };
        if let Err(error) = wait_for_xray_port(&mut xray, ports.socks, XRAY_TUN_PORT_TIMEOUT) {
            let _ = xray.kill();
            let _ = xray.wait();
            stop_child(&mut naive);
            return Err(error);
        }

        let mut tun_snapshot = TunRuntimeSnapshot {
            awg_bypass_routes: awg_route
                .as_ref()
                .map(|route| route.snapshot())
                .unwrap_or_default(),
            bypass_ips,
            gateway: if is_awg {
                None
            } else {
                default_route.as_ref().map(|route| route.gateway.clone())
            },
            interface_index: default_route.as_ref().map(|route| route.interface_index),
            firewall_policy: Vec::new(),
        };

        if let Err(error) = wait_for_native_tun_interface() {
            let _ = xray.kill();
            let _ = xray.wait();
            let _ = cleanup_tun(Some(tun_snapshot));
            stop_child(&mut naive);
            return Err(error);
        }
        // Kill switch включается только когда интерфейс уже поднят: раньше него
        // блокировать нечего, а лишний блок оставил бы пользователя без сети.
        if snapshot.preferences.connection_kill_switch {
            tun_snapshot.firewall_policy =
                apply_windows_kill_switch(&tun_snapshot.bypass_ips, &xray_path);
        }

        if let Err(error) = state.mutate(|s| s.pending_tun_snapshot = Some(tun_snapshot.clone())) {
            let _ = xray.kill();
            let _ = xray.wait();
            let _ = cleanup_tun(Some(tun_snapshot));
            stop_child(&mut naive);
            return Err(format!("Не удалось сохранить снимок TUN: {error}"));
        }

        state.runtime(|runtime| {
            runtime.ping_route = ping_route;
            runtime.ping_config_identity = ping_config_identity;
            runtime.ad_blocking_active = snapshot.preferences.ad_blocking_enabled;
            runtime.xray = Some(xray);
            runtime.naive = naive;
            runtime.awg = awg;
            runtime.trusttunnel = trusttunnel;
            runtime.awg_route = awg_route;
            runtime.tun_snapshot = Some(tun_snapshot);
        });

        Ok(())
    }
}

#[cfg(not(target_os = "linux"))]
fn prepare_tun_runtime_files(app: &AppHandle) -> Result<(), String> {
    let bin_dir = nimbo_data_dir()?.join("bin");
    std::fs::create_dir_all(&bin_dir).map_err(|e| format!("Не удалось создать папку TUN: {e}"))?;

    let tun2socks_source = find_existing_path(tun2socks_candidate_paths(app)?)
        .ok_or_else(|| "tun2socks.exe не найден после установки TUN.".to_string())?;
    let wintun_source = find_existing_path(wintun_candidate_paths(app)?)
        .ok_or_else(|| "wintun.dll не найден после установки TUN.".to_string())?;

    let tun2socks_path = bin_dir.join(tun2socks_name());
    let wintun_path = bin_dir.join(wintun_name());
    copy_tun_file(&tun2socks_source, &tun2socks_path)?;
    copy_tun_file(&wintun_source, &wintun_path)?;

    Ok(())
}

#[derive(Debug, Clone)]
struct DefaultIpv4Route {
    gateway: String,
    interface_index: u32,
}

#[cfg(windows)]
fn current_default_ipv4_route() -> Option<DefaultIpv4Route> {
    let output = hidden_output_command("powershell")
        .arg("-NoProfile")
        .arg("-ExecutionPolicy")
        .arg("Bypass")
        .arg("-Command")
        .arg(
            "$r = Get-NetRoute -DestinationPrefix '0.0.0.0/0' -AddressFamily IPv4 -ErrorAction SilentlyContinue | \
             Where-Object { $_.NextHop -and $_.NextHop -ne '0.0.0.0' } | \
             Sort-Object RouteMetric,InterfaceMetric | Select-Object -First 1; \
             if ($r) { Write-Output (\"{0}|{1}\" -f $r.NextHop, $r.InterfaceIndex) }",
        )
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&output.stdout);
    let mut parts = text.trim().split('|');
    let gateway = parts.next()?.trim().to_string();
    let interface_index = parts.next()?.trim().parse().ok()?;
    if gateway.is_empty() {
        return None;
    }
    Some(DefaultIpv4Route {
        gateway,
        interface_index,
    })
}

/// MTU по умолчанию: столько же, сколько у обычного Ethernet.
const TUN_DEFAULT_MTU: u32 = 1500;

fn add_native_tun_inbound(config: &mut serde_json::Value, mtu: u32, dns: &str) {
    let Some(inbounds) = config
        .get_mut("inbounds")
        .and_then(serde_json::Value::as_array_mut)
    else {
        return;
    };
    if inbounds
        .iter()
        .any(|inbound| inbound.get("tag").and_then(serde_json::Value::as_str) == Some("tun-in"))
    {
        return;
    }

    // Заниженный MTU — лекарство от подвисаний на маршрутах, где большие
    // пакеты режутся молча. Значения вне разумных границ туннель бы сломали.
    let mtu = if mtu == 0 {
        TUN_DEFAULT_MTU
    } else {
        mtu.clamp(576, 9000)
    };
    let dns_servers: Vec<String> = dns
        .split(',')
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_string)
        .collect();
    let dns_servers = if dns_servers.is_empty() {
        vec![TUN_DNS_PRIMARY.to_string(), TUN_DNS_SECONDARY.to_string()]
    } else {
        dns_servers
    };

    inbounds.insert(
        0,
        serde_json::json!({
            "tag": "tun-in",
            "protocol": "tun",
            "settings": {
                "name": TUN_INTERFACE_NAME,
                "mtu": mtu,
                "gateway": [TUN_GATEWAY_CIDR, TUN_IPV6_GATEWAY_CIDR],
                "dns": dns_servers,
                "userLevel": 0,
                "autoSystemRoutingTable": ["0.0.0.0/0", "::/0"],
                "autoOutboundsInterface": "auto"
            },
            "sniffing": {
                "enabled": true,
                "destOverride": ["http", "tls", "quic", "fakedns"],
                "routeOnly": false
            }
        }),
    );
}

#[cfg(windows)]
fn wait_for_native_tun_interface() -> Result<(), String> {
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    loop {
        if native_tun_interface_exists() {
            return Ok(());
        }
        if std::time::Instant::now() >= deadline {
            return Err(format!(
                "Xray не поднял TUN-интерфейс {TUN_INTERFACE_NAME}.{}",
                recent_xray_log_suffix()
            ));
        }
        std::thread::sleep(std::time::Duration::from_millis(160));
    }
}

#[cfg(windows)]
fn native_tun_interface_exists() -> bool {
    let escaped = TUN_INTERFACE_NAME.replace('\'', "''");
    let script = format!(
        "if (Get-NetAdapter -Name '{escaped}' -ErrorAction SilentlyContinue) {{ exit 0 }} else {{ exit 1 }}"
    );
    hidden_command("powershell")
        .arg("-NoProfile")
        .arg("-ExecutionPolicy")
        .arg("Bypass")
        .arg("-Command")
        .arg(script)
        .status()
        .map(|status| status.success())
        .unwrap_or(false)
}

#[cfg(not(windows))]
fn wait_for_native_tun_interface() -> Result<(), String> {
    Ok(())
}

#[cfg(not(windows))]
fn current_default_ipv4_route() -> Option<DefaultIpv4Route> {
    None
}

async fn resolve_server_ipv4s(server: &Server) -> Vec<String> {
    if let nimbo_subscription::Protocol::TrustTunnel(config) = &server.protocol {
        let mut ips = Vec::new();
        for (host, port) in crate::trusttunnel_runtime::dial_endpoints(config) {
            for ip in resolve_host_ipv4s(host, port).await {
                if !ips.contains(&ip) {
                    ips.push(ip);
                }
            }
        }
        return ips;
    }
    let (host, port) = server_endpoint(server);
    resolve_host_ipv4s(host, port).await
}

/// IPv4 `ip:port` for every TrustTunnel endpoint, in the link's order.
async fn trusttunnel_pinned_addresses(
    config: &nimbo_subscription::TrustTunnelConfig,
) -> Vec<String> {
    let mut pins = Vec::new();
    for (host, port) in crate::trusttunnel_runtime::dial_endpoints(config) {
        for ip in resolve_host_ipv4s(host, port).await {
            let pin = format!("{ip}:{port}");
            if !pins.contains(&pin) {
                pins.push(pin);
            }
        }
    }
    pins
}

async fn resolve_host_ipv4s(host: String, port: u16) -> Vec<String> {
    if let Ok(IpAddr::V4(ip)) = host.parse::<IpAddr>() {
        return vec![ip.to_string()];
    }

    let mut ips = Vec::new();
    if let Ok(addrs) = (host.as_str(), port).to_socket_addrs() {
        for addr in addrs {
            if let IpAddr::V4(ip) = addr.ip() {
                push_real_ipv4(&mut ips, ip);
            }
        }
    }

    if ips.is_empty() {
        for ip in resolve_ipv4s_via_doh(&host).await {
            push_real_ipv4(&mut ips, ip);
        }
    }

    ips
}

fn push_real_ipv4(ips: &mut Vec<String>, ip: Ipv4Addr) {
    if is_fake_dns_ipv4(ip) {
        return;
    }
    let ip = ip.to_string();
    if !ips.contains(&ip) {
        ips.push(ip);
    }
}

fn is_fake_dns_ipv4(ip: Ipv4Addr) -> bool {
    let octets = ip.octets();
    octets[0] == 198 && matches!(octets[1], 18 | 19)
}

async fn resolve_ipv4s_via_doh(host: &str) -> Vec<Ipv4Addr> {
    let Ok(client) = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(5))
        .build()
    else {
        return Vec::new();
    };

    let mut ips = Vec::new();
    for endpoint in [
        "https://cloudflare-dns.com/dns-query",
        "https://dns.google/resolve",
    ] {
        let Ok(mut url) = url::Url::parse(endpoint) else {
            continue;
        };
        url.query_pairs_mut()
            .append_pair("name", host)
            .append_pair("type", "A");

        let Ok(response) = client
            .get(url)
            .header(reqwest::header::ACCEPT, "application/dns-json")
            .send()
            .await
        else {
            continue;
        };
        if !response.status().is_success() {
            continue;
        }
        let Ok(text) = response.text().await else {
            continue;
        };
        let Ok(body) = serde_json::from_str::<serde_json::Value>(&text) else {
            continue;
        };
        let Some(answers) = body.get("Answer").and_then(serde_json::Value::as_array) else {
            continue;
        };
        for answer in answers {
            let is_a_record = answer.get("type").and_then(serde_json::Value::as_u64) == Some(1);
            if !is_a_record {
                continue;
            }
            let Some(data) = answer.get("data").and_then(serde_json::Value::as_str) else {
                continue;
            };
            let Ok(ip) = data.parse::<Ipv4Addr>() else {
                continue;
            };
            if !ips.contains(&ip) {
                ips.push(ip);
            }
        }
        if !ips.is_empty() {
            break;
        }
    }
    ips
}

// Apply after the provider template merge. An overlap with one template
// matcher must not discard the rest of the Gaming destinations. Keep
// explicit user, block and service rules ahead of these defaults.
fn apply_gaming_routing(config: &mut serde_json::Value) -> Result<(), String> {
    for inbound in config
        .get_mut("inbounds")
        .and_then(|v| v.as_array_mut())
        .into_iter()
        .flatten()
    {
        if matches!(inbound["protocol"].as_str(), Some("socks" | "http"))
            && inbound["sniffing"]["enabled"] != true
        {
            inbound["sniffing"] = serde_json::json!({
                "enabled":true, "routeOnly":true, "destOverride":["http","tls","quic"]
            });
        }
    }
    let rules = config
        .pointer_mut("/routing/rules")
        .and_then(serde_json::Value::as_array_mut)
        .ok_or("В конфигурации Gaming нет правил маршрутизации")?;
    let at = rules
        .iter()
        .position(|rule| {
            let Some(fields) = rule.as_object() else {
                return false;
            };
            (fields.contains_key("balancerTag") || fields.contains_key("outboundTag"))
                && fields.keys().all(|key| {
                    matches!(
                        key.as_str(),
                        "type" | "network" | "port" | "outboundTag" | "balancerTag" | "ruleTag"
                    )
                })
                && fields
                    .get("port")
                    .is_none_or(|v| v == "0-65535" || v == "1-65535")
                && fields
                    .get("outboundTag")
                    .is_none_or(|v| v != "block" && v != "reject")
        })
        .unwrap_or(rules.len());
    rules.splice(
        at..at,
        [
            serde_json::json!({"type":"field","domain":[
            "domain:ru","domain:su","domain:xn--p1ai","domain:vk.com","domain:vkuser.net",
            "domain:userapi.com","domain:yandex.net","domain:yastatic.net","domain:yandex.com",
            "domain:ozonusercontent.com","domain:wbstatic.net","domain:tinkoff.com"
        ],"outboundTag":"direct"}),
            serde_json::json!({"type":"field","ip":["geoip:ru"],"outboundTag":"direct"}),
        ],
    );
    Ok(())
}

fn build_runtime_xray_config(
    server: &Server,
    snapshot: &PersistedState,
    ports: ProxyPorts,
) -> Result<serde_json::Value, String> {
    if let nimbo_subscription::Protocol::Awg(config) = &server.protocol {
        if config
            .local_socks
            .as_ref()
            .filter(|s| s.port != 0 && !s.username.is_empty() && s.password.len() >= 16)
            .is_none()
        {
            return Err("AWG runtime ещё не готов".into());
        }
    }
    let app_rules = combined_app_proxy_rules(snapshot, server);
    let mut builder = ConfigBuilder::new(ports)
        .server(server)
        .app_routing_rules(xray_app_rules(&app_rules))
        .profile_routing_rules(xray_routing_profile_rules(snapshot, &app_rules))
        .routing_modules(snapshot.routing_modules.clone())
        .block_socks_udp(snapshot.block_socks_udp);
    if snapshot.require_socks_auth {
        builder = builder.socks_auth(&snapshot.socks_username, &snapshot.socks_password);
    }

    let base_config = builder.build();
    let base_value = serde_json::to_value(&base_config)
        .map_err(|e| format!("Не удалось собрать базовый Xray config: {e}"))?;

    let owning_subscription = snapshot
        .subscriptions
        .iter()
        .find(|sub| sub.servers.iter().any(|srv| srv.id == server.id));
    let subscription_url = owning_subscription.map(|sub| sub.url.as_str());
    let template_key = server
        .xray_json_template_uuid
        .as_deref()
        .filter(|uuid| !uuid.trim().is_empty())
        .unwrap_or(DEFAULT_XRAY_TEMPLATE_KEY);
    let template = if matches!(&server.protocol, nimbo_subscription::Protocol::Awg(_)) {
        // Full Xray templates may route via balancers/foreign outbounds. AWG uses
        // the user's routing modules/profile with only the prepared AWG proxy.
        None
    } else {
        select_xray_template(snapshot, subscription_url, server, template_key)
    };

    let mut config = if let Some(template) = template {
        apply_xray_template(template.clone(), base_value, server)?
    } else {
        base_value
    };

    apply_runtime_preferences(
        &mut config,
        &snapshot.preferences,
        owning_subscription.and_then(|subscription| subscription.meta.tls_fragment.as_ref()),
    );
    if snapshot.session_gaming {
        apply_gaming_routing(&mut config)?;
    }
    crate::dpi_bypass::apply_runtime_bypass_and_gemini(&mut config, &snapshot.preferences);
    if matches!(&server.protocol, nimbo_subscription::Protocol::Awg(_)) {
        let outbound = nimbo_xray_config::outbound::server_to_outbound(server, XRAY_PROXY_TAG);
        let outbounds = config
            .get_mut("outbounds")
            .and_then(serde_json::Value::as_array_mut)
            .ok_or("Нет outbounds в конфигурации AWG")?;
        let proxy = outbounds
            .iter_mut()
            .find(|out| out.get("tag").and_then(serde_json::Value::as_str) == Some(XRAY_PROXY_TAG))
            .ok_or("Нет proxy outbound в конфигурации AWG")?;
        *proxy = serde_json::to_value(outbound).map_err(|_| "Не удалось настроить AWG outbound")?;
    }
    nimbo_xray_config::ad_blocking::apply(&mut config, snapshot.preferences.ad_blocking_enabled)
        .map_err(str::to_string)?;
    Ok(config)
}

fn apply_runtime_preferences(
    config: &mut serde_json::Value,
    preferences: &AppPreferences,
    provider_tls_fragment: Option<&TlsFragmentConfig>,
) {
    apply_inbound_preferences(config, preferences);
    apply_mux_preferences(config, preferences);
    apply_tls_fragmentation_preferences(config, preferences, provider_tls_fragment);
}

/// Tag of the freedom outbound that performs TLS ClientHello fragmentation.
const XRAY_FRAGMENT_TAG: &str = "fragment";

fn tls_fragmentation_config(
    preferences: &AppPreferences,
    provider: Option<&TlsFragmentConfig>,
) -> TlsFragmentConfig {
    provider.cloned().unwrap_or_else(|| TlsFragmentConfig {
        enabled: preferences.tunnel_tls_fragmentation,
        packets: "tlshello".into(),
        length: "100-200".into(),
        interval: "10-20".into(),
    })
}

/// Wires up Xray-style TLS fragmentation: a dedicated `freedom` outbound with a
/// `fragment` (packets=tlshello) setting, dialed through by the proxy outbound
/// via `streamSettings.sockopt.dialerProxy`. This splits the TLS ClientHello —
/// including the SNI — across several TCP segments so SNI-based DPI can't read
/// the hostname in one piece. Idempotent: removes its own outbound first so the
/// toggle can flip on/off without leaving stale config behind.
fn apply_tls_fragmentation_preferences(
    config: &mut serde_json::Value,
    preferences: &AppPreferences,
    provider: Option<&TlsFragmentConfig>,
) {
    let Some(outbounds) = config
        .get_mut("outbounds")
        .and_then(serde_json::Value::as_array_mut)
    else {
        return;
    };

    // Drop any fragment outbound we injected previously so re-applying is clean.
    outbounds.retain(|outbound| {
        outbound.get("tag").and_then(serde_json::Value::as_str) != Some(XRAY_FRAGMENT_TAG)
    });

    let fragment = tls_fragmentation_config(preferences, provider);
    let enabled = fragment.enabled;
    let packets = &fragment.packets;
    let length = &fragment.length;
    let interval = &fragment.interval;

    let mut proxy_count = 0usize;
    for outbound in outbounds.iter_mut() {
        let protocol = outbound
            .get("protocol")
            .and_then(serde_json::Value::as_str)
            .unwrap_or_default()
            .to_ascii_lowercase();
        if matches!(
            protocol.as_str(),
            "freedom"
                | "blackhole"
                | "dns"
                | "loopback"
                | "hysteria"
                | "hysteria2"
                | "hy2"
                | "wireguard"
        ) {
            if let Some(outbound) = outbound.as_object_mut() {
                if let Some(sockopt_obj) = outbound
                    .get_mut("streamSettings")
                    .and_then(|s| s.get_mut("sockopt"))
                    .and_then(serde_json::Value::as_object_mut)
                {
                    if sockopt_obj
                        .get("dialerProxy")
                        .and_then(serde_json::Value::as_str)
                        == Some(XRAY_FRAGMENT_TAG)
                    {
                        sockopt_obj.remove("dialerProxy");
                    }
                }
            }
            continue;
        }
        let network = outbound
            .get("streamSettings")
            .and_then(|s| s.get("network"))
            .and_then(serde_json::Value::as_str)
            .unwrap_or_default()
            .to_ascii_lowercase();
        let can_fragment_tls = !matches!(network.as_str(), "hysteria" | "quic" | "kcp" | "mkcp");
        if can_fragment_tls && enabled {
            proxy_count += 1;
        }
        if let Some(outbound) = outbound.as_object_mut() {
            let stream = outbound
                .entry("streamSettings")
                .or_insert_with(|| serde_json::json!({}));
            if let Some(stream_obj) = stream.as_object_mut() {
                let sockopt = stream_obj
                    .entry("sockopt")
                    .or_insert_with(|| serde_json::json!({}));
                if let Some(sockopt_obj) = sockopt.as_object_mut() {
                    if enabled && can_fragment_tls {
                        sockopt_obj.insert(
                            "dialerProxy".into(),
                            serde_json::Value::String(XRAY_FRAGMENT_TAG.into()),
                        );
                    } else if sockopt_obj
                        .get("dialerProxy")
                        .and_then(serde_json::Value::as_str)
                        == Some(XRAY_FRAGMENT_TAG)
                    {
                        sockopt_obj.remove("dialerProxy");
                    }
                }
            }
        }
    }

    if enabled && proxy_count > 0 {
        outbounds.push(serde_json::json!({
            "tag": XRAY_FRAGMENT_TAG,
            "protocol": "freedom",
            "settings": {
                "domainStrategy": "AsIs",
                "fragment": {
                    "packets": packets,
                    "length": length,
                    "interval": interval
                }
            }
        }));
    }
}

fn apply_inbound_preferences(config: &mut serde_json::Value, preferences: &AppPreferences) {
    let Some(inbounds) = config
        .get_mut("inbounds")
        .and_then(serde_json::Value::as_array_mut)
    else {
        return;
    };

    for inbound in inbounds {
        let protocol = inbound
            .get("protocol")
            .and_then(serde_json::Value::as_str)
            .unwrap_or_default();
        if protocol != "socks" && protocol != "http" {
            continue;
        }

        inbound["listen"] = serde_json::Value::String(
            if preferences.lan_allow_connections {
                "0.0.0.0"
            } else {
                "127.0.0.1"
            }
            .into(),
        );

        if preferences.tunnel_sniffing {
            inbound["sniffing"] = serde_json::json!({
                "enabled": true,
                "destOverride": ["http", "tls", "quic", "fakedns"],
                "routeOnly": false
            });
        } else if let Some(object) = inbound.as_object_mut() {
            object.remove("sniffing");
        }
    }
}

fn apply_mux_preferences(config: &mut serde_json::Value, preferences: &AppPreferences) {
    let Some(outbounds) = config
        .get_mut("outbounds")
        .and_then(serde_json::Value::as_array_mut)
    else {
        return;
    };

    let target_index = outbounds
        .iter()
        .position(|outbound| {
            outbound.get("tag").and_then(serde_json::Value::as_str) == Some(XRAY_PROXY_TAG)
        })
        .or_else(|| {
            outbounds.iter().position(|outbound| {
                let protocol = outbound
                    .get("protocol")
                    .and_then(serde_json::Value::as_str)
                    .unwrap_or_default();
                protocol != "freedom" && protocol != "blackhole"
            })
        });

    let Some(index) = target_index else {
        return;
    };

    outbounds[index]["mux"] = serde_json::json!({
        "enabled": preferences.tunnel_mux_enabled,
        "concurrency": preferences.tunnel_mux_concurrency,
        "xudpConcurrency": preferences.tunnel_xudp_concurrency,
        "xudpProxyUDP443": preferences.tunnel_xudp_udp443.as_str()
    });
}

// Diagnostic template lookup deliberately excludes the arbitrary single-cache
// fallback: a template from another subscription is never proof for this node.
fn diagnostic_template_for<'a>(
    snapshot: &'a PersistedState,
    server: &Server,
) -> Option<&'a serde_json::Value> {
    if is_sidecar_protocol(&server.protocol) {
        return None;
    }
    let owner = snapshot
        .subscriptions
        .iter()
        .find(|sub| sub.servers.iter().any(|s| s.id == server.id));
    let mut keys = server_xray_template_lookup_keys(server);
    keys.push(DEFAULT_XRAY_TEMPLATE_KEY.into());
    if let Some(owner) = owner {
        for key in &keys {
            if let Some(value) = snapshot
                .xray_templates
                .get(&namespaced_xray_template_key(&owner.url, key))
            {
                return Some(value);
            }
        }
    }
    for key in &keys {
        if let Some(value) = snapshot.xray_templates.get(key) {
            return Some(value);
        }
    }
    None
}

#[derive(Debug, Clone, Default)]
pub struct ServerInspectorMeta {
    pub id: String,
    pub name: String,
    pub subscription_url: String,
    pub host: String,
    pub port: u16,
    pub protocol: String,
    pub transport: String,
    pub security: String,
    pub sni: Option<String>,
    pub share_text: String,
    pub supports_speed_probe: bool,
}

pub fn server_summary_for_inspector(
    state: &AppState,
    server_id: &str,
) -> Option<ServerInspectorMeta> {
    let snap = state.snapshot();
    for sub in &snap.subscriptions {
        if let Some(srv) = sub.servers.iter().find(|s| s.id == server_id) {
            let (host, port, proto, transport, security, sni, supports_xray) =
                inspector_protocol_fields(&srv.protocol);
            let share_text = build_server_share_text(srv);
            return Some(ServerInspectorMeta {
                id: srv.id.clone(),
                name: srv.name.clone(),
                subscription_url: sub.url.clone(),
                host,
                port,
                protocol: proto,
                transport,
                security,
                sni,
                share_text,
                supports_speed_probe: supports_xray
                    || (snap.connected && snap.active_server_id.as_deref() == Some(server_id)),
            });
        }
    }
    None
}

fn network_xray_name(net: nimbo_subscription::Network) -> &'static str {
    use nimbo_subscription::Network;
    match net {
        Network::Tcp => "tcp",
        Network::Ws => "ws",
        Network::Grpc => "grpc",
        Network::H2 => "h2",
        Network::Xhttp => "xhttp",
        Network::HttpUpgrade => "httpupgrade",
        Network::Quic => "quic",
        Network::Kcp => "kcp",
    }
}

fn inspector_protocol_fields(
    protocol: &nimbo_subscription::Protocol,
) -> (String, u16, String, String, String, Option<String>, bool) {
    use nimbo_subscription::{NaiveTransport, Protocol, TrustTunnelUpstream};
    match protocol {
        Protocol::Vless(c) => (
            c.address.clone(),
            c.port,
            "VLESS".into(),
            network_xray_name(c.stream.network).to_uppercase(),
            format_sec(c.stream.security),
            c.stream.sni.clone(),
            true,
        ),
        Protocol::Vmess(c) => (
            c.address.clone(),
            c.port,
            "VMess".into(),
            network_xray_name(c.stream.network).to_uppercase(),
            format_sec(c.stream.security),
            c.stream.sni.clone(),
            true,
        ),
        Protocol::Trojan(c) => (
            c.address.clone(),
            c.port,
            "Trojan".into(),
            network_xray_name(c.stream.network).to_uppercase(),
            format_sec(c.stream.security),
            c.stream.sni.clone(),
            true,
        ),
        Protocol::Shadowsocks(c) => (
            c.address.clone(),
            c.port,
            "Shadowsocks".into(),
            c.method.clone(),
            "—".into(),
            None,
            true,
        ),
        Protocol::Hysteria2(c) => (
            c.address.clone(),
            c.port,
            "Hysteria2".into(),
            "QUIC".into(),
            "TLS".into(),
            c.sni.clone(),
            true,
        ),
        Protocol::Naive(c) => (
            c.address.clone(),
            c.port,
            "Naive".into(),
            if c.transport == NaiveTransport::Quic {
                "QUIC"
            } else {
                "HTTPS"
            }
            .into(),
            "TLS".into(),
            None,
            false,
        ),
        Protocol::Awg(c) => (
            if c.address.is_empty() {
                "AWG".into()
            } else {
                c.address.clone()
            },
            c.port,
            "AWG".into(),
            "UDP".into(),
            "Noise".into(),
            None,
            false,
        ),
        Protocol::TrustTunnel(c) => (
            c.address.clone(),
            c.port,
            "TrustTunnel".into(),
            if c.upstream == TrustTunnelUpstream::Http3 {
                "HTTP/3"
            } else {
                "HTTP/2"
            }
            .into(),
            "TLS".into(),
            c.custom_sni.clone(),
            false,
        ),
    }
}

fn format_sec(sec: nimbo_subscription::Security) -> String {
    match sec {
        nimbo_subscription::Security::None => "None".into(),
        nimbo_subscription::Security::Tls => "TLS".into(),
        nimbo_subscription::Security::Reality => "REALITY".into(),
    }
}

fn percent_encode_component(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for byte in raw.as_bytes() {
        match *byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(*byte as char);
            }
            b => {
                use std::fmt::Write;
                let _ = write!(&mut out, "%{b:02X}");
            }
        }
    }
    out
}

fn build_server_share_text(server: &Server) -> String {
    use base64::Engine;
    use nimbo_subscription::{Protocol, Security};
    let frag = percent_encode_component(&server.name);
    match &server.protocol {
        Protocol::Vless(c) => {
            let mut params = vec![format!("type={}", network_xray_name(c.stream.network))];
            let sec = match c.stream.security {
                Security::None => "none",
                Security::Tls => "tls",
                Security::Reality => "reality",
            };
            params.push(format!("security={sec}"));
            if let Some(flow) = c.flow.as_deref().filter(|s| !s.is_empty()) {
                params.push(format!("flow={}", percent_encode_component(flow)));
            }
            if let Some(sni) = c.stream.sni.as_deref().filter(|s| !s.is_empty()) {
                params.push(format!("sni={}", percent_encode_component(sni)));
            }
            if let Some(fp) = c.stream.fingerprint.as_deref().filter(|s| !s.is_empty()) {
                params.push(format!("fp={}", percent_encode_component(fp)));
            }
            if let Some(pbk) = c.stream.public_key.as_deref().filter(|s| !s.is_empty()) {
                params.push(format!("pbk={}", percent_encode_component(pbk)));
            }
            if let Some(sid) = c.stream.short_id.as_deref().filter(|s| !s.is_empty()) {
                params.push(format!("sid={}", percent_encode_component(sid)));
            }
            if let Some(svc) = c.stream.service_name.as_deref().filter(|s| !s.is_empty()) {
                params.push(format!("serviceName={}", percent_encode_component(svc)));
            }
            if let Some(path) = c.stream.path.as_deref().filter(|s| !s.is_empty()) {
                params.push(format!("path={}", percent_encode_component(path)));
            }
            format!(
                "vless://{}@{}:{}?{}#{}",
                c.uuid,
                c.address,
                c.port,
                params.join("&"),
                frag
            )
        }
        Protocol::Trojan(c) => {
            let mut params = vec![format!("type={}", network_xray_name(c.stream.network))];
            if let Some(sni) = c.stream.sni.as_deref().filter(|s| !s.is_empty()) {
                params.push(format!("sni={}", percent_encode_component(sni)));
            }
            format!(
                "trojan://{}@{}:{}?{}#{}",
                percent_encode_component(&c.password),
                c.address,
                c.port,
                params.join("&"),
                frag
            )
        }
        Protocol::Hysteria2(c) => {
            let mut params = Vec::new();
            if let Some(sni) = c.sni.as_deref().filter(|s| !s.is_empty()) {
                params.push(format!("sni={}", percent_encode_component(sni)));
            }
            if let Some(obfs) = c.obfs.as_deref().filter(|s| !s.is_empty()) {
                params.push(format!("obfs={}", percent_encode_component(obfs)));
            }
            if let Some(fm) = c.finalmask.as_deref().filter(|s| !s.is_empty()) {
                params.push(format!("fm={}", percent_encode_component(fm)));
            }
            let query = if params.is_empty() {
                String::new()
            } else {
                format!("?{}", params.join("&"))
            };
            format!(
                "hysteria2://{}@{}:{}{}#{}",
                percent_encode_component(&c.password),
                c.address,
                c.port,
                query,
                frag
            )
        }
        Protocol::Shadowsocks(c) => {
            let creds = base64::engine::general_purpose::URL_SAFE_NO_PAD
                .encode(format!("{}:{}", c.method, c.password));
            format!("ss://{creds}@{}:{}#{frag}", c.address, c.port)
        }
        Protocol::Vmess(c) => format!("vmess://{}:{} ({})", c.address, c.port, server.name),
        Protocol::Naive(c) => format!("naive://{}:{} ({})", c.address, c.port, server.name),
        Protocol::Awg(c) => format!(
            "awg://{}:{} ({})",
            if c.address.is_empty() {
                "endpoint"
            } else {
                c.address.as_str()
            },
            c.port,
            server.name
        ),
        Protocol::TrustTunnel(c) => format!("tt://{}:{} ({})", c.address, c.port, server.name),
    }
}

pub(crate) fn diagnostic_transport_template(
    snapshot: &PersistedState,
    server: &Server,
) -> Option<serde_json::Value> {
    // Sidecars own their remote transport; their prepared local ports do not
    // exist until the isolated runtime starts.
    if is_sidecar_protocol(&server.protocol) {
        return None;
    }
    let fragment = effective_probe_fragmentation(snapshot, server);
    let mut template = match diagnostic_template_for(snapshot, server) {
        Some(template) => template.clone(),
        None if fragment.enabled => serde_json::json!({}),
        None => return None,
    };
    if !template.is_object() {
        return Some(template);
    }
    if template.get("outbounds").is_none() {
        template["outbounds"] =
            serde_json::json!([nimbo_xray_config::outbound::server_to_outbound(
                server,
                XRAY_PROXY_TAG
            )]);
    }
    apply_tls_fragmentation_preferences(&mut template, &snapshot.preferences, Some(&fragment));
    Some(template)
}

fn effective_probe_fragmentation(snapshot: &PersistedState, server: &Server) -> TlsFragmentConfig {
    let provider = snapshot
        .subscriptions
        .iter()
        .find(|sub| sub.servers.iter().any(|node| node.id == server.id))
        .and_then(|sub| sub.meta.tls_fragment.as_ref());
    tls_fragmentation_config(&snapshot.preferences, provider)
}

// Used only in memory: neither serialized configuration nor its digest is logged.
pub(crate) fn diagnostic_identity(snapshot: &PersistedState, server: &Server) -> Option<[u8; 32]> {
    let bytes = serde_json::to_vec(&(
        &server.protocol,
        diagnostic_transport_template(snapshot, server),
        snapshot.core_profiles.preferred_core,
    ))
    .ok()?;
    Some(Sha256::digest(bytes).into())
}

fn same_diagnostic_config(a: &PersistedState, b: &PersistedState, server: &Server) -> bool {
    diagnostic_template_for(a, server) == diagnostic_template_for(b, server)
        && effective_probe_fragmentation(a, server) == effective_probe_fragmentation(b, server)
}

fn prepare_runtime_ping_route(
    server: &Server,
    snapshot: &PersistedState,
    config: &mut serde_json::Value,
) -> Option<crate::latency::PingRoute> {
    let route = crate::latency::PingRoute::prepare(server, config).ok()?;
    if is_sidecar_protocol(&server.protocol) {
        return Some(route);
    }
    // The diagnostic outbound was added after runtime preferences were applied.
    // Give it the same effective transport policy as the connected VPN route.
    let fragment = effective_probe_fragmentation(snapshot, server);
    apply_tls_fragmentation_preferences(config, &snapshot.preferences, Some(&fragment));
    Some(route)
}

fn select_xray_template<'a>(
    snapshot: &'a PersistedState,
    subscription_url: Option<&str>,
    server: &Server,
    template_key: &str,
) -> Option<&'a serde_json::Value> {
    let mut lookup_keys = server_xray_template_lookup_keys(server);
    if !template_key.trim().is_empty() {
        lookup_keys.push(template_key.to_string());
    }
    let mut seen = HashSet::new();
    lookup_keys.retain(|key| seen.insert(key.clone()));

    if let Some(subscription_url) = subscription_url {
        for key in &lookup_keys {
            if let Some(template) = snapshot
                .xray_templates
                .get(&namespaced_xray_template_key(subscription_url, key))
            {
                return Some(template);
            }
        }
        if let Some(template) = snapshot.xray_templates.get(&namespaced_xray_template_key(
            subscription_url,
            DEFAULT_XRAY_TEMPLATE_KEY,
        )) {
            return Some(template);
        }
    }
    for key in &lookup_keys {
        if let Some(template) = snapshot.xray_templates.get(key) {
            return Some(template);
        }
    }
    snapshot
        .xray_templates
        .get(DEFAULT_XRAY_TEMPLATE_KEY)
        .or_else(|| {
            if snapshot.xray_templates.len() == 1 {
                snapshot.xray_templates.values().next()
            } else {
                None
            }
        })
}

fn apply_xray_template(
    template: serde_json::Value,
    mut base_config: serde_json::Value,
    _server: &Server,
) -> Result<serde_json::Value, String> {
    if !template.is_object() {
        return Ok(base_config);
    }

    if is_full_xray_config_template(&template) {
        return apply_full_xray_template(template, base_config);
    }

    if let Some(routing) = template.get("routing").cloned() {
        if let Some(mut routing) = routing.as_object().cloned() {
            merge_template_routing(&mut routing, &base_config);
            base_config["routing"] = serde_json::Value::Object(routing);
        }
    }

    if let Some(mut dns) = template.get("dns").cloned() {
        normalize_xray_dns_config(&mut dns);
        base_config["dns"] = dns;
    }
    if let Some(log) = template.get("log").cloned() {
        base_config["log"] = log;
    }

    Ok(base_config)
}

fn apply_full_xray_template(
    mut template: serde_json::Value,
    base_config: serde_json::Value,
) -> Result<serde_json::Value, String> {
    let Some(config) = template.as_object_mut() else {
        return Ok(base_config);
    };

    sanitize_full_xray_config(config);
    normalize_xray_outbounds(config);
    for key in ["inbounds", "api", "stats"] {
        if let Some(value) = base_config.get(key).cloned() {
            config.insert(key.into(), value);
        }
    }
    // Preserve DNS and log from base if the template didn't supply them.
    // Without DNS Xray can't resolve domains for IPIfNonMatch routing or proxy targets.
    for key in ["dns", "log"] {
        if !config.contains_key(key) {
            if let Some(value) = base_config.get(key).cloned() {
                config.insert(key.into(), value);
            }
        }
    }
    if let Some(dns) = config.get_mut("dns") {
        normalize_xray_dns_config(dns);
    }
    merge_xray_policy(config, &base_config);
    merge_full_template_routing(config, &base_config);

    Ok(template)
}

fn normalize_xray_dns_config(dns: &mut serde_json::Value) {
    let Some(dns) = dns.as_object_mut() else {
        return;
    };
    let Some(strategy) = dns
        .get("queryStrategy")
        .and_then(serde_json::Value::as_str)
        .map(ToString::to_string)
    else {
        return;
    };
    if matches!(
        strategy.as_str(),
        "UseIP" | "UseIPv4" | "UseIPv6" | "UseSystem"
    ) {
        return;
    }
    dns.insert(
        "queryStrategy".into(),
        serde_json::Value::String("UseIP".into()),
    );
}

fn normalize_xray_outbounds(config: &mut serde_json::Map<String, serde_json::Value>) {
    let Some(outbounds) = config
        .get_mut("outbounds")
        .and_then(serde_json::Value::as_array_mut)
    else {
        return;
    };

    for outbound in outbounds {
        let Some(outbound) = outbound.as_object_mut() else {
            continue;
        };
        if outbound.get("protocol").and_then(serde_json::Value::as_str) != Some("freedom") {
            continue;
        }

        let settings = outbound
            .entry("settings")
            .or_insert_with(|| serde_json::json!({}));
        if !settings.is_object() {
            *settings = serde_json::json!({});
        }
        let Some(settings) = settings.as_object_mut() else {
            continue;
        };
        settings
            .entry("domainStrategy")
            .or_insert_with(|| serde_json::Value::String("UseIP".into()));
    }
}

fn sanitize_full_xray_config(config: &mut serde_json::Map<String, serde_json::Value>) {
    for key in [
        "remarks",
        "remark",
        "ps",
        "name",
        "title",
        "serverDescription",
        "server_description",
        "server-description",
        "hostUuid",
        "host_uuid",
        "host-uuid",
        "xrayJsonTemplateUuid",
        "xray_json_template_uuid",
        "xray-json-template-uuid",
        "clientOverrides",
        "client_overrides",
        "meta",
        "remnawave",
    ] {
        config.remove(key);
    }
}

fn merge_xray_policy(
    config: &mut serde_json::Map<String, serde_json::Value>,
    base_config: &serde_json::Value,
) {
    let Some(base_policy) = base_config.get("policy").cloned() else {
        return;
    };
    let Some(base_system) = base_policy.get("system").cloned() else {
        config.entry("policy").or_insert(base_policy);
        return;
    };

    let policy = config
        .entry("policy")
        .or_insert_with(|| serde_json::Value::Object(serde_json::Map::new()));
    let Some(policy) = policy.as_object_mut() else {
        config.insert("policy".into(), base_policy);
        return;
    };
    let system = policy
        .entry("system")
        .or_insert_with(|| serde_json::Value::Object(serde_json::Map::new()));
    let Some(system) = system.as_object_mut() else {
        policy.insert("system".into(), base_system);
        return;
    };
    if let Some(base_system) = base_system.as_object() {
        for (key, value) in base_system {
            system.entry(key.clone()).or_insert_with(|| value.clone());
        }
    }
}

fn merge_full_template_routing(
    config: &mut serde_json::Map<String, serde_json::Value>,
    base_config: &serde_json::Value,
) {
    let routing = config
        .entry("routing")
        .or_insert_with(|| serde_json::json!({ "domainStrategy": "IPIfNonMatch", "rules": [] }));
    if !routing.is_object() {
        *routing = serde_json::json!({ "domainStrategy": "IPIfNonMatch", "rules": [] });
    }
    let Some(routing) = routing.as_object_mut() else {
        return;
    };
    merge_template_routing(routing, base_config);
}

fn merge_template_routing(
    routing: &mut serde_json::Map<String, serde_json::Value>,
    base_config: &serde_json::Value,
) {
    let Some(base_rules) = base_config
        .get("routing")
        .and_then(|routing| routing.get("rules"))
        .and_then(serde_json::Value::as_array)
    else {
        return;
    };

    let rules = routing
        .entry("rules")
        .or_insert_with(|| serde_json::Value::Array(Vec::new()));
    let Some(rules_arr) = rules.as_array_mut() else {
        return;
    };

    sanitize_template_routing_rules(rules_arr);
    normalize_xray_routing_rules(rules_arr);

    let mut priority_rules = Vec::new();
    let mut fallback_rules = Vec::new();
    for rule in base_rules {
        if is_xray_proxy_fallback_rule(rule) || is_xray_private_direct_rule(rule) {
            fallback_rules.push(rule.clone());
        } else {
            priority_rules.push(rule.clone());
        }
    }

    for rule in priority_rules.into_iter().rev() {
        if rules_arr
            .iter()
            .any(|existing| routing_rules_overlap(existing, &rule))
        {
            continue;
        }
        rules_arr.insert(0, rule);
    }
    for rule in fallback_rules {
        if !rules_arr.iter().any(|existing| existing == &rule) {
            rules_arr.push(rule);
        }
    }
}

fn sanitize_template_routing_rules(rules: &mut Vec<serde_json::Value>) {
    rules.retain_mut(|rule| {
        let Some(rule) = rule.as_object_mut() else {
            return false;
        };
        if is_template_catch_all_rule(rule) {
            return false;
        }
        if rule
            .get("balancerTag")
            .and_then(serde_json::Value::as_str)
            .is_some()
        {
            return true;
        }
        let Some(outbound_tag) = rule
            .get("outboundTag")
            .and_then(serde_json::Value::as_str)
            .map(ToString::to_string)
        else {
            return false;
        };
        !outbound_tag.trim().is_empty()
    });
}

fn is_template_catch_all_rule(rule: &serde_json::Map<String, serde_json::Value>) -> bool {
    let has_target = rule
        .get("outboundTag")
        .and_then(serde_json::Value::as_str)
        .is_some()
        || rule
            .get("balancerTag")
            .and_then(serde_json::Value::as_str)
            .is_some();
    if !has_target {
        return false;
    }

    ![
        "attrs",
        "domain",
        "inboundTag",
        "ip",
        "port",
        "process",
        "protocol",
        "source",
        "sourcePort",
        "user",
    ]
    .iter()
    .any(|key| {
        rule.get(*key)
            .is_some_and(|value| !value_is_empty_matcher(value))
    })
}

fn value_is_empty_matcher(value: &serde_json::Value) -> bool {
    match value {
        serde_json::Value::Null => true,
        serde_json::Value::String(value) => value.trim().is_empty(),
        serde_json::Value::Array(values) => values.is_empty(),
        serde_json::Value::Object(values) => values.is_empty(),
        _ => false,
    }
}

fn normalize_xray_routing_rules(rules: &mut [serde_json::Value]) {
    for rule in rules {
        let Some(rule) = rule.as_object_mut() else {
            continue;
        };
        if rule.contains_key("type") {
            continue;
        }
        let has_matcher = [
            "attrs",
            "balancerTag",
            "domain",
            "inboundTag",
            "ip",
            "network",
            "port",
            "process",
            "protocol",
            "source",
            "sourcePort",
            "user",
        ]
        .iter()
        .any(|key| rule.contains_key(*key));
        if has_matcher || rule.contains_key("outboundTag") {
            rule.insert("type".into(), serde_json::Value::String("field".into()));
        }
    }
}

fn is_xray_proxy_fallback_rule(rule: &serde_json::Value) -> bool {
    if rule.get("outboundTag").and_then(serde_json::Value::as_str) != Some(XRAY_PROXY_TAG) {
        return false;
    }
    if rule.get("network").and_then(serde_json::Value::as_str) != Some("tcp,udp") {
        return false;
    }
    [
        "attrs",
        "domain",
        "inboundTag",
        "ip",
        "port",
        "process",
        "protocol",
        "source",
        "sourcePort",
        "user",
    ]
    .iter()
    .all(|key| rule.get(*key).is_none())
}

// Returns true if two routing rules target the same outbound and share at
// least one matcher entry (domain / ip / protocol / process / inboundTag).
// Used to suppress duplicate priority rules when the subscription template
// already covers them (e.g. both base and template have `geoip:ru → direct`).
fn routing_rules_overlap(a: &serde_json::Value, b: &serde_json::Value) -> bool {
    let outbound_a = a.get("outboundTag").and_then(serde_json::Value::as_str);
    let outbound_b = b.get("outboundTag").and_then(serde_json::Value::as_str);
    if outbound_a.is_none() || outbound_a != outbound_b {
        return false;
    }
    for key in ["ip", "domain", "protocol", "process", "inboundTag"] {
        let arr_a = a.get(key).and_then(serde_json::Value::as_array);
        let arr_b = b.get(key).and_then(serde_json::Value::as_array);
        if let (Some(arr_a), Some(arr_b)) = (arr_a, arr_b) {
            if arr_a.iter().any(|x| arr_b.contains(x)) {
                return true;
            }
        }
    }
    false
}

fn is_xray_private_direct_rule(rule: &serde_json::Value) -> bool {
    if rule.get("outboundTag").and_then(serde_json::Value::as_str) != Some("direct") {
        return false;
    }
    let is_private_ip = rule
        .get("ip")
        .and_then(serde_json::Value::as_array)
        .is_some_and(|items| {
            items
                .iter()
                .any(|item| item.as_str() == Some("geoip:private"))
        });
    let is_private_domain = rule
        .get("domain")
        .and_then(serde_json::Value::as_array)
        .is_some_and(|items| {
            items
                .iter()
                .any(|item| item.as_str() == Some("geosite:private"))
        });
    is_private_ip || is_private_domain
}

fn xray_app_rules(rules: &[AppProxyRule]) -> Vec<XrayAppRoutingRule> {
    rules
        .iter()
        .map(|rule| XrayAppRoutingRule {
            process: xray_app_rule_target(&rule.executable_path),
            enabled: rule.enabled,
            mode: match rule.mode {
                AppProxyMode::Proxy => XrayAppRoutingMode::Proxy,
                AppProxyMode::Direct => XrayAppRoutingMode::Direct,
            },
        })
        .collect()
}

fn xray_app_rule_target(path: &str) -> String {
    let trimmed = path.trim();
    if trimmed.starts_with(APP_DOMAIN_ENTRY_PREFIX) {
        return trimmed.to_string();
    }
    let normalized = trimmed.replace('\\', "/");
    normalized
        .rsplit('/')
        .next()
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .unwrap_or(trimmed)
        .to_string()
}

fn combined_app_proxy_rules(snapshot: &PersistedState, server: &Server) -> Vec<AppProxyRule> {
    let provider = provider_app_proxy_rules(snapshot, server);
    let local = snapshot.app_proxy_rules.clone();

    // Local rules can refer to the same process via different paths
    // (e.g. "opera.exe" vs full install path). Group them by canonical key
    // so any disabled override wins — runtime process matching is basename-based.
    let mut local_by_key: HashMap<String, AppProxyRule> = HashMap::new();
    for rule in &local {
        let key = canonical_app_rule_key(&rule.executable_path);
        if key.is_empty() {
            continue;
        }
        local_by_key
            .entry(key)
            .and_modify(|existing| {
                if existing.enabled && !rule.enabled {
                    *existing = rule.clone();
                }
            })
            .or_insert_with(|| rule.clone());
    }

    let mut out = Vec::new();
    let mut seen = HashSet::new();

    // Subscription provides the default rule. A local disabled rule turns that
    // header rule off; a local enabled rule is an explicit user override.
    for mut rule in provider {
        let key = canonical_app_rule_key(&rule.executable_path);
        if key.is_empty() || !seen.insert(key.clone()) {
            continue;
        }
        if let Some(local_rule) = local_by_key.get(&key) {
            rule.enabled = local_rule.enabled;
            if local_rule.enabled {
                rule.name = local_rule.name.clone();
                rule.executable_path = local_rule.executable_path.clone();
                rule.mode = local_rule.mode;
            }
        }
        out.push(rule);
    }

    // Local-only rules (not mentioned in subscription) keep both their mode and enabled.
    for rule in local {
        let key = canonical_app_rule_key(&rule.executable_path);
        if key.is_empty() || !seen.insert(key) {
            continue;
        }
        out.push(rule);
    }

    out
}

fn canonical_app_rule_key(path: &str) -> String {
    let trimmed = path.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    if let Some(rest) = trimmed.strip_prefix(APP_DOMAIN_ENTRY_PREFIX) {
        return format!(
            "{APP_DOMAIN_ENTRY_PREFIX}{}",
            rest.trim().to_ascii_lowercase()
        );
    }
    let normalized = trimmed.replace('\\', "/").to_ascii_lowercase();
    normalized
        .rsplit('/')
        .next()
        .unwrap_or(&normalized)
        .trim()
        .to_string()
}

fn provider_app_proxy_rules(snapshot: &PersistedState, server: &Server) -> Vec<AppProxyRule> {
    let subscription = snapshot
        .active_subscription_url
        .as_deref()
        .and_then(|url| snapshot.subscriptions.iter().find(|sub| sub.url == url))
        .or_else(|| {
            snapshot.subscriptions.iter().find(|sub| {
                sub.servers
                    .iter()
                    .any(|candidate| candidate.id == server.id)
            })
        });

    subscription_app_proxy_rules_from(subscription)
}

fn subscription_app_proxy_rules_for_display(snapshot: &PersistedState) -> Vec<AppProxyRule> {
    let subscription = snapshot
        .active_subscription_url
        .as_deref()
        .and_then(|url| snapshot.subscriptions.iter().find(|sub| sub.url == url))
        .or_else(|| {
            snapshot.active_server_id.as_deref().and_then(|server_id| {
                snapshot.subscriptions.iter().find(|sub| {
                    sub.servers
                        .iter()
                        .any(|candidate| candidate.id == server_id)
                })
            })
        })
        .or_else(|| snapshot.subscriptions.first());

    subscription_app_proxy_rules_from(subscription)
}

fn subscription_app_proxy_rules_from(
    subscription: Option<&nimbo_subscription::Subscription>,
) -> Vec<AppProxyRule> {
    let Some(subscription) = subscription else {
        return Vec::new();
    };

    subscription
        .meta
        .app_proxy_rules
        .iter()
        .map(|rule| AppProxyRule {
            id: rule.id.clone(),
            name: rule.name.clone(),
            executable_path: normalize_app_executable_path(&rule.executable_path),
            mode: match rule.mode {
                nimbo_subscription::SubscriptionAppProxyMode::Direct => AppProxyMode::Direct,
                nimbo_subscription::SubscriptionAppProxyMode::Proxy => AppProxyMode::Proxy,
            },
            enabled: rule.enabled,
        })
        .collect()
}

const APP_DOMAIN_ENTRY_PREFIX: &str = "__domain__:";

fn normalize_app_executable_path(path: &str) -> String {
    let trimmed = path.trim();
    if trimmed.is_empty() || trimmed.starts_with(APP_DOMAIN_ENTRY_PREFIX) {
        return trimmed.to_string();
    }
    match detect_domain_target(trimmed) {
        Some(domain) => format!("{APP_DOMAIN_ENTRY_PREFIX}{domain}"),
        None => trimmed.to_string(),
    }
}

fn detect_domain_target(target: &str) -> Option<String> {
    let value = target.trim();
    if value.is_empty() || value.contains('\\') {
        return None;
    }
    let bytes = value.as_bytes();
    if bytes.len() >= 3
        && bytes[1] == b':'
        && (bytes[2] == b'\\' || bytes[2] == b'/')
        && bytes[0].is_ascii_alphabetic()
    {
        return None;
    }
    let lower = value.to_ascii_lowercase();
    let head = lower.split(['?', '#']).next().unwrap_or(&lower);
    for ext in [".exe", ".bat", ".msi", ".cmd", ".lnk"] {
        if head.ends_with(ext) {
            return None;
        }
    }

    let candidate = if value.contains("://") {
        value.to_string()
    } else {
        format!("https://{value}")
    };
    let url = url::Url::parse(&candidate).ok()?;
    if url.scheme() != "http" && url.scheme() != "https" {
        return None;
    }
    let host = url.host_str()?.to_ascii_lowercase();
    let host = host.trim_end_matches('.');
    if host.contains('.') {
        Some(host.to_string())
    } else {
        None
    }
}

fn xray_routing_profile_rules(
    snapshot: &PersistedState,
    _app_proxy_rules: &[AppProxyRule],
) -> XrayRoutingProfileRules {
    let profile = snapshot
        .routing_profiles
        .iter()
        .find(|profile| profile.id == snapshot.active_routing_profile)
        .cloned()
        .or_else(|| {
            builtin_routing_profiles()
                .into_iter()
                .find(|profile| profile.id == snapshot.active_routing_profile)
        })
        .or_else(|| {
            builtin_routing_profiles()
                .into_iter()
                .find(|profile| profile.id == "global")
        });

    let Some(profile) = profile else {
        return XrayRoutingProfileRules {
            domain_strategy: "IPIfNonMatch".into(),
            global_proxy: true,
            bypass_local_ip: true,
            rule_order: "block-proxy-direct".into(),
            ..Default::default()
        };
    };

    // Fallback (the route used when no app/domain/IP rule matches) is whatever
    // the active routing profile says — we no longer auto-flip it based on
    // whether the enabled app rules happen to be all-direct or all-proxy.
    // That heuristic was confusing: setting one app to "via VPN" silently
    // turned the rest of the traffic to direct, which surprised users who
    // expected the profile (e.g. "Глобальный" with global_proxy=true) to keep
    // routing everything else through the tunnel.
    XrayRoutingProfileRules {
        domain_strategy: profile.domain_strategy,
        global_proxy: profile.global_proxy,
        bypass_local_ip: profile.bypass_local_ip,
        rule_order: profile.rule_order,
        direct_domains: profile.direct_domains,
        direct_ips: profile.direct_ips,
        proxy_domains: profile.proxy_domains,
        proxy_ips: profile.proxy_ips,
        block_domains: profile.block_domains,
        block_ips: profile.block_ips,
    }
}

fn write_xray_config(config: &serde_json::Value) -> Result<PathBuf, String> {
    let runtime_dir = nimbo_data_dir()?.join("runtime");
    std::fs::create_dir_all(&runtime_dir)
        .map_err(|e| format!("Не удалось создать папку runtime: {e}"))?;
    let config_path = runtime_dir.join("xray-config.json");
    let json = serde_json::to_vec_pretty(config)
        .map_err(|e| format!("Не удалось собрать Xray config: {e}"))?;
    {
        use std::io::Write;
        let mut options = OpenOptions::new();
        options.write(true).create(true).truncate(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let mut file = options
            .open(&config_path)
            .map_err(|_| "Не удалось открыть Xray config")?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            file.set_permissions(std::fs::Permissions::from_mode(0o600))
                .map_err(|_| "Не удалось защитить Xray config")?;
        }
        file.write_all(&json)
            .map_err(|_| "Не удалось записать Xray config")?;
    }
    Ok(config_path)
}

pub(crate) async fn ensure_xray_binary(app: &AppHandle) -> Result<PathBuf, String> {
    let _resolution = XRAY_RESOLUTION.lock().await;
    let custom = std::env::var_os("NIMBO_XRAY_PATH").map(PathBuf::from);
    if let Some(path) = crate::xray_release::current()?
        .select_runtime(custom.as_deref(), &xray_candidate_paths(app)?)?
    {
        return Ok(path);
    }
    download_xray_runtime().await
}

fn xray_versioned_bin_dir() -> Result<PathBuf, String> {
    Ok(nimbo_data_dir()?
        .join("bin")
        .join("xray")
        .join(&crate::xray_release::release().version)
        .join(format!(
            "{}-{}",
            std::env::consts::OS,
            std::env::consts::ARCH
        )))
}

pub(crate) fn xray_candidate_paths(app: &AppHandle) -> Result<Vec<PathBuf>, String> {
    let mut paths = vec![xray_versioned_bin_dir()?.join(xray_exe_name())];
    let data_bin = nimbo_data_dir()?.join("bin").join(xray_exe_name());
    paths.push(data_bin);

    if let Ok(resource) = app.path().resource_dir() {
        paths.push(resource.join("xray").join(xray_exe_name()));
        paths.push(resource.join("bin").join(xray_exe_name()));
        paths.push(resource.join(xray_exe_name()));
    }

    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            paths.push(dir.join(xray_exe_name()));
            paths.push(dir.join("bin").join(xray_exe_name()));
        }
    }

    if let Ok(cwd) = std::env::current_dir() {
        paths.push(cwd.join("binaries").join(xray_exe_name()));
        paths.push(cwd.join("src-tauri").join("binaries").join(xray_exe_name()));
    }

    if let Some(path_env) = std::env::var_os("PATH") {
        paths.extend(std::env::split_paths(&path_env).map(|dir| dir.join(xray_exe_name())));
    }

    Ok(paths)
}

fn xray_exe_name() -> &'static str {
    if cfg!(windows) {
        "xray.exe"
    } else {
        "xray"
    }
}

#[cfg(test)]
fn xray_release_archive_name(os: &str, arch: &str) -> Option<&'static str> {
    crate::xray_release::asset(os, arch).map(|asset| asset.archive.as_str())
}

fn xray_release_archive_urls() -> Option<Vec<String>> {
    crate::xray_release::current()
        .ok()
        .map(|asset| asset.urls())
}

const XRAY_RUNTIME_DATA_FILES: &[&str] = &["geoip.dat", "geosite.dat"];

async fn download_xray_runtime() -> Result<PathBuf, String> {
    let archive_urls = xray_release_archive_urls().ok_or_else(|| {
        format!(
            "Автоматическая загрузка xray-core не поддерживается для {} {}. Укажите NIMBO_XRAY_PATH.",
            std::env::consts::OS,
            std::env::consts::ARCH
        )
    })?;
    let bin_dir = xray_versioned_bin_dir()?;
    std::fs::create_dir_all(&bin_dir).map_err(|e| format!("Не удалось создать папку Xray: {e}"))?;

    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(90))
        .user_agent("Nimbo-Xray-Updater")
        .build()
        .map_err(|e| format!("Не удалось создать HTTP-клиент для Xray: {e}"))?;
    let asset = crate::xray_release::current()?;
    let archive_bytes =
        download_verified_xray_asset(&client, &archive_urls, |bytes| asset.verify_archive(bytes))
            .await?;
    // Geo databases are pinned separately from the core archive.
    let mut data_files = Vec::new();
    for name in XRAY_RUNTIME_DATA_FILES {
        let urls = crate::xray_release::geo_urls(name);
        let bytes =
            download_verified_xray_asset(&client, &urls, |bytes| asset.verify_file(name, bytes))
                .await?;
        data_files.push((*name, bytes));
    }
    install_xray_runtime_archive(&archive_bytes, &data_files, &bin_dir)
}

/// Tries each source in order (Nimbo mirror first) and keeps the first pinned match.
async fn download_verified_xray_asset(
    client: &reqwest::Client,
    urls: &[String],
    verify: impl Fn(&[u8]) -> Result<(), String>,
) -> Result<Vec<u8>, String> {
    let mut last_error = "Не найден источник для загрузки Xray.".to_string();
    for url in urls {
        tracing::info!(%url, "downloading xray");
        match download_xray_asset(client, url)
            .await
            .and_then(|bytes| verify(&bytes).map(|()| bytes))
        {
            Ok(bytes) => return Ok(bytes),
            Err(error) => {
                tracing::warn!(%url, %error, "xray source rejected");
                last_error = error;
            }
        }
    }
    Err(last_error)
}

async fn download_xray_asset(client: &reqwest::Client, url: &str) -> Result<Vec<u8>, String> {
    let bytes = client
        .get(url)
        .send()
        .await
        .map_err(|e| format!("Не удалось скачать Xray: {e}"))?
        .error_for_status()
        .map_err(|e| format!("Не удалось скачать Xray: {e}"))?
        .bytes()
        .await
        .map_err(|e| format!("Не удалось прочитать архив Xray: {e}"))?;
    Ok(bytes.to_vec())
}

#[cfg(test)]
fn verify_xray_archive_digest(bytes: &[u8], digest_file: &str) -> Result<(), String> {
    let expected = digest_file
        .lines()
        .filter_map(|line| line.trim().split_once('='))
        .find_map(|(algorithm, value)| {
            let algorithm = algorithm.trim();
            (algorithm.eq_ignore_ascii_case("SHA256") || algorithm.eq_ignore_ascii_case("SHA2-256"))
                .then(|| value.trim())
        })
        .filter(|value| value.len() == 64 && value.chars().all(|ch| ch.is_ascii_hexdigit()))
        .ok_or_else(|| "В .dgst Xray нет корректной SHA-256 суммы.".to_string())?;
    let actual = format!("{:x}", Sha256::digest(bytes));
    if actual.eq_ignore_ascii_case(expected) {
        Ok(())
    } else {
        Err("Контрольная сумма архива Xray не совпала.".into())
    }
}

fn install_xray_runtime_archive(
    archive_bytes: &[u8],
    data_files: &[(&str, Vec<u8>)],
    bin_dir: &Path,
) -> Result<PathBuf, String> {
    let staging_dir = bin_dir.join(format!(".nimbo-xray-{}.partial", uuid::Uuid::new_v4()));
    if staging_dir.exists() {
        std::fs::remove_dir_all(&staging_dir)
            .map_err(|e| format!("Не удалось очистить временную папку Xray: {e}"))?;
    }
    std::fs::create_dir_all(&staging_dir)
        .map_err(|e| format!("Не удалось создать временную папку Xray: {e}"))?;

    let install_result = (|| {
        let reader = Cursor::new(archive_bytes);
        let mut archive = zip::ZipArchive::new(reader)
            .map_err(|e| format!("Не удалось открыть архив Xray: {e}"))?;
        let mut found_binary = false;
        for index in 0..archive.len() {
            let mut file = archive
                .by_index(index)
                .map_err(|e| format!("Не удалось прочитать файл архива Xray: {e}"))?;
            if !file.is_file() {
                continue;
            }
            let Some(enclosed_name) = file.enclosed_name() else {
                continue;
            };
            let Some(name) = enclosed_name.file_name().and_then(|name| name.to_str()) else {
                continue;
            };
            // The archive's bundled geo data is ignored in favour of the separate pin.
            if name != xray_exe_name() {
                continue;
            }
            let output = staging_dir.join(name);
            let mut out =
                File::create(&output).map_err(|e| format!("Не удалось распаковать Xray: {e}"))?;
            std::io::copy(&mut file, &mut out)
                .map_err(|e| format!("Не удалось записать файл Xray: {e}"))?;
            out.sync_all()
                .map_err(|e| format!("Не удалось сохранить файл Xray: {e}"))?;
            found_binary |= name == xray_exe_name();
        }

        if !found_binary {
            return Err(format!(
                "Архив Xray скачан, но {} внутри не найден.",
                xray_exe_name()
            ));
        }

        for (name, bytes) in data_files {
            std::fs::write(staging_dir.join(name), bytes)
                .map_err(|e| format!("Не удалось записать файл Xray {name}: {e}"))?;
        }

        let staged_binary = staging_dir.join(xray_exe_name());
        crate::xray_release::current()?.verify_runtime(&staged_binary)?;
        mark_xray_executable(&staged_binary)?;
        for name in XRAY_RUNTIME_DATA_FILES
            .iter()
            .copied()
            .chain(std::iter::once(xray_exe_name()))
        {
            let staged = staging_dir.join(name);
            if !staged.exists() {
                continue;
            }
            let destination = bin_dir.join(name);
            if destination.exists() {
                std::fs::remove_file(&destination)
                    .map_err(|e| format!("Не удалось обновить файл Xray {name}: {e}"))?;
            }
            std::fs::rename(&staged, &destination)
                .map_err(|e| format!("Не удалось установить файл Xray {name}: {e}"))?;
        }

        Ok(bin_dir.join(xray_exe_name()))
    })();

    let _ = std::fs::remove_dir_all(&staging_dir);
    install_result
}

#[cfg(unix)]
fn mark_xray_executable(path: &Path) -> Result<(), String> {
    use std::os::unix::fs::PermissionsExt;

    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755))
        .map_err(|e| format!("Не удалось выдать права на запуск Xray: {e}"))
}

#[cfg(not(unix))]
fn mark_xray_executable(_path: &Path) -> Result<(), String> {
    Ok(())
}

pub(crate) fn spawn_xray(
    xray_path: &Path,
    config_path: &Path,
) -> Result<std::process::Child, String> {
    let log_path = nimbo_data_dir()?.join("runtime").join("xray.log");
    if let Some(parent) = log_path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("Не удалось создать папку логов Xray: {e}"))?;
    }
    rotate_runtime_log(&log_path)?;
    let stdout = OpenOptions::new()
        .create(true)
        .append(true)
        .open(&log_path)
        .map_err(|e| format!("Не удалось открыть лог Xray: {e}"))?;
    let stderr = stdout
        .try_clone()
        .map_err(|e| format!("Не удалось открыть лог Xray: {e}"))?;

    let mut command = Command::new(xray_path);
    command
        .arg("run")
        .arg("-config")
        .arg(config_path)
        .current_dir(xray_path.parent().unwrap_or_else(|| Path::new(".")))
        .stdin(Stdio::null())
        .stdout(Stdio::from(stdout))
        .stderr(Stdio::from(stderr));

    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x08000000);
    }

    let mut child = command
        .spawn()
        .map_err(|e| format!("Не удалось запустить Xray: {e}"))?;
    std::thread::sleep(std::time::Duration::from_millis(450));
    if let Ok(Some(status)) = child.try_wait() {
        return Err(format!(
            "Xray завершился сразу после запуска: {status}{}",
            recent_xray_log_suffix()
        ));
    }
    Ok(child)
}

/// Обычный запуск Xray открывает SOCKS почти сразу.
const XRAY_PORT_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(4);
/// В TUN Xray сначала создаёт адаптер Wintun и только потом открывает SOCKS.
/// На Windows 10 первое создание адаптера занимает больше 10 секунд; пока
/// процесс жив, ждём его, а не обрываем запуск посреди создания устройства.
const XRAY_TUN_PORT_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(30);

fn wait_for_xray_port(
    child: &mut std::process::Child,
    port: u16,
    timeout: std::time::Duration,
) -> Result<(), String> {
    let deadline = std::time::Instant::now() + timeout;
    let addr = ("127.0.0.1", port);
    let mut last_error = None;

    while std::time::Instant::now() < deadline {
        if let Ok(Some(status)) = child.try_wait() {
            return Err(format!(
                "Xray завершился до открытия SOCKS-порта {port}: {status}{}",
                recent_xray_log_suffix()
            ));
        }
        match TcpStream::connect(addr) {
            Ok(_) => return Ok(()),
            Err(error) => last_error = Some(error.to_string()),
        }
        std::thread::sleep(std::time::Duration::from_millis(120));
    }

    Err(format!(
        "Xray запустился, но SOCKS-порт {port} не открылся{}{}",
        last_error
            .map(|error| format!(": {error}"))
            .unwrap_or_default(),
        recent_xray_log_suffix()
    ))
}

fn recent_xray_log_suffix() -> String {
    let Ok(path) = nimbo_data_dir().map(|dir| dir.join("runtime").join("xray.log")) else {
        return String::new();
    };
    let log = std::fs::read_to_string(path)
        .unwrap_or_default()
        .lines()
        .rev()
        .take(10)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect::<Vec<_>>()
        .join("\n");
    if log.trim().is_empty() {
        String::new()
    } else {
        format!("\n{log}")
    }
}

pub(crate) fn stop_runtime(state: &AppState) -> Result<(), String> {
    let pending = state.snapshot();
    let had_mihomo = state.runtime(|r| r.mihomo.is_some());
    let (tun_snapshot, proxy_snapshot, mihomo_result) = state.runtime(|runtime| {
        let mihomo_result = if let Some(mut session) = runtime.mihomo.take() {
            session.stop_now()
        } else {
            Ok(())
        };
        runtime.ping_route = None;
        runtime.ping_config_identity = None;
        runtime.traffic_samples.clear();
        runtime.ad_blocking_active = false;
        // Сессия хелпера закрывается первой: он сам погасит ядро и вернёт
        // маршруты, а Drop отправит TunDown даже если что-то пойдёт не так.
        #[cfg(target_os = "linux")]
        if let Some(mut session) = runtime.tun_session.take() {
            session.down();
        }
        if let Some(mut child) = runtime.tun2socks.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
        if let Some(mut child) = runtime.xray.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
        drop(runtime.awg.take());
        drop(runtime.trusttunnel.take());
        drop(runtime.awg_route.take());
        if let Some(mut child) = runtime.naive.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
        #[cfg(all(windows, target_arch = "x86_64"))]
        drop(runtime.telegram_proxy.take());
        if let Some(mut child) = runtime.bypass_child.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
        runtime.bypass_active = false;
        runtime.zapret2_strategy = None;
        let bypass_proxy = runtime.bypass_proxy_snapshot.take();
        (
            runtime.tun_snapshot.take(),
            runtime.system_proxy_snapshot.take().or(bypass_proxy),
            mihomo_result,
        )
    });
    let proxy_owned = pending
        .pending_mihomo_proxy_port
        .map(crate::mihomo_proxy::owns)
        .transpose()?;
    let proxy_snapshot = proxy_snapshot
        .or_else(|| {
            pending.pending_system_proxy_snapshot.filter(|_| {
                proxy_owned
                    .unwrap_or_else(|| current_system_proxy_is_exact_nimbo().unwrap_or(false))
            })
        })
        .filter(|_| proxy_owned != Some(false));
    // No snapshot means no owned TUN/firewall state. In particular, stopping a
    // Mihomo proxy must never reset the host firewall/DNS just because it is idle.
    let tun_result = match tun_snapshot.or(pending.pending_tun_snapshot) {
        Some(snapshot) => cleanup_tun(Some(snapshot)),
        None => Ok(()),
    };
    let proxy_result = if pending.pending_mihomo_proxy_port.is_some() {
        crate::mihomo_proxy::restore(proxy_snapshot)
    } else {
        restore_system_proxy(proxy_snapshot)
    };
    tun_result?;
    proxy_result?;
    if let Err(error) = mihomo_result {
        // A removed/dead owner is not a protected VPN. Do not leave the UI
        // connected and do not admit a replacement after failed cleanup.
        state
            .mutate(|s| {
                s.connected = false;
                s.connected_at = None;
            })
            .map_err(|_| "STATE_WRITE_FAILED")?;
        return Err(error);
    }
    state
        .mutate(|s| {
            s.pending_tun_snapshot = None;
            s.pending_system_proxy_snapshot = None;
            s.pending_mihomo_proxy_port = None;
            if had_mihomo {
                s.pending_mihomo_kill_switch = false;
            }
            if matches!(
                s.preferences.latency_protocol.as_str(),
                "http_get" | "http_head"
            ) {
                s.server_pings.clear();
            }
        })
        .map_err(|e| format!("Не удалось сбросить runtime-снимок: {e}"))?;
    Ok(())
}

pub fn cleanup_disconnected_runtime_on_startup(app: &AppHandle) {
    let state = app.state();
    let snapshot = state.snapshot();

    // Recover only an owned TUN snapshot. Proxy-only cores never own host firewall policy.
    if let Some(tun) = &snapshot.pending_tun_snapshot {
        clear_windows_kill_switch(Some(tun.firewall_policy.clone()));
    }

    if snapshot.connected {
        return;
    }
    if let Err(error) = stop_runtime(state) {
        tracing::warn!(?error, "failed to clean stale runtime on startup");
    }
    if let Err(error) = cleanup_stale_nimbo_system_proxy() {
        tracing::warn!(
            ?error,
            "failed to clean stale Nimbo system proxy on startup"
        );
    }
    if let Err(error) = kill_orphan_nimbo_core_processes() {
        tracing::warn!(
            ?error,
            "failed to stop orphaned Nimbo core processes on startup"
        );
    }
}

pub fn cleanup_runtime_for_exit(app: &AppHandle) {
    cancel_pings();
    CONNECTION_INTENT.fetch_add(1, Ordering::SeqCst);
    let state = app.state();
    #[cfg(windows)]
    if state.snapshot().pending_mihomo_kill_switch {
        // Leave the private WFP journal/pending marker armed through shutdown.
        // Taking this owner first keeps generic teardown from sending MihomoDown.
        state.runtime(|runtime| {
            if let Some(mut session) = runtime.mihomo.take() {
                session.abandon_now();
            }
        });
    }
    if let Err(error) = stop_runtime(state) {
        tracing::warn!(?error, "failed to clean runtime during app exit");
    }
    if let Err(error) = state.mutate(|s| {
        s.connected = false;
        s.connected_at = None;
    }) {
        tracing::warn!(
            ?error,
            "failed to persist disconnected state during app exit"
        );
    }
}

/// One owner for OS resume events and timer-gap fallback on Windows/Linux.
pub fn start_resume_monitor(app: AppHandle) {
    crate::platform::async_runtime::spawn(async move {
        let mut previous = std::time::SystemTime::now();
        loop {
            tokio::time::sleep(Duration::from_secs(5)).await;
            let now = std::time::SystemTime::now();
            let slept = now.duration_since(previous).unwrap_or_default() >= Duration::from_secs(30);
            previous = now;
            crate::mihomo_runtime::reconcile_process_exit(&app).await;
            let awg_failed = app.state().runtime(|runtime| {
                runtime.awg.as_mut().is_some_and(|awg| awg.has_exited())
                    || runtime
                        .trusttunnel
                        .as_mut()
                        .is_some_and(|tt| tt.has_exited())
            });
            if slept || awg_failed {
                reconnect_runtime_after_resume(&app);
            }
        }
    });
}

struct ResumeGuard;
impl Drop for ResumeGuard {
    fn drop(&mut self) {
        RESUME_RECONNECT_IN_FLIGHT.store(false, Ordering::SeqCst);
    }
}

pub fn reconnect_runtime_after_resume(app: &AppHandle) {
    let ticket = CONNECTION_INTENT.load(Ordering::SeqCst);
    let snapshot = app.state().snapshot();
    if !snapshot.connected || !crate::on_demand::permits_recovery(&snapshot) {
        return;
    }
    let Some(server_id) = snapshot.active_server_id.clone() else {
        return;
    };
    let now = unix_timestamp_millis();
    if !crate::recovery_policy::accepts_wake(now, LAST_WAKE_RECOVERY.load(Ordering::SeqCst))
        || RESUME_RECONNECT_IN_FLIGHT.swap(true, Ordering::SeqCst)
    {
        return;
    }
    LAST_WAKE_RECOVERY.store(now, Ordering::SeqCst);
    let app_handle = app.clone();
    crate::platform::async_runtime::spawn(async move {
        let _guard = ResumeGuard;
        for attempt in 0..3 {
            tokio::time::sleep(Duration::from_millis(
                crate::recovery_policy::retry_delay_ms(attempt),
            ))
            .await;
            let _operation = CONNECTION_OPERATION.lock().await;
            let state = app_handle.state();
            let current = state.session_snapshot();
            if !current.connected
                || !crate::on_demand::permits_recovery(&current)
                || !crate::recovery_policy::may_recover(
                    ticket,
                    CONNECTION_INTENT.load(Ordering::SeqCst),
                    &server_id,
                    current.active_server_id.as_deref(),
                    attempt,
                )
            {
                tracing::info!("wake recovery cancelled by user action");
                return;
            }
            if let Err(error) = preflight_server_connection(&app_handle, &current, &server_id) {
                tracing::info!(
                    ?error,
                    "wake recovery blocked by core preference; runtime preserved"
                );
                return;
            }
            tracing::info!(attempt = attempt + 1, "restoring connection after wake");
            match connect_server_inner(
                app_handle.clone(),
                state,
                server_id.clone(),
                current.core_profiles.preferred_core,
            )
            .await
            {
                Ok(_) => {
                    tracing::info!("connection restored after wake");
                    let _ = app_handle.refresh_tray();
                    return;
                }
                Err(error) => {
                    tracing::warn!(
                        attempt = attempt + 1,
                        ?error,
                        "wake recovery attempt failed"
                    );
                    if attempt == 2 && CONNECTION_INTENT.load(Ordering::SeqCst) == ticket {
                        let _ = app_handle.state().mutate(|s| {
                            s.connected = false;
                            s.connected_at = None;
                        });
                        let _ = app_handle.refresh_tray();
                    }
                }
            }
        }
    });
}
#[cfg(windows)]
fn cleanup_tun(snapshot: Option<TunRuntimeSnapshot>) -> Result<(), String> {
    if let Some(snapshot) = &snapshot {
        crate::awg_routes::cleanup(&snapshot.awg_bypass_routes);
    }
    // Блокировку снимаем в первую очередь: если дальше что-то пойдёт не так,
    // пользователь останется хотя бы с рабочей сетью.
    clear_windows_kill_switch(snapshot.as_ref().map(|s| s.firewall_policy.clone()));
    let _ = delete_tun_route("0.0.0.0/0");
    let _ = delete_tun_route("0.0.0.0/1");
    let _ = delete_tun_route("128.0.0.0/1");
    let _ = delete_tun_ipv6_route("::/0");
    if let Some(snapshot) = snapshot {
        if let Some(gateway) = snapshot.gateway {
            for ip in snapshot.bypass_ips {
                let _ = run_hidden(
                    "route",
                    &[
                        "DELETE".into(),
                        ip,
                        "MASK".into(),
                        "255.255.255.255".into(),
                        gateway.clone(),
                    ],
                );
            }
        }
    }
    let _ = run_hidden(
        "netsh",
        &[
            "interface".into(),
            "ip".into(),
            "set".into(),
            "dns".into(),
            format!("name={TUN_INTERFACE_NAME}"),
            "dhcp".into(),
        ],
    );
    let _ = flush_dns_cache();
    Ok(())
}

#[cfg(not(windows))]
fn cleanup_tun(_snapshot: Option<TunRuntimeSnapshot>) -> Result<(), String> {
    Ok(())
}

#[cfg(windows)]
fn delete_tun_route(prefix: &str) -> Result<(), String> {
    run_hidden(
        "netsh",
        &[
            "interface".into(),
            "ipv4".into(),
            "delete".into(),
            "route".into(),
            format!("prefix={prefix}"),
            format!("interface={TUN_INTERFACE_NAME}"),
            format!("nexthop={TUN_ADDRESS}"),
        ],
    )
}

#[cfg(windows)]
fn delete_tun_ipv6_route(prefix: &str) -> Result<(), String> {
    run_hidden(
        "netsh",
        &[
            "interface".into(),
            "ipv6".into(),
            "delete".into(),
            "route".into(),
            format!("prefix={prefix}"),
            format!("interface={TUN_INTERFACE_NAME}"),
            "store=active".into(),
        ],
    )
}

pub(crate) fn nimbo_data_dir() -> Result<PathBuf, String> {
    dirs::data_dir()
        .map(|dir| dir.join("Nimbo"))
        .ok_or_else(|| "APPDATA недоступен".to_string())
}

#[cfg(windows)]
fn flush_dns_cache() -> Result<(), String> {
    run_hidden("ipconfig", &["/flushdns".into()])
}

#[cfg(not(windows))]
fn flush_dns_cache() -> Result<(), String> {
    Ok(())
}

pub async fn ensure_tun_dependencies(app: &AppHandle) -> Result<TunInstallStatus, String> {
    #[cfg(target_os = "linux")]
    {
        let handle = app.clone();
        crate::platform::async_runtime::spawn_blocking(move || {
            crate::helper_linux::ensure_service(&handle)
        })
        .await
        .map_err(|e| format!("Не удалось подготовить службу TUN: {e}"))??;
    }
    let before = tun_status(app)?;
    if before.installed {
        return Ok(before);
    }

    #[cfg(all(windows, target_arch = "x86_64"))]
    {
        install_bundled_tun_files(app)?;
        let after_bundle = tun_status(app)?;
        if after_bundle.installed {
            return Ok(after_bundle);
        }

        download_tun2socks_windows_x64().await?;
        download_wintun_windows_x64().await?;
        tun_status(app)
    }

    #[cfg(target_os = "linux")]
    {
        // На Linux ставить нечего: ядро уже в пакете, а привилегии даёт
        // хелпер. Проверяем только, что он поднят.
        if crate::helper_linux::is_available() {
            tun_status(app)
        } else {
            Err(
                "Служба Nimbo для TUN не запущена. Переустановите Nimbo или включите её командой                  `sudo systemctl enable --now nimbo-helper`."
                    .into(),
            )
        }
    }

    #[cfg(not(any(all(windows, target_arch = "x86_64"), target_os = "linux")))]
    {
        Err("Автоустановка TUN сейчас доступна только на Windows x64.".into())
    }
}

pub fn install_tun_dependencies_for_installer() -> Result<(), String> {
    #[cfg(all(windows, target_arch = "x86_64"))]
    {
        install_bundled_tun_files_without_app()?;
        let bin_dir = nimbo_data_dir()?.join("bin");
        let tun2socks_path = bin_dir.join(tun2socks_name());
        let wintun_path = bin_dir.join(wintun_name());
        if tun2socks_path.exists() && wintun_path.exists() {
            return Ok(());
        }

        let runtime = tokio::runtime::Runtime::new()
            .map_err(|e| format!("Не удалось создать runtime для установки TUN: {e}"))?;
        runtime.block_on(async {
            download_tun2socks_windows_x64().await?;
            download_wintun_windows_x64().await?;
            Ok::<(), String>(())
        })?;
        Ok(())
    }

    #[cfg(not(all(windows, target_arch = "x86_64")))]
    {
        Err("Автоустановка TUN сейчас доступна только на Windows x64.".into())
    }
}

#[cfg(target_os = "linux")]
fn tun_status(app: &AppHandle) -> Result<TunInstallStatus, String> {
    let helper = crate::helper_linux::helper_status(app);
    let installed = helper["installed"].as_bool().unwrap_or(false)
        && helper["running"].as_bool().unwrap_or(false);
    let can_install = helper["exe_present"].as_bool().unwrap_or(false);
    Ok(TunInstallStatus {
        installed,
        can_install,
        needs_admin_restart: false,
        tun2socks_path: None,
        wintun_path: None,
        missing: if installed {
            vec![]
        } else {
            vec!["nimbo-helper.service".into()]
        },
        message: if installed {
            "Служба TUN готова.".into()
        } else if can_install {
            "Настройте службу TUN: система запросит подтверждение установки.".into()
        } else {
            "Компонент TUN отсутствует. Переустановите пакет Nimbo.".into()
        },
    })
}

#[cfg(not(target_os = "linux"))]
fn tun_status(app: &AppHandle) -> Result<TunInstallStatus, String> {
    let tun2socks_path = find_existing_path(tun2socks_candidate_paths(app)?);
    let wintun_path = find_existing_path(wintun_candidate_paths(app)?);
    let mut missing = Vec::new();
    if tun2socks_path.is_none() {
        missing.push(tun2socks_name().to_string());
    }
    if wintun_path.is_none() {
        missing.push(wintun_name().to_string());
    }

    let installed = missing.is_empty();
    let needs_admin_restart = installed && !is_running_as_admin();
    let message = if installed && needs_admin_restart {
        "TUN установлен. Для подключения перезапусти Nimbo от имени администратора.".to_string()
    } else if installed {
        "TUN установлен и готов.".to_string()
    } else {
        format!("TUN не установлен: отсутствует {}.", missing.join(", "))
    };

    Ok(TunInstallStatus {
        installed,
        can_install: cfg!(all(windows, target_arch = "x86_64")),
        needs_admin_restart,
        tun2socks_path: tun2socks_path.map(path_to_string),
        wintun_path: wintun_path.map(path_to_string),
        missing,
        message,
    })
}

#[allow(dead_code)]
fn install_bundled_tun_files_without_app() -> Result<(), String> {
    let bin_dir = nimbo_data_dir()?.join("bin");
    std::fs::create_dir_all(&bin_dir).map_err(|e| format!("Не удалось создать папку TUN: {e}"))?;

    if let Some(path) = find_existing_path(local_bundled_tun_paths(tun2socks_name())) {
        copy_tun_file(&path, &bin_dir.join(tun2socks_name()))?;
    }
    if let Some(path) = find_existing_path(local_bundled_tun_paths(wintun_name())) {
        copy_tun_file(&path, &bin_dir.join(wintun_name()))?;
    }
    Ok(())
}

#[allow(dead_code)]
fn install_bundled_tun_files(app: &AppHandle) -> Result<(), String> {
    let bin_dir = nimbo_data_dir()?.join("bin");
    std::fs::create_dir_all(&bin_dir).map_err(|e| format!("Не удалось создать папку TUN: {e}"))?;

    if let Some(path) = find_existing_path(bundled_tun2socks_paths(app)?) {
        copy_tun_file(&path, &bin_dir.join(tun2socks_name()))?;
    }
    if let Some(path) = find_existing_path(bundled_wintun_paths(app)?) {
        copy_tun_file(&path, &bin_dir.join(wintun_name()))?;
    }
    Ok(())
}

fn copy_tun_file(source: &Path, target: &Path) -> Result<(), String> {
    if source == target {
        return Ok(());
    }
    if let Some(parent) = target.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("Не удалось создать папку TUN: {e}"))?;
    }
    std::fs::copy(source, target)
        .map_err(|e| format!("Не удалось установить {}: {e}", target.display()))?;
    Ok(())
}

fn find_existing_path(paths: Vec<PathBuf>) -> Option<PathBuf> {
    paths.into_iter().find(|path| path.exists())
}

fn tun2socks_candidate_paths(app: &AppHandle) -> Result<Vec<PathBuf>, String> {
    let mut paths = Vec::new();
    if let Some(path) = std::env::var_os("NIMBO_TUN2SOCKS_PATH").map(PathBuf::from) {
        paths.push(path);
    }
    paths.push(nimbo_data_dir()?.join("bin").join(tun2socks_name()));
    paths.extend(bundled_tun2socks_paths(app)?);
    if let Ok(cwd) = std::env::current_dir() {
        paths.push(cwd.join("resources").join("tun").join(tun2socks_name()));
        paths.push(cwd.join("binaries").join(tun2socks_name()));
        paths.push(
            cwd.join("src-tauri")
                .join("resources")
                .join("tun")
                .join(tun2socks_name()),
        );
        paths.push(
            cwd.join("src-tauri")
                .join("binaries")
                .join(tun2socks_name()),
        );
    }
    Ok(paths)
}

fn wintun_candidate_paths(app: &AppHandle) -> Result<Vec<PathBuf>, String> {
    let mut paths = Vec::new();
    if let Some(path) = std::env::var_os("NIMBO_WINTUN_PATH").map(PathBuf::from) {
        paths.push(path);
    }
    paths.push(nimbo_data_dir()?.join("bin").join(wintun_name()));
    paths.extend(bundled_wintun_paths(app)?);
    if let Ok(cwd) = std::env::current_dir() {
        paths.push(cwd.join("resources").join("tun").join(wintun_name()));
        paths.push(cwd.join("binaries").join(wintun_name()));
        paths.push(
            cwd.join("src-tauri")
                .join("resources")
                .join("tun")
                .join(wintun_name()),
        );
        paths.push(cwd.join("src-tauri").join("binaries").join(wintun_name()));
    }
    Ok(paths)
}

fn bundled_tun2socks_paths(app: &AppHandle) -> Result<Vec<PathBuf>, String> {
    bundled_tun_paths(app, tun2socks_name())
}

fn bundled_wintun_paths(app: &AppHandle) -> Result<Vec<PathBuf>, String> {
    bundled_tun_paths(app, wintun_name())
}

fn bundled_tun_paths(app: &AppHandle, file_name: &str) -> Result<Vec<PathBuf>, String> {
    let mut paths = Vec::new();
    if let Ok(resource) = app.path().resource_dir() {
        paths.push(resource.join("resources").join("tun").join(file_name));
        paths.push(
            resource
                .join("resources")
                .join("resources")
                .join("tun")
                .join(file_name),
        );
        paths.push(resource.join("tun").join(file_name));
        paths.push(resource.join("binaries").join(file_name));
        paths.push(resource.join(file_name));
    }
    paths.extend(local_bundled_tun_paths(file_name));
    Ok(paths)
}

fn local_bundled_tun_paths(file_name: &str) -> Vec<PathBuf> {
    let mut paths = Vec::new();
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            paths.push(
                dir.join("resources")
                    .join("resources")
                    .join("tun")
                    .join(file_name),
            );
            paths.push(dir.join("resources").join("tun").join(file_name));
            paths.push(dir.join("tun").join(file_name));
            paths.push(dir.join("binaries").join(file_name));
        }
    }
    if let Ok(cwd) = std::env::current_dir() {
        paths.push(
            cwd.join("resources")
                .join("resources")
                .join("tun")
                .join(file_name),
        );
        paths.push(cwd.join("resources").join("tun").join(file_name));
        paths.push(cwd.join("tun").join(file_name));
        paths.push(cwd.join("binaries").join(file_name));
    }
    paths
}

fn tun2socks_name() -> &'static str {
    if cfg!(windows) {
        "tun2socks.exe"
    } else {
        "tun2socks"
    }
}

fn wintun_name() -> &'static str {
    "wintun.dll"
}

fn path_to_string(path: PathBuf) -> String {
    path.to_string_lossy().to_string()
}

#[cfg(all(windows, target_arch = "x86_64"))]
async fn download_tun2socks_windows_x64() -> Result<PathBuf, String> {
    let bin_dir = nimbo_data_dir()?.join("bin");
    std::fs::create_dir_all(&bin_dir).map_err(|e| format!("Не удалось создать папку TUN: {e}"))?;
    let target = bin_dir.join(tun2socks_name());
    if target.exists() {
        return Ok(target);
    }

    let archive_url =
        "https://github.com/xjasonlyu/tun2socks/releases/latest/download/tun2socks-windows-amd64.zip";
    tracing::info!(%archive_url, "downloading tun2socks");
    let bytes = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(90))
        .build()
        .map_err(|e| format!("Не удалось создать HTTP-клиент для tun2socks: {e}"))?
        .get(archive_url)
        .send()
        .await
        .map_err(|e| format!("Не удалось скачать tun2socks: {e}"))?
        .error_for_status()
        .map_err(|e| format!("Не удалось скачать tun2socks: {e}"))?
        .bytes()
        .await
        .map_err(|e| format!("Не удалось прочитать архив tun2socks: {e}"))?;

    extract_named_file_from_zip(bytes.to_vec(), tun2socks_name(), &target)?;
    Ok(target)
}

#[cfg(all(windows, target_arch = "x86_64"))]
async fn download_wintun_windows_x64() -> Result<PathBuf, String> {
    let bin_dir = nimbo_data_dir()?.join("bin");
    std::fs::create_dir_all(&bin_dir).map_err(|e| format!("Не удалось создать папку TUN: {e}"))?;
    let target = bin_dir.join(wintun_name());
    if target.exists() {
        return Ok(target);
    }

    let archive_url = "https://www.wintun.net/builds/wintun-0.14.1.zip";
    tracing::info!(%archive_url, "downloading wintun");
    let bytes = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(90))
        .build()
        .map_err(|e| format!("Не удалось создать HTTP-клиент для Wintun: {e}"))?
        .get(archive_url)
        .send()
        .await
        .map_err(|e| format!("Не удалось скачать Wintun: {e}"))?
        .error_for_status()
        .map_err(|e| format!("Не удалось скачать Wintun: {e}"))?
        .bytes()
        .await
        .map_err(|e| format!("Не удалось прочитать архив Wintun: {e}"))?;

    extract_amd64_wintun_from_zip(bytes.to_vec(), &target)?;
    Ok(target)
}

#[cfg(all(windows, target_arch = "x86_64"))]
fn extract_named_file_from_zip(
    bytes: Vec<u8>,
    file_name: &str,
    target: &Path,
) -> Result<(), String> {
    let reader = Cursor::new(bytes);
    let mut archive = zip::ZipArchive::new(reader)
        .map_err(|e| format!("Не удалось открыть архив {file_name}: {e}"))?;
    for index in 0..archive.len() {
        let mut file = archive
            .by_index(index)
            .map_err(|e| format!("Не удалось прочитать архив {file_name}: {e}"))?;
        if !file.is_file() {
            continue;
        }
        let Some(name) = file
            .enclosed_name()
            .and_then(|path| path.file_name().map(|name| name.to_owned()))
        else {
            continue;
        };
        let name = name.to_string_lossy();
        let is_target = name.eq_ignore_ascii_case(file_name)
            || (file_name.eq_ignore_ascii_case(tun2socks_name())
                && name.to_ascii_lowercase().starts_with("tun2socks")
                && name.to_ascii_lowercase().ends_with(".exe"));
        if is_target {
            let mut out = File::create(target)
                .map_err(|e| format!("Не удалось создать {}: {e}", target.display()))?;
            std::io::copy(&mut file, &mut out)
                .map_err(|e| format!("Не удалось записать {}: {e}", target.display()))?;
            return Ok(());
        }
    }
    Err(format!("В архиве не найден {file_name}."))
}

#[cfg(all(windows, target_arch = "x86_64"))]
fn extract_amd64_wintun_from_zip(bytes: Vec<u8>, target: &Path) -> Result<(), String> {
    let reader = Cursor::new(bytes);
    let mut archive = zip::ZipArchive::new(reader)
        .map_err(|e| format!("Не удалось открыть архив Wintun: {e}"))?;
    for index in 0..archive.len() {
        let mut file = archive
            .by_index(index)
            .map_err(|e| format!("Не удалось прочитать архив Wintun: {e}"))?;
        if !file.is_file() {
            continue;
        }
        let Some(path) = file.enclosed_name() else {
            continue;
        };
        let normalized = path
            .to_string_lossy()
            .replace('\\', "/")
            .to_ascii_lowercase();
        if normalized.ends_with("/bin/amd64/wintun.dll")
            || normalized.ends_with("bin/amd64/wintun.dll")
        {
            let mut out = File::create(target)
                .map_err(|e| format!("Не удалось создать {}: {e}", target.display()))?;
            std::io::copy(&mut file, &mut out)
                .map_err(|e| format!("Не удалось записать {}: {e}", target.display()))?;
            return Ok(());
        }
    }
    Err("В архиве Wintun не найден bin/amd64/wintun.dll.".into())
}

#[cfg(windows)]
pub fn is_running_as_admin() -> bool {
    hidden_command("net")
        .arg("session")
        .status()
        .map(|status| status.success())
        .unwrap_or(false)
}

/// На Unix «права администратора» — это root. Раньше здесь стояла заглушка
/// `false`, поэтому запуск под sudo всё равно считался непривилегированным и
/// TUN отказывался подключаться с предложением, которое на Linux не работает.
#[cfg(not(windows))]
pub fn is_running_as_admin() -> bool {
    // SAFETY: geteuid не имеет побочных эффектов и всегда успешен.
    unsafe { libc::geteuid() == 0 }
}

#[cfg(windows)]
fn relaunch_as_admin() -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| format!("Не удалось найти путь Nimbo: {e}"))?;
    let escaped = exe.to_string_lossy().replace('\'', "''");
    let parent_pid = std::process::id();
    let status = hidden_command("powershell")
        .arg("-NoProfile")
        .arg("-ExecutionPolicy")
        .arg("Bypass")
        .arg("-Command")
        .arg(format!(
            "$ErrorActionPreference='Stop'; try {{ Start-Process -FilePath '{escaped}' -ArgumentList @('--wait-for-parent','{parent_pid}') -Verb RunAs; exit 0 }} catch {{ exit 1223 }}"
        ))
        .status()
        .map_err(|e| format!("Не удалось перезапустить от имени администратора: {e}"))?;
    if !status.success() {
        return Err("Перезапуск от имени администратора отменён или не удался.".into());
    }
    Ok(())
}

#[cfg(not(windows))]
fn relaunch_as_admin() -> Result<(), String> {
    Err("Перезапуск от имени администратора доступен только на Windows.".into())
}

fn current_system_proxy_is_exact_nimbo() -> Result<bool, String> {
    current_system_proxy_matches_ports(ProxyPorts::default())
}

#[cfg(windows)]
fn current_system_proxy_matches_ports(ports: ProxyPorts) -> Result<bool, String> {
    use winreg::enums::{HKEY_CURRENT_USER, KEY_READ};
    use winreg::RegKey;

    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let path = r"Software\Microsoft\Windows\CurrentVersion\Internet Settings";
    let key = hkcu
        .open_subkey_with_flags(path, KEY_READ)
        .map_err(|e| format!("Не удалось открыть настройки proxy Windows: {e}"))?;
    let proxy_enable: Option<u32> = key.get_value("ProxyEnable").ok();
    if proxy_enable != Some(1) {
        return Ok(false);
    }
    Ok(key
        .get_value::<String, _>("ProxyServer")
        .ok()
        .as_deref()
        .is_some_and(|value| is_exact_nimbo_system_proxy(value, ports)))
}

#[cfg(not(windows))]
fn current_system_proxy_matches_ports(_ports: ProxyPorts) -> Result<bool, String> {
    Ok(false)
}

#[cfg(windows)]
fn cleanup_stale_nimbo_system_proxy() -> Result<(), String> {
    use winreg::enums::{HKEY_CURRENT_USER, KEY_READ, KEY_WRITE};
    use winreg::RegKey;

    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let path = r"Software\Microsoft\Windows\CurrentVersion\Internet Settings";
    let key = hkcu
        .open_subkey_with_flags(path, KEY_READ | KEY_WRITE)
        .map_err(|e| format!("Не удалось открыть настройки proxy Windows: {e}"))?;

    let proxy_enable: Option<u32> = key.get_value("ProxyEnable").ok();
    if proxy_enable != Some(1) {
        return Ok(());
    }

    let proxy_server = key.get_value::<String, _>("ProxyServer").ok();
    if !proxy_server
        .as_deref()
        .is_some_and(|value| is_exact_nimbo_system_proxy(value, ProxyPorts::default()))
    {
        return Ok(());
    }

    key.set_value("ProxyEnable", &0u32)
        .map_err(|e| format!("Не удалось выключить залипший системный proxy Nimbo: {e}"))?;
    let _ = hidden_command("netsh")
        .arg("winhttp")
        .arg("reset")
        .arg("proxy")
        .status();
    Ok(())
}

#[cfg(not(windows))]
fn cleanup_stale_nimbo_system_proxy() -> Result<(), String> {
    Ok(())
}

fn is_exact_nimbo_system_proxy(proxy_server: &str, ports: ProxyPorts) -> bool {
    let compact = proxy_server
        .split_whitespace()
        .collect::<String>()
        .to_ascii_lowercase();
    let expected = [
        format!("http=127.0.0.1:{}", ports.http),
        format!("https=127.0.0.1:{}", ports.http),
        format!("socks=127.0.0.1:{}", ports.socks),
    ];
    compact.split(';').collect::<HashSet<_>>()
        == expected.iter().map(String::as_str).collect::<HashSet<_>>()
}

#[cfg(windows)]
fn kill_orphan_nimbo_core_processes() -> Result<(), String> {
    let data_dir = path_to_string(nimbo_data_dir()?);
    let config_path = path_to_string(nimbo_data_dir()?.join("runtime").join("xray-config.json"));
    let data_dir = data_dir.replace('\'', "''");
    let config_path = config_path.replace('\'', "''");
    let script = format!(
        r#"
$ErrorActionPreference = 'SilentlyContinue'
$dataDir = '{data_dir}'
$configPath = '{config_path}'
$processes = Get-CimInstance Win32_Process -Filter "Name = 'xray.exe' OR Name = 'tun2socks.exe' OR Name = 'naive.exe'"
foreach ($p in @($processes)) {{
  $name = [string]$p.Name
  $path = [string]$p.ExecutablePath
  $cmd = [string]$p.CommandLine
  $owned = $false
  if ($name -ieq 'xray.exe' -and $cmd -and $cmd.IndexOf($configPath, [System.StringComparison]::OrdinalIgnoreCase) -ge 0) {{
    $owned = $true
  }}
  if ($name -ieq 'tun2socks.exe' -and $path -and $path.StartsWith($dataDir, [System.StringComparison]::OrdinalIgnoreCase)) {{
    $owned = $true
  }}
  if ($name -ieq 'naive.exe' -and $path -and $path.StartsWith($dataDir, [System.StringComparison]::OrdinalIgnoreCase)) {{
    $owned = $true
  }}
  if ($owned) {{
    Stop-Process -Id ([int]$p.ProcessId) -Force -ErrorAction SilentlyContinue
  }}
}}
exit 0
"#
    );

    let mut command = hidden_output_command("powershell");
    command
        .arg("-NoProfile")
        .arg("-ExecutionPolicy")
        .arg("Bypass")
        .arg("-Command")
        .arg(script)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let output = command_output_with_timeout(command, std::time::Duration::from_secs(4))
        .map_err(|e| format!("Не удалось проверить залипшие процессы Nimbo: {e}"))?;
    if output.status.success() {
        Ok(())
    } else {
        Err(format!(
            "Проверка залипших процессов Nimbo завершилась с кодом {}",
            output.status
        ))
    }
}

#[cfg(not(windows))]
fn kill_orphan_nimbo_core_processes() -> Result<(), String> {
    Ok(())
}

#[cfg(windows)]
pub(crate) fn apply_system_proxy(ports: ProxyPorts) -> Result<Option<SystemProxySnapshot>, String> {
    use winreg::enums::{HKEY_CURRENT_USER, KEY_READ, KEY_WRITE};
    use winreg::RegKey;

    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let path = r"Software\Microsoft\Windows\CurrentVersion\Internet Settings";
    let key = hkcu
        .open_subkey_with_flags(path, KEY_READ | KEY_WRITE)
        .map_err(|e| format!("Не удалось открыть настройки proxy Windows: {e}"))?;

    let snapshot = SystemProxySnapshot {
        proxy_enable: key.get_value("ProxyEnable").ok(),
        proxy_server: key.get_value("ProxyServer").ok(),
        proxy_override: key.get_value("ProxyOverride").ok(),
    };

    key.set_value("ProxyEnable", &1u32)
        .map_err(|e| format!("Не удалось включить системный proxy: {e}"))?;
    key.set_value(
        "ProxyServer",
        &format!(
            "http=127.0.0.1:{};https=127.0.0.1:{};socks=127.0.0.1:{}",
            ports.http, ports.http, ports.socks
        ),
    )
    .map_err(|e| format!("Не удалось записать адрес системного proxy: {e}"))?;
    key.set_value("ProxyOverride", &"<local>")
        .map_err(|e| format!("Не удалось записать исключения системного proxy: {e}"))?;

    let _ = hidden_command("netsh")
        .arg("winhttp")
        .arg("import")
        .arg("proxy")
        .arg("source=ie")
        .status();

    Ok(Some(snapshot))
}

#[cfg(not(windows))]
pub(crate) fn apply_system_proxy(
    _ports: ProxyPorts,
) -> Result<Option<SystemProxySnapshot>, String> {
    Err("Системный proxy сейчас реализован только для Windows.".into())
}

#[cfg(windows)]
pub(crate) fn restore_system_proxy(snapshot: Option<SystemProxySnapshot>) -> Result<(), String> {
    use winreg::enums::{HKEY_CURRENT_USER, KEY_WRITE};
    use winreg::RegKey;

    let Some(snapshot) = snapshot else {
        return Ok(());
    };
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let path = r"Software\Microsoft\Windows\CurrentVersion\Internet Settings";
    let key = hkcu
        .open_subkey_with_flags(path, KEY_WRITE)
        .map_err(|e| format!("Не удалось открыть настройки proxy Windows: {e}"))?;

    if let Some(value) = snapshot.proxy_enable {
        key.set_value("ProxyEnable", &value)
            .map_err(|e| format!("Не удалось восстановить ProxyEnable: {e}"))?;
    } else {
        let _ = key.delete_value("ProxyEnable");
    }
    if let Some(value) = snapshot.proxy_server {
        key.set_value("ProxyServer", &value)
            .map_err(|e| format!("Не удалось восстановить ProxyServer: {e}"))?;
    } else {
        let _ = key.delete_value("ProxyServer");
    }
    if let Some(value) = snapshot.proxy_override {
        key.set_value("ProxyOverride", &value)
            .map_err(|e| format!("Не удалось восстановить ProxyOverride: {e}"))?;
    } else {
        let _ = key.delete_value("ProxyOverride");
    }

    let _ = hidden_command("netsh")
        .arg("winhttp")
        .arg("reset")
        .arg("proxy")
        .status();

    Ok(())
}

fn normalize_accent_color(value: &str) -> String {
    let value = value.trim();
    if value.len() == 7
        && value.starts_with('#')
        && value.chars().skip(1).all(|ch| ch.is_ascii_hexdigit())
    {
        value.to_ascii_lowercase()
    } else {
        "#75a7ff".into()
    }
}

fn normalize_ui_style(_value: &str) -> String {
    "signal".into()
}

fn normalize_latency_protocol(value: &str) -> String {
    match value.trim() {
        "" => "nimbo".into(),
        "tcp_connect" | "icmp" | "http_head" | "http_get" | "nimbo" => value.trim().into(),
        _ => "tcp_connect".into(),
    }
}

fn normalize_latency_test_url(value: &str) -> String {
    let value = value.trim();
    if url::Url::parse(value).is_ok_and(|url| {
        matches!(url.scheme(), "http" | "https")
            && url.host_str().is_some()
            && url.username().is_empty()
            && url.password().is_none()
    }) {
        value.into()
    } else {
        "https://www.gstatic.com/generate_204".into()
    }
}

fn normalize_latency_timeout_ms(value: u32) -> u32 {
    value.clamp(500, 60_000)
}

fn normalize_latency_display_format(value: &str) -> String {
    match value.trim() {
        "ms" | "badge" | "numeric" | "bars" | "both" | "dots" => value.trim().into(),
        _ => "ms".into(),
    }
}

fn normalize_app_routing_mode(value: &str) -> String {
    match value.trim() {
        "proxy" => "proxy".into(),
        _ => "direct".into(),
    }
}

fn normalize_xudp_udp443_mode(value: &str) -> String {
    match value.trim() {
        "allow" | "skip" | "reject" => value.trim().into(),
        _ => "reject".into(),
    }
}

fn normalize_preferred_ip_family(value: &str) -> String {
    match value.trim() {
        "auto" | "ipv4" | "ipv6" => value.trim().into(),
        _ => "auto".into(),
    }
}

fn normalize_server_sorting(value: &str) -> String {
    match value.trim() {
        "provider" | "name" | "ping" | "protocol" => value.trim().into(),
        _ => "provider".into(),
    }
}

fn normalize_connect_button_style(value: &str) -> String {
    match value.trim() {
        "classic" | "compact" => value.trim().into(),
        _ => "classic".into(),
    }
}

/// Имя задачи планировщика. Через неё автозапуск работает даже тогда, когда
/// Nimbo запускается с правами администратора: ключ `Run` такие программы
/// молча пропускает, потому что запросить UAC на входе в систему нельзя.
#[cfg(windows)]
const AUTOSTART_TASK_NAME: &str = "Nimbo Autostart";

#[cfg(windows)]
fn is_launch_at_login_enabled() -> Result<bool, String> {
    use winreg::enums::{HKEY_CURRENT_USER, KEY_READ};
    use winreg::RegKey;

    if autostart_task_exists() {
        return Ok(true);
    }

    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let key = match hkcu
        .open_subkey_with_flags(r"Software\Microsoft\Windows\CurrentVersion\Run", KEY_READ)
    {
        Ok(key) => key,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(false),
        Err(e) => return Err(format!("Не удалось открыть автозапуск Windows: {e}")),
    };
    Ok(key.get_value::<String, _>("Nimbo").is_ok())
}

#[cfg(windows)]
fn autostart_task_exists() -> bool {
    hidden_command("schtasks")
        .args(["/Query", "/TN", AUTOSTART_TASK_NAME])
        .status()
        .map(|status| status.success())
        .unwrap_or(false)
}

#[cfg(windows)]
fn remove_autostart_task() {
    let _ = hidden_command("schtasks")
        .args(["/Delete", "/TN", AUTOSTART_TASK_NAME, "/F"])
        .status();
}

/// Создаёт задачу входа в систему с наивысшими правами. Работает только из
/// уже повышенного процесса — иначе планировщик откажет, и мы честно вернём
/// ошибку, чтобы вызывающий откатился на ключ `Run`.
#[cfg(windows)]
fn create_autostart_task(exe: &std::path::Path) -> Result<(), String> {
    let user = std::env::var("USERNAME").unwrap_or_default();
    let domain = std::env::var("USERDOMAIN").unwrap_or_default();
    let principal = if domain.is_empty() {
        user.clone()
    } else {
        format!(r"{domain}\{user}")
    };
    let command = exe.display().to_string().replace('&', "&amp;");

    let xml = format!(
        r#"<?xml version="1.0" encoding="UTF-16"?>
<Task version="1.2" xmlns="http://schemas.microsoft.com/windows/2004/02/mit/task">
  <RegistrationInfo>
    <Description>Автозапуск Nimbo с правами администратора</Description>
  </RegistrationInfo>
  <Triggers>
    <LogonTrigger>
      <Enabled>true</Enabled>
      <UserId>{principal}</UserId>
      <Delay>PT5S</Delay>
    </LogonTrigger>
  </Triggers>
  <Principals>
    <Principal id="Author">
      <UserId>{principal}</UserId>
      <LogonType>InteractiveToken</LogonType>
      <RunLevel>HighestAvailable</RunLevel>
    </Principal>
  </Principals>
  <Settings>
    <MultipleInstancesPolicy>IgnoreNew</MultipleInstancesPolicy>
    <DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries>
    <StopIfGoingOnBatteries>false</StopIfGoingOnBatteries>
    <AllowHardTerminate>false</AllowHardTerminate>
    <StartWhenAvailable>true</StartWhenAvailable>
    <RunOnlyIfNetworkAvailable>false</RunOnlyIfNetworkAvailable>
    <IdleSettings>
      <StopOnIdleEnd>false</StopOnIdleEnd>
      <RestartOnIdle>false</RestartOnIdle>
    </IdleSettings>
    <AllowStartOnDemand>true</AllowStartOnDemand>
    <Enabled>true</Enabled>
    <Hidden>false</Hidden>
    <ExecutionTimeLimit>PT0S</ExecutionTimeLimit>
    <Priority>7</Priority>
  </Settings>
  <Actions Context="Author">
    <Exec>
      <Command>{command}</Command>
    </Exec>
  </Actions>
</Task>
"#
    );

    // schtasks /XML читает файл в UTF-16LE: с обычным UTF-8 он ругается на
    // кодировку, объявленную в самом XML.
    let mut bytes: Vec<u8> = vec![0xFF, 0xFE];
    for unit in xml.encode_utf16() {
        bytes.extend_from_slice(&unit.to_le_bytes());
    }
    let path = std::env::temp_dir().join("nimbo-autostart.xml");
    std::fs::write(&path, &bytes)
        .map_err(|e| format!("Не удалось подготовить задачу автозапуска: {e}"))?;

    let status = hidden_command("schtasks")
        .args(["/Create", "/TN", AUTOSTART_TASK_NAME, "/XML"])
        .arg(&path)
        .arg("/F")
        .status()
        .map_err(|e| format!("Не удалось вызвать планировщик задач: {e}"))?;
    let _ = std::fs::remove_file(&path);

    if !status.success() {
        return Err("Планировщик задач отклонил создание задачи автозапуска.".into());
    }
    Ok(())
}

#[cfg(not(windows))]
fn is_launch_at_login_enabled() -> Result<bool, String> {
    Ok(false)
}

#[cfg(windows)]
fn set_launch_at_login(_app: &AppHandle, enabled: bool) -> Result<(), String> {
    use winreg::enums::HKEY_CURRENT_USER;
    use winreg::RegKey;

    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let (key, _) = hkcu
        .create_subkey(r"Software\Microsoft\Windows\CurrentVersion\Run")
        .map_err(|e| format!("Не удалось открыть автозапуск Windows: {e}"))?;

    let remove_run_value = |key: &winreg::RegKey| -> Result<(), String> {
        match key.delete_value("Nimbo") {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(format!("Не удалось выключить автозапуск: {e}")),
        }
    };

    if enabled {
        let exe = std::env::current_exe()
            .map_err(|e| format!("Не удалось определить путь Nimbo.exe: {e}"))?;

        // Программу, помеченную «запускать от имени администратора», Windows
        // не поднимает из ключа Run: на входе в систему запросить UAC нельзя,
        // и запуск молча пропускается. Поэтому из повышенного процесса
        // регистрируем задачу планировщика с наивысшими правами.
        if is_running_as_admin() {
            match create_autostart_task(&exe) {
                Ok(()) => {
                    // Две записи об автозапуске одновременно не нужны.
                    remove_run_value(&key)?;
                    return Ok(());
                }
                Err(error) => {
                    tracing::warn!(%error, "autostart task creation failed, falling back to Run key");
                }
            }
        }

        let value = format!("\"{}\"", exe.display());
        key.set_value("Nimbo", &value)
            .map_err(|e| format!("Не удалось включить автозапуск: {e}"))?;
    } else {
        remove_autostart_task();
        remove_run_value(&key)?;
    }

    Ok(())
}

#[cfg(not(windows))]
fn set_launch_at_login(_app: &AppHandle, enabled: bool) -> Result<(), String> {
    if enabled {
        return Err("Автозапуск пока поддерживается только на Windows.".into());
    }
    Ok(())
}

#[cfg(not(windows))]
pub(crate) fn restore_system_proxy(_snapshot: Option<SystemProxySnapshot>) -> Result<(), String> {
    Ok(())
}

fn hidden_command(program: &str) -> Command {
    let mut command = Command::new(program);
    command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x08000000);
    }
    command
}

fn hidden_output_command(program: &str) -> Command {
    let mut command = Command::new(program);
    command.stdin(Stdio::null()).stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x08000000);
    }
    command
}

pub(crate) fn hidden_output_path_command(program: &Path) -> Command {
    let mut command = Command::new(program);
    command.stdin(Stdio::null()).stderr(Stdio::piped());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x08000000);
    }
    command
}

fn run_hidden(program: &str, args: &[String]) -> Result<(), String> {
    let status = hidden_command(program)
        .args(args)
        .status()
        .map_err(|e| format!("{program} не запустился: {e}"))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("{program} завершился с кодом {status}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn diagnostic_template_lookup_never_uses_arbitrary_foreign_cache_entry() {
        let mut snapshot = PersistedState::default();
        let server = Server {
            id: "selected-node".into(),
            name: "node".into(),
            server_description: None,
            host_uuid: None,
            xray_json_template_uuid: Some("selected-template".into()),
            protocol: nimbo_subscription::Protocol::Vless(nimbo_subscription::VlessConfig {
                address: "vpn.example".into(),
                port: 443,
                uuid: "aaaaaaaa-bbbb-cccc-dddd-eeeeeeeeeeee".into(),
                flow: None,
                encryption: "none".into(),
                stream: Default::default(),
            }),
        };
        snapshot.xray_templates.insert(
            "foreign-template".into(),
            serde_json::json!({"outbounds":[]}),
        );
        assert!(diagnostic_template_for(&snapshot, &server).is_none());
        snapshot.xray_templates.insert(
            "selected-template".into(),
            serde_json::json!({"outbounds":[{"tag":"proof"}]}),
        );
        assert_eq!(
            diagnostic_template_for(&snapshot, &server).unwrap()["outbounds"][0]["tag"],
            "proof"
        );
    }

    #[test]
    fn awg_runtime_config_overrides_stale_templates_and_disables_mux() {
        let key = "01".repeat(32);
        let mut server = nimbo_subscription::parser::aggregate::parse_single(&format!("[Interface]\nPrivateKey={key}\nAddress=10.0.0.2/32\n[Peer]\nPublicKey={key}\nEndpoint=192.0.2.1:51820\nAllowedIPs=0.0.0.0/0\n")).unwrap();
        let mut snapshot = PersistedState::default();
        assert!(build_runtime_xray_config(&server, &snapshot, ProxyPorts::default()).is_err());
        let nimbo_subscription::Protocol::Awg(awg) = &mut server.protocol else {
            panic!()
        };
        awg.local_socks = Some(nimbo_subscription::AwgLocalSocks {
            port: 43219,
            username: "runtime-user".into(),
            password: "runtime-password-12345".into(),
        });
        snapshot.preferences.tunnel_mux_enabled = true;
        snapshot.xray_templates.insert("default".into(),serde_json::json!({"outbounds":[{"tag":"proxy","protocol":"socks","settings":{"servers":[{"address":"stale.example","port":1234}]}}]}));
        let config = build_runtime_xray_config(&server, &snapshot, ProxyPorts::default()).unwrap();
        let proxy = config["outbounds"]
            .as_array()
            .unwrap()
            .iter()
            .find(|o| o["tag"] == "proxy")
            .unwrap();
        assert_eq!(proxy["settings"]["servers"][0]["port"], 43219);
        assert_eq!(
            proxy["settings"]["servers"][0]["users"][0]["pass"],
            "runtime-password-12345"
        );
        assert!(proxy.get("mux").is_none());
        assert!(!config.to_string().contains("privatekey"));
    }

    #[test]
    fn probe_regression_transport_changes_invalidate_measurements() {
        let server = test_server();
        let original = PersistedState::default();
        let mut changed = original.clone();
        assert!(same_diagnostic_config(&original, &changed, &server));
        changed.preferences.tunnel_tls_fragmentation = true;
        assert!(!same_diagnostic_config(&original, &changed, &server));
        changed
            .subscriptions
            .push(nimbo_subscription::Subscription {
                url: "https://subscription.invalid".into(),
                name: None,
                parser_revision: 0,
                meta: nimbo_subscription::SubscriptionMeta {
                    tls_fragment: Some(TlsFragmentConfig {
                        enabled: true,
                        packets: "tlshello".into(),
                        length: "120-240".into(),
                        interval: "15-30".into(),
                    }),
                    ..Default::default()
                },
                servers: vec![server.clone()],
                info: None,
                fetched_at: 0,
            });
        let before = changed.clone();
        changed.subscriptions[0]
            .meta
            .tls_fragment
            .as_mut()
            .unwrap()
            .length = "80-100".into();
        assert!(!same_diagnostic_config(&before, &changed, &server));
    }

    #[test]
    fn probe_regression_isolated_route_keeps_local_and_provider_fragmentation() {
        let server = test_server();
        let mut snapshot = PersistedState::default();
        snapshot.preferences.tunnel_tls_fragmentation = true;
        let template = diagnostic_transport_template(&snapshot, &server);
        let (_, config) =
            crate::diagnostics::isolated_config(&server, template.as_ref(), "http://probe.invalid")
                .unwrap();
        assert_probe_fragment(&config, "100-200", "10-20");

        let provider = TlsFragmentConfig {
            enabled: true,
            packets: "tlshello".into(),
            length: "120-240".into(),
            interval: "15-30".into(),
        };
        snapshot
            .subscriptions
            .push(nimbo_subscription::Subscription {
                url: "https://subscription.invalid".into(),
                name: None,
                parser_revision: 0,
                meta: nimbo_subscription::SubscriptionMeta {
                    tls_fragment: Some(provider),
                    ..Default::default()
                },
                servers: vec![server.clone()],
                info: None,
                fetched_at: 0,
            });
        let mut raw = serde_json::to_value(nimbo_xray_config::outbound::server_to_outbound(
            &server, "selected",
        ))
        .unwrap();
        raw["streamSettings"]["sockopt"] = json!({"tcpKeepAliveIdle":37});
        snapshot
            .xray_templates
            .insert(DEFAULT_XRAY_TEMPLATE_KEY.into(), json!({"outbounds":[raw]}));
        let original = snapshot.xray_templates.clone();
        let template = diagnostic_transport_template(&snapshot, &server);
        let (_, config) =
            crate::diagnostics::isolated_config(&server, template.as_ref(), "http://probe.invalid")
                .unwrap();
        assert_probe_fragment(&config, "120-240", "15-30");
        assert_eq!(
            config["outbounds"][1]["streamSettings"]["sockopt"]["tcpKeepAliveIdle"],
            37
        );
        assert_eq!(snapshot.xray_templates, original);

        snapshot.subscriptions[0]
            .meta
            .tls_fragment
            .as_mut()
            .unwrap()
            .enabled = false;
        let template = diagnostic_transport_template(&snapshot, &server);
        let (_, config) =
            crate::diagnostics::isolated_config(&server, template.as_ref(), "http://probe.invalid")
                .unwrap();
        assert!(config["outbounds"]
            .as_array()
            .unwrap()
            .iter()
            .all(|out| out["tag"] != "fragment"));
        assert!(config["outbounds"][1]["streamSettings"]["sockopt"]
            .get("dialerProxy")
            .is_none());
    }

    fn assert_probe_fragment(config: &serde_json::Value, length: &str, interval: &str) {
        let tag = &config["routing"]["rules"][0]["outboundTag"];
        let outbounds = config["outbounds"].as_array().unwrap();
        let probe = outbounds.iter().find(|out| &out["tag"] == tag).unwrap();
        assert_eq!(
            probe["streamSettings"]["sockopt"]["dialerProxy"],
            "fragment"
        );
        let fragment = outbounds
            .iter()
            .find(|out| out["tag"] == "fragment")
            .unwrap();
        assert_eq!(fragment["settings"]["fragment"]["length"], length);
        assert_eq!(fragment["settings"]["fragment"]["interval"], interval);
        assert_eq!(config["outbounds"][0]["protocol"], "blackhole");
        assert_eq!(config["inbounds"].as_array().unwrap().len(), 1);
        assert_eq!(config["inbounds"][0]["listen"], "127.0.0.1");
    }

    #[test]
    fn probe_regression_active_route_keeps_lte_fragmentation() {
        let mut server = test_server();
        if let nimbo_subscription::Protocol::Vless(cfg) = &mut server.protocol {
            cfg.stream.security = nimbo_subscription::Security::Tls;
            cfg.stream.sni = Some("vpn.example".into());
        }
        let mut snapshot = PersistedState::default();
        snapshot.preferences.tunnel_tls_fragmentation = true;
        let mut config =
            build_runtime_xray_config(&server, &snapshot, ProxyPorts::default()).unwrap();
        prepare_runtime_ping_route(&server, &snapshot, &mut config).unwrap();
        let tag = &config["routing"]["rules"][0]["outboundTag"];
        let probe = config["outbounds"]
            .as_array()
            .unwrap()
            .iter()
            .find(|out| &out["tag"] == tag)
            .unwrap();
        assert_eq!(
            probe["streamSettings"]["sockopt"]["dialerProxy"],
            "fragment"
        );
        assert_eq!(
            probe["streamSettings"]["tlsSettings"]["serverName"],
            "vpn.example"
        );
        assert!(probe["streamSettings"]["tlsSettings"]
            .get("allowInsecure")
            .is_none());
    }

    #[test]
    fn provider_tls_fragment_values_apply_to_all_proxy_outbounds() {
        let mut config = json!({
            "outbounds": [
                {"tag": "proxy-a", "protocol": "vless"},
                {"tag": "proxy-b", "protocol": "trojan"},
                {"tag": "direct", "protocol": "freedom"}
            ]
        });
        let provider = TlsFragmentConfig {
            enabled: true,
            packets: "tlshello".into(),
            length: "120-240".into(),
            interval: "15-30".into(),
        };

        apply_tls_fragmentation_preferences(
            &mut config,
            &AppPreferences::default(),
            Some(&provider),
        );

        let outbounds = config["outbounds"].as_array().unwrap();
        assert_eq!(
            outbounds[0]["streamSettings"]["sockopt"]["dialerProxy"],
            "fragment"
        );
        assert_eq!(
            outbounds[1]["streamSettings"]["sockopt"]["dialerProxy"],
            "fragment"
        );
        let fragment = outbounds
            .iter()
            .find(|outbound| outbound["tag"] == "fragment")
            .expect("fragment outbound");
        assert_eq!(fragment["settings"]["fragment"]["length"], "120-240");
        assert_eq!(fragment["settings"]["fragment"]["interval"], "15-30");
    }

    #[test]
    fn provider_tls_fragment_off_overrides_local_toggle() {
        let mut config = json!({"outbounds": [{"tag": "proxy", "protocol": "vless"}]});
        let preferences = AppPreferences {
            tunnel_tls_fragmentation: true,
            ..AppPreferences::default()
        };
        let provider = TlsFragmentConfig {
            enabled: false,
            packets: "tlshello".into(),
            length: "100-200".into(),
            interval: "10-20".into(),
        };

        apply_tls_fragmentation_preferences(&mut config, &preferences, Some(&provider));

        let outbounds = config["outbounds"].as_array().unwrap();
        assert!(outbounds
            .iter()
            .all(|outbound| outbound["tag"] != "fragment"));
        assert!(outbounds[0]["streamSettings"]["sockopt"]
            .get("dialerProxy")
            .is_none());
    }

    #[test]
    fn validates_xray_archive_sha256() {
        verify_xray_archive_digest(
            b"nimbo",
            "SHA256= fae4ccc83b91d0f3d002cc9799e33d28a11fd847ab1aa9adf60061ddcde09105",
        )
        .unwrap();
        verify_xray_archive_digest(
            b"nimbo",
            "SHA2-256= fae4ccc83b91d0f3d002cc9799e33d28a11fd847ab1aa9adf60061ddcde09105",
        )
        .unwrap();
        assert!(verify_xray_archive_digest(
            b"nimbo",
            "SHA256= 0000000000000000000000000000000000000000000000000000000000000000"
        )
        .is_err());
    }

    #[test]
    fn resolves_popular_xray_runtime_archives() {
        assert_eq!(
            xray_release_archive_name("windows", "x86_64"),
            Some("Xray-windows-64.zip")
        );
        assert_eq!(
            xray_release_archive_name("linux", "x86_64"),
            Some("Xray-linux-64.zip")
        );
        assert_eq!(
            xray_release_archive_name("linux", "aarch64"),
            Some("Xray-linux-arm64-v8a.zip")
        );
    }

    #[test]
    fn native_tun_captures_ipv4_and_ipv6_default_routes() {
        let mut config = serde_json::json!({ "inbounds": [] });
        add_native_tun_inbound(&mut config, 0, "");
        let settings = &config["inbounds"][0]["settings"];

        assert_eq!(
            settings["gateway"],
            serde_json::json!([TUN_GATEWAY_CIDR, TUN_IPV6_GATEWAY_CIDR])
        );
        assert_eq!(
            settings["autoSystemRoutingTable"],
            serde_json::json!(["0.0.0.0/0", "::/0"])
        );
    }

    #[test]
    fn traffic_rate_uses_the_oldest_sample_in_the_window() {
        let start = std::time::Instant::now();
        let samples = std::collections::VecDeque::from([
            TrafficRuntimeSample {
                at: start,
                upload: 100,
                download: 200,
            },
            TrafficRuntimeSample {
                at: start + std::time::Duration::from_secs(2),
                upload: 2_100,
                download: 4_200,
            },
        ]);

        assert_eq!(traffic_rate(&samples), Some((1_000.0, 2_000.0)));
    }

    #[cfg(windows)]
    #[test]
    fn command_timeout_reader_drains_large_powershell_output() {
        let mut command = hidden_output_command("powershell");
        command
            .arg("-NoProfile")
            .arg("-Command")
            .arg("[Console]::Out.Write(('x' * 262144))")
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());

        let output = command_output_with_timeout(command, std::time::Duration::from_secs(5))
            .expect("large piped output must not deadlock");

        assert!(output.status.success());
        assert_eq!(output.stdout.len(), 262_144);
        assert!(output.stderr.is_empty());
    }

    #[cfg(windows)]
    #[test]
    fn native_windows_connection_table_does_not_depend_on_powershell() {
        let started = std::time::Instant::now();
        let connections = windows_network_connections()
            .expect("Windows IP Helper API must return the connection table");

        assert!(started.elapsed() < std::time::Duration::from_secs(3));
        assert!(connections.iter().all(|connection| {
            connection.local_port > 0
                && (connection.protocol == "udp" || connection.remote_port > 0)
        }));
    }

    #[test]
    fn latency_dedicated_route_overrides_direct_rules_and_ignores_foreign_outbounds() {
        let mut server = test_server();
        // Xray 26.9.30 rejects unencrypted public VLESS; this offline fixture uses
        // a private endpoint and is only parsed via `run -test` (never started).
        if let nimbo_subscription::Protocol::Vless(config) = &mut server.protocol {
            config.address = "127.0.0.1".into();
        }
        let snapshot = PersistedState::default();
        let mut config =
            build_runtime_xray_config(&server, &snapshot, ProxyPorts::default()).unwrap();
        config["routing"]["rules"] = serde_json::json!([
            {"type":"field", "domain":["domain:gstatic.com"], "outboundTag":"direct"},
            {"type":"field", "network":"tcp,udp", "outboundTag":"direct"}
        ]);
        config["outbounds"][0] = serde_json::json!({"tag":"proxy", "protocol":"freedom"});
        let route = crate::latency::PingRoute::prepare(&server, &mut config).unwrap();
        add_native_tun_inbound(&mut config, 0, "");
        let rule = &config["routing"]["rules"][0];
        let inbound_tag = rule["inboundTag"][0].as_str().unwrap();
        let inbound = config["inbounds"]
            .as_array()
            .unwrap()
            .iter()
            .find(|v| v["tag"] == inbound_tag)
            .unwrap();
        assert_eq!(inbound["listen"], "127.0.0.1");
        assert_eq!(inbound["port"], route.port);
        assert_eq!(inbound["protocol"], "http");
        assert_eq!(inbound["sniffing"]["enabled"], false);
        assert!(
            inbound["settings"]["accounts"][0]["pass"]
                .as_str()
                .unwrap()
                .len()
                >= 32
        );
        let outbound = config["outbounds"]
            .as_array()
            .unwrap()
            .iter()
            .find(|v| v["tag"] == rule["outboundTag"])
            .unwrap();
        assert_eq!(outbound["protocol"], "vless");
        assert_eq!(outbound["settings"]["vnext"][0]["address"], "127.0.0.1");
        assert!(rule.get("balancerTag").is_none());
        assert_eq!(config["routing"]["rules"][1]["outboundTag"], "direct");
        if let Some(path) = std::env::var_os("NIMBO_PING_CONFIG_TEST_OUTPUT") {
            // Config-only test: remove the TUN inbound so validation needs no
            // device/privilege. No connection or listener is started by -test.
            let mut check = config.clone();
            check["inbounds"]
                .as_array_mut()
                .unwrap()
                .retain(|v| v["protocol"] != "tun");
            std::fs::write(path, serde_json::to_vec_pretty(&check).unwrap()).unwrap();
        }
        let another = crate::latency::PingRoute::prepare(&server, &mut config).unwrap();
        assert!(route != another); // same-server reconnect still has new credentials
    }

    #[test]
    fn latency_unavailable_preparation_keeps_original_vpn_config() {
        let server = test_server();
        // Failure after an outbound and inbound would already have been added.
        for routing in [
            serde_json::json!({"rules":"unsupported"}),
            serde_json::json!("unsupported"),
            serde_json::Value::Null,
        ] {
            let mut config = serde_json::json!({"outbounds":[], "inbounds":[], "routing":routing});
            let original = config.clone();
            let route = crate::latency::PingRoute::prepare(&server, &mut config).ok();
            assert!(route.is_none());
            assert_eq!(config, original);
        }
    }

    #[test]
    fn latency_saved_ids_defaults_and_url_validation() {
        for id in ["tcp_connect", "icmp", "http_head", "http_get", "nimbo"] {
            assert_eq!(normalize_latency_protocol(id), id);
        }
        for id in ["ms", "badge", "numeric", "bars", "both", "dots"] {
            assert_eq!(normalize_latency_display_format(id), id);
        }
        assert_eq!(normalize_latency_protocol("bad"), "tcp_connect");
        assert_eq!(AppPreferences::default().latency_protocol, "nimbo");
        for url in ["http://", "ftp://example.com", "https://u:p@example.com"] {
            assert_eq!(
                normalize_latency_test_url(url),
                AppPreferences::default().latency_test_url
            );
        }
        assert_eq!(normalize_latency_timeout_ms(0), 500);
        assert_eq!(normalize_latency_timeout_ms(u32::MAX), 60_000);
    }

    #[test]
    fn gaming_routes_only_this_session_before_fallback() {
        let mut state = PersistedState::default();
        state.active_routing_profile = "global".into();
        let server = test_server();
        let build = |s: &PersistedState| {
            build_runtime_xray_config(&server, s, ProxyPorts::default()).unwrap()["routing"]
                ["rules"]
                .clone()
        };
        let ordinary = build(&state);
        state.session_gaming = true;
        let gaming = build(&state);
        let rules = gaming.as_array().unwrap();
        let end = rules.iter().position(is_xray_proxy_fallback_rule).unwrap();
        assert_eq!(rules.len(), ordinary.as_array().unwrap().len() + 2);
        assert!(rules[end - 2]["domain"]
            .as_array()
            .unwrap()
            .iter()
            .any(|v| v == "domain:ru"));
        assert_eq!(rules[end - 2]["outboundTag"], "direct");
        assert_eq!(rules[end - 1]["ip"][0], "geoip:ru");
        assert_eq!(rules[end - 1]["outboundTag"], "direct");
        state.session_gaming = false;
        assert_eq!(build(&state), ordinary);
    }

    #[test]
    fn gaming_preserves_block_and_provider_balancer() {
        let mut config = serde_json::json!({"routing":{"rules":[
            {"domain":["domain:blocked.ru"],"outboundTag":"block"},
            {"ip":["geoip:private"],"outboundTag":"direct"},
            {"network":"tcp,udp","balancerTag":"auto"}
        ]}});
        apply_gaming_routing(&mut config).unwrap();
        let rules = &config["routing"]["rules"];
        assert_eq!(rules[0]["outboundTag"], "block");
        assert_eq!(rules[2]["outboundTag"], "direct");
        assert_eq!(rules[4]["balancerTag"], "auto");
    }

    fn test_server() -> Server {
        Server {
            id: "server-1".into(),
            name: "Server 1".into(),
            server_description: None,
            host_uuid: None,
            xray_json_template_uuid: None,
            protocol: nimbo_subscription::Protocol::Vless(nimbo_subscription::VlessConfig {
                address: "example.com".into(),
                port: 443,
                uuid: "aaaaaaaa-bbbb-cccc-dddd-eeeeeeeeeeee".into(),
                flow: None,
                encryption: "none".into(),
                stream: nimbo_subscription::StreamSettings::default(),
            }),
        }
    }

    fn snapshot_with_provider_app_rule(
        server: Server,
        rule: nimbo_subscription::SubscriptionAppProxyRule,
    ) -> PersistedState {
        let mut snapshot = PersistedState {
            active_subscription_url: Some("https://example.com/sub".into()),
            ..Default::default()
        };
        snapshot
            .subscriptions
            .push(nimbo_subscription::Subscription {
                url: "https://example.com/sub".into(),
                name: Some("Test".into()),
                parser_revision: 0,
                meta: nimbo_subscription::SubscriptionMeta {
                    app_proxy_rules: vec![rule],
                    ..Default::default()
                },
                servers: vec![server],
                info: None,
                fetched_at: 0,
            });
        snapshot
    }

    #[test]
    fn active_connection_process_rule_wins_over_local_proxy_endpoint() {
        let snapshot = PersistedState {
            connected: true,
            ..Default::default()
        };
        let app_rules = vec![AppProxyRule {
            id: "opera-direct".into(),
            name: "Opera".into(),
            executable_path: "opera.exe".into(),
            mode: AppProxyMode::Direct,
            enabled: true,
        }];

        let decision = classify_active_connection(
            &snapshot,
            None,
            &[],
            &app_rules,
            &XrayRoutingProfileRules::default(),
            "opera.exe",
            None,
            "127.0.0.1",
            ProxyPorts::default().socks,
            ProxyPorts::default(),
        );

        assert!(matches!(decision.route, ActiveConnectionRoute::Direct));
        assert_eq!(decision.rule, "process rule");

        let decision_from_path = classify_active_connection(
            &snapshot,
            None,
            &[],
            &app_rules,
            &XrayRoutingProfileRules::default(),
            "Unknown process",
            Some(r"C:\Users\User\AppData\Local\Programs\Opera\opera.exe"),
            "127.0.0.1",
            ProxyPorts::default().socks,
            ProxyPorts::default(),
        );

        assert!(matches!(
            decision_from_path.route,
            ActiveConnectionRoute::Direct
        ));
        assert_eq!(decision_from_path.rule, "process rule");
    }

    #[test]
    fn active_connections_hide_local_loopback_noise_but_keep_proxy_clients() {
        let ports = ProxyPorts::default();

        assert!(should_hide_internal_connection(
            "opera.exe",
            "127.0.0.1",
            "127.0.0.1",
            13000,
            ports,
        ));
        assert!(!should_hide_internal_connection(
            "opera.exe",
            "127.0.0.1",
            "127.0.0.1",
            ports.socks,
            ports,
        ));
        assert!(should_hide_internal_connection(
            "xray.exe",
            "192.168.1.20",
            "1.1.1.1",
            443,
            ports,
        ));
    }

    #[test]
    fn exact_nimbo_system_proxy_matches_only_own_full_proxy_string() {
        let ports = ProxyPorts::default();

        assert!(is_exact_nimbo_system_proxy(
            "http=127.0.0.1:10809;https=127.0.0.1:10809;socks=127.0.0.1:10808",
            ports,
        ));
        assert!(is_exact_nimbo_system_proxy(
            " socks=127.0.0.1:10808 ; http=127.0.0.1:10809 ; https=127.0.0.1:10809 ",
            ports,
        ));
        assert!(!is_exact_nimbo_system_proxy("127.0.0.1:10809", ports));
        assert!(!is_exact_nimbo_system_proxy(
            "http=127.0.0.1:7890;https=127.0.0.1:7890;socks=127.0.0.1:7890",
            ports,
        ));
    }

    #[test]
    fn xray_app_rules_emit_process_name_for_paths() {
        let rules = xray_app_rules(&[AppProxyRule {
            id: "opera-proxy".into(),
            name: "Opera".into(),
            executable_path: r"C:\Users\User\AppData\Local\Programs\Opera\opera.exe".into(),
            mode: AppProxyMode::Proxy,
            enabled: true,
        }]);

        assert_eq!(rules[0].process, "opera.exe");
        assert_eq!(rules[0].mode, XrayAppRoutingMode::Proxy);
        assert!(rules[0].enabled);
    }

    #[test]
    fn external_drive_telegram_rule_matches_the_process_name() {
        let rules = xray_app_rules(&[AppProxyRule {
            id: "telegram-proxy".into(),
            name: "Telegram".into(),
            executable_path: r"E:\Portable\Telegram Desktop\Telegram.exe".into(),
            mode: AppProxyMode::Proxy,
            enabled: true,
        }]);

        assert_eq!(rules[0].process, "Telegram.exe");
        assert_eq!(rules[0].mode, XrayAppRoutingMode::Proxy);
        assert!(rules[0].enabled);
    }

    #[test]
    fn provider_app_rule_can_be_disabled_locally() {
        let server = test_server();
        let mut snapshot = snapshot_with_provider_app_rule(
            server.clone(),
            nimbo_subscription::SubscriptionAppProxyRule {
                id: "provider-opera".into(),
                name: "Opera".into(),
                executable_path: "opera.exe".into(),
                mode: nimbo_subscription::SubscriptionAppProxyMode::Direct,
                enabled: true,
                source: Some("process-direct".into()),
            },
        );
        snapshot.app_proxy_rules.push(AppProxyRule {
            id: "local-opera".into(),
            name: "Opera".into(),
            executable_path: r"C:\Program Files\Opera\opera.exe".into(),
            mode: AppProxyMode::Proxy,
            enabled: false,
        });

        let rules = combined_app_proxy_rules(&snapshot, &server);

        assert_eq!(rules.len(), 1);
        assert!(!rules[0].enabled);
        assert_eq!(rules[0].mode, AppProxyMode::Direct);
    }

    #[test]
    fn local_enabled_app_rule_overrides_provider_mode() {
        let server = test_server();
        let mut snapshot = snapshot_with_provider_app_rule(
            server.clone(),
            nimbo_subscription::SubscriptionAppProxyRule {
                id: "provider-opera".into(),
                name: "Opera".into(),
                executable_path: "opera.exe".into(),
                mode: nimbo_subscription::SubscriptionAppProxyMode::Direct,
                enabled: true,
                source: Some("process-direct".into()),
            },
        );
        snapshot.app_proxy_rules.push(AppProxyRule {
            id: "local-opera".into(),
            name: "Opera override".into(),
            executable_path: r"C:\Program Files\Opera\opera.exe".into(),
            mode: AppProxyMode::Proxy,
            enabled: true,
        });

        let rules = combined_app_proxy_rules(&snapshot, &server);

        assert_eq!(rules.len(), 1);
        assert!(rules[0].enabled);
        assert_eq!(rules[0].mode, AppProxyMode::Proxy);
        assert_eq!(rules[0].name, "Opera override");
    }

    #[test]
    fn runtime_config_local_proxy_override_emits_proxy_process_rule() {
        let server = test_server();
        let mut snapshot = snapshot_with_provider_app_rule(
            server.clone(),
            nimbo_subscription::SubscriptionAppProxyRule {
                id: "provider-opera".into(),
                name: "Opera".into(),
                executable_path: "opera.exe".into(),
                mode: nimbo_subscription::SubscriptionAppProxyMode::Direct,
                enabled: true,
                source: Some("process-direct".into()),
            },
        );
        snapshot.app_proxy_rules.push(AppProxyRule {
            id: "local-opera".into(),
            name: "Opera override".into(),
            executable_path: r"C:\Program Files\Opera\opera.exe".into(),
            mode: AppProxyMode::Proxy,
            enabled: true,
        });

        let config = build_runtime_xray_config(&server, &snapshot, ProxyPorts::default()).unwrap();
        let rules = config["routing"]["rules"].as_array().unwrap();
        let process_rule = rules
            .iter()
            .find(|rule| {
                rule.get("process")
                    .and_then(serde_json::Value::as_array)
                    .is_some_and(|items| items.iter().any(|item| item == "opera.exe"))
            })
            .expect("missing opera process rule");

        assert_eq!(process_rule["outboundTag"], "proxy");
        assert_eq!(rules.last().unwrap()["outboundTag"], "proxy");
    }

    #[test]
    fn merge_template_routing_keeps_template_rules_before_proxy_fallback() {
        let mut routing_value = json!({
            "rules": [
                {
                    "domain": ["regexp:.*\\.ru$"],
                    "outboundTag": "direct"
                }
            ]
        });
        let base_config = json!({
            "routing": {
                "rules": [
                    {
                        "type": "field",
                        "inboundTag": ["api"],
                        "outboundTag": "api"
                    },
                    {
                        "type": "field",
                        "network": "tcp,udp",
                        "outboundTag": "proxy"
                    }
                ]
            }
        });

        merge_template_routing(routing_value.as_object_mut().unwrap(), &base_config);

        let rules = routing_value["rules"].as_array().unwrap();
        assert_eq!(rules[0]["outboundTag"], "api");
        assert_eq!(rules[1]["outboundTag"], "direct");
        assert_eq!(rules[1]["type"], "field");
        assert_eq!(rules[2]["outboundTag"], "proxy");
    }

    #[test]
    fn merge_template_routing_drops_template_direct_fallback() {
        let mut routing_value = json!({
            "rules": [
                {
                    "network": "tcp,udp",
                    "outboundTag": "direct"
                },
                {
                    "domain": ["domain:direct.example"],
                    "outboundTag": "direct"
                }
            ]
        });
        let base_config = json!({
            "routing": {
                "rules": [
                    {
                        "type": "field",
                        "network": "tcp,udp",
                        "outboundTag": "proxy"
                    }
                ]
            }
        });

        merge_template_routing(routing_value.as_object_mut().unwrap(), &base_config);

        let rules = routing_value["rules"].as_array().unwrap();
        assert!(rules.iter().any(|rule| {
            rule.get("domain")
                .and_then(serde_json::Value::as_array)
                .map(|domains| {
                    domains
                        .iter()
                        .any(|domain| domain == "domain:direct.example")
                })
                .unwrap_or(false)
        }));
        assert!(!rules.iter().any(|rule| {
            rule.get("outboundTag") == Some(&json!("direct"))
                && rule.get("network").and_then(serde_json::Value::as_str) == Some("tcp,udp")
        }));
        assert_eq!(rules.last().unwrap()["outboundTag"], "proxy");
    }

    #[test]
    fn merge_template_routing_drops_template_balancer_fallback() {
        let mut routing_value = json!({
            "balancers": [
                {
                    "tag": "BALANCER-BACKUP",
                    "selector": ["backup"],
                    "fallbackTag": "direct"
                }
            ],
            "rules": [
                {
                    "network": "tcp,udp",
                    "balancerTag": "BALANCER-BACKUP"
                },
                {
                    "domain": ["domain:direct.example"],
                    "balancerTag": "BALANCER-BACKUP"
                }
            ]
        });
        let base_config = json!({
            "routing": {
                "rules": [
                    {
                        "type": "field",
                        "process": ["opera.exe"],
                        "outboundTag": "proxy"
                    },
                    {
                        "type": "field",
                        "network": "tcp,udp",
                        "outboundTag": "proxy"
                    }
                ]
            }
        });

        merge_template_routing(routing_value.as_object_mut().unwrap(), &base_config);

        let rules = routing_value["rules"].as_array().unwrap();
        assert_eq!(rules[0]["process"][0], "opera.exe");
        assert!(!rules.iter().any(|rule| {
            rule.get("balancerTag") == Some(&json!("BALANCER-BACKUP"))
                && rule.get("network").and_then(serde_json::Value::as_str) == Some("tcp,udp")
        }));
        assert!(rules.iter().any(|rule| {
            rule.get("balancerTag") == Some(&json!("BALANCER-BACKUP"))
                && rule
                    .get("domain")
                    .and_then(serde_json::Value::as_array)
                    .is_some()
        }));
        assert_eq!(rules.last().unwrap()["outboundTag"], "proxy");
    }

    #[test]
    fn subscription_xray_template_urls_keep_public_subscription_query() {
        let urls = subscription_xray_template_urls(
            "https://example.com/api/sub/e37b73d0-ec4d-4b49-b4cd-86685d6703ee?token=abc",
        );

        assert_eq!(
            urls.first().map(String::as_str),
            Some("https://example.com/api/sub/e37b73d0-ec4d-4b49-b4cd-86685d6703ee/happ?token=abc")
        );
        assert!(urls.iter().any(|url| url
            == "https://example.com/api/sub/e37b73d0-ec4d-4b49-b4cd-86685d6703ee/xray-json?token=abc"));
    }

    #[test]
    fn subscription_xray_template_urls_support_short_public_paths() {
        let urls = subscription_xray_template_urls("https://example.com/short-id?token=abc");

        assert!(urls
            .iter()
            .position(|url| url == "https://example.com/short-id/happ?token=abc")
            .is_some());
        assert!(urls
            .iter()
            .any(|url| url == "https://example.com/short-id/xray-json?token=abc"));
        assert!(urls
            .iter()
            .any(|url| url == "https://example.com/short-id/json?token=abc"));
    }

    #[test]
    fn runtime_config_uses_single_cached_template_as_default() {
        let server = Server {
            id: "server-1".into(),
            name: "Server 1".into(),
            server_description: None,
            host_uuid: None,
            xray_json_template_uuid: None,
            protocol: nimbo_subscription::Protocol::Vless(nimbo_subscription::VlessConfig {
                address: "example.com".into(),
                port: 443,
                uuid: "aaaaaaaa-bbbb-cccc-dddd-eeeeeeeeeeee".into(),
                flow: None,
                encryption: "none".into(),
                stream: nimbo_subscription::StreamSettings::default(),
            }),
        };
        let mut snapshot = PersistedState::default();
        snapshot.xray_templates.insert(
            "tpl-1".into(),
            json!({
                "routing": {
                    "rules": [
                        {
                            "domain": ["domain:example.org"],
                            "outboundTag": "direct"
                        }
                    ]
                },
                "outbounds": [
                    {
                        "tag": "direct",
                        "protocol": "freedom"
                    },
                    {
                        "tag": "block",
                        "protocol": "blackhole"
                    }
                ]
            }),
        );

        let config = build_runtime_xray_config(&server, &snapshot, ProxyPorts::default()).unwrap();
        let rules = config["routing"]["rules"].as_array().unwrap();

        assert!(rules.iter().any(|rule| {
            rule.get("domain")
                .and_then(serde_json::Value::as_array)
                .map(|domains| domains.iter().any(|domain| domain == "domain:example.org"))
                .unwrap_or(false)
        }));
    }

    #[test]
    fn ad_blocking_is_final_runtime_overlay_and_leaves_cached_template_unchanged() {
        let server = test_server();
        let mut snapshot = PersistedState::default();
        snapshot.xray_templates.insert("local".into(), json!({
            "routing":{"rules":[{"domain":["domain:provider.invalid"], "outboundTag":"direct"}]},
            "outbounds":[{"tag":"direct","protocol":"freedom"},{"tag":"block","protocol":"blackhole"}]
        }));
        let stored = snapshot.xray_templates.clone();
        assert!(!snapshot.preferences.ad_blocking_enabled);
        let off = build_runtime_xray_config(&server, &snapshot, ProxyPorts::default()).unwrap();
        snapshot.preferences.ad_blocking_enabled = true;
        let on = build_runtime_xray_config(&server, &snapshot, ProxyPorts::default()).unwrap();
        assert_eq!(snapshot.xray_templates, stored);
        assert_eq!(
            on["routing"]["rules"][0]["domain"][0],
            "domain:doubleclick.net"
        );
        assert!(off["routing"]["rules"]
            .as_array()
            .unwrap()
            .iter()
            .all(|r| r["domain"][0] != "domain:doubleclick.net"));
        assert!(on["routing"]["rules"]
            .as_array()
            .unwrap()
            .iter()
            .any(|r| r["domain"][0] == "domain:provider.invalid"));
        let migrated: AppPreferences = serde_json::from_value(json!({})).unwrap();
        assert!(!migrated.ad_blocking_enabled);
    }

    #[test]
    fn runtime_config_preserves_remnawave_proxy_pool_and_removes_balancer_fallback() {
        let server = Server {
            id: "server-1".into(),
            name: "Server 1".into(),
            server_description: None,
            host_uuid: None,
            xray_json_template_uuid: None,
            protocol: nimbo_subscription::Protocol::Vless(nimbo_subscription::VlessConfig {
                address: "example.com".into(),
                port: 443,
                uuid: "aaaaaaaa-bbbb-cccc-dddd-eeeeeeeeeeee".into(),
                flow: None,
                encryption: "none".into(),
                stream: nimbo_subscription::StreamSettings::default(),
            }),
        };
        let mut snapshot = PersistedState::default();
        snapshot.xray_templates.insert(
            "default".into(),
            json!({
                "routing": {
                    "balancers": [
                        {
                            "tag": "BALANCER",
                            "selector": ["proxy", "proxy-2"]
                        }
                    ],
                    "rules": [
                        {
                            "domain": ["domain:example.org"],
                            "outboundTag": "direct"
                        },
                        {
                            "network": "tcp,udp",
                            "balancerTag": "BALANCER"
                        }
                    ]
                },
                "outbounds": [
                    {
                        "tag": "proxy",
                        "protocol": "vless"
                    },
                    {
                        "tag": "proxy-2",
                        "protocol": "vless"
                    }
                ]
            }),
        );

        let config = build_runtime_xray_config(&server, &snapshot, ProxyPorts::default()).unwrap();
        let outbounds = config["outbounds"].as_array().unwrap();
        let rules = config["routing"]["rules"].as_array().unwrap();

        assert!(outbounds.iter().any(|outbound| outbound["tag"] == "proxy"));
        assert!(outbounds
            .iter()
            .any(|outbound| outbound["tag"] == "proxy-2"));
        assert!(config["routing"].get("balancers").is_some());
        assert!(rules.iter().any(|rule| {
            rule.get("domain")
                .and_then(serde_json::Value::as_array)
                .map(|domains| domains.iter().any(|domain| domain == "domain:example.org"))
                .unwrap_or(false)
        }));
        assert!(!rules.iter().any(|rule| {
            rule.get("balancerTag") == Some(&json!("BALANCER"))
                && rule.get("network").and_then(serde_json::Value::as_str) == Some("tcp,udp")
        }));
        assert_eq!(rules.last().unwrap()["outboundTag"], "proxy");
    }

    #[test]
    fn dns_template_query_strategy_is_normalized_for_dns_section() {
        let mut dns = json!({
            "tag": "dns_out",
            "queryStrategy": "IPIfNonMatch",
            "servers": [{ "address": "https://dns.google/dns-query" }]
        });

        normalize_xray_dns_config(&mut dns);

        assert_eq!(dns["queryStrategy"], "UseIP");
    }

    #[test]
    fn fake_dns_ipv4s_are_not_used_as_real_bypass_targets() {
        let mut ips = Vec::new();

        push_real_ipv4(&mut ips, Ipv4Addr::new(198, 18, 0, 20));
        push_real_ipv4(&mut ips, Ipv4Addr::new(198, 19, 255, 1));
        push_real_ipv4(&mut ips, Ipv4Addr::new(203, 0, 113, 10));

        assert_eq!(ips, vec!["203.0.113.10"]);
    }

    #[test]
    fn freedom_outbounds_from_templates_use_xray_dns() {
        let mut config = json!({
            "outbounds": [
                {
                    "tag": "direct",
                    "protocol": "freedom"
                },
                {
                    "tag": "proxy",
                    "protocol": "vless"
                }
            ]
        });

        normalize_xray_outbounds(config.as_object_mut().unwrap());

        assert_eq!(
            config["outbounds"][0]["settings"]["domainStrategy"],
            "UseIP"
        );
        assert!(config["outbounds"][1].get("settings").is_none());
    }

    #[test]
    fn xray_template_cache_keys_full_config_by_matching_server() {
        let server = Server {
            id: "known-server".into(),
            name: "Server 1".into(),
            server_description: None,
            host_uuid: None,
            xray_json_template_uuid: None,
            protocol: nimbo_subscription::Protocol::Vless(nimbo_subscription::VlessConfig {
                address: "edge.example.com".into(),
                port: 443,
                uuid: "aaaaaaaa-bbbb-cccc-dddd-eeeeeeeeeeee".into(),
                flow: None,
                encryption: "none".into(),
                stream: nimbo_subscription::StreamSettings::default(),
            }),
        };
        let body = json!({
            "remarks": "Server 1",
            "routing": {
                "rules": [
                    {
                        "domain": ["domain:from-remnawave.example"],
                        "outboundTag": "direct"
                    }
                ]
            },
            "outbounds": [
                {
                    "tag": "proxy",
                    "protocol": "vless",
                    "settings": {
                        "vnext": [
                            {
                                "address": "edge.example.com",
                                "port": 443,
                                "users": [
                                    {
                                        "id": "aaaaaaaa-bbbb-cccc-dddd-eeeeeeeeeeee",
                                        "encryption": "none"
                                    }
                                ]
                            }
                        ]
                    },
                    "streamSettings": {
                        "network": "tcp"
                    }
                },
                {
                    "tag": "direct",
                    "protocol": "freedom"
                }
            ]
        })
        .to_string();

        let templates =
            extract_xray_templates_with_server_keys(&body, std::slice::from_ref(&server));
        let mut snapshot = PersistedState::default();
        snapshot.xray_templates.insert(
            server_xray_template_key(&server.id),
            templates[&server_xray_template_key(&server.id)].clone(),
        );

        let config = build_runtime_xray_config(&server, &snapshot, ProxyPorts::default()).unwrap();
        let rules = config["routing"]["rules"].as_array().unwrap();

        assert!(rules.iter().any(|rule| {
            rule.get("domain")
                .and_then(serde_json::Value::as_array)
                .map(|domains| {
                    domains
                        .iter()
                        .any(|domain| domain == "domain:from-remnawave.example")
                })
                .unwrap_or(false)
        }));
    }

    #[test]
    fn runtime_config_uses_server_template_uuid() {
        let server_a = Server {
            id: "server-a".into(),
            name: "Server A".into(),
            server_description: None,
            host_uuid: None,
            xray_json_template_uuid: Some("tpl-a".into()),
            protocol: nimbo_subscription::Protocol::Vless(nimbo_subscription::VlessConfig {
                address: "a.example.com".into(),
                port: 443,
                uuid: "aaaaaaaa-bbbb-cccc-dddd-eeeeeeeeeeee".into(),
                flow: None,
                encryption: "none".into(),
                stream: nimbo_subscription::StreamSettings::default(),
            }),
        };
        let server_b = Server {
            id: "server-b".into(),
            name: "Server B".into(),
            server_description: None,
            host_uuid: None,
            xray_json_template_uuid: Some("tpl-b".into()),
            protocol: nimbo_subscription::Protocol::Vless(nimbo_subscription::VlessConfig {
                address: "b.example.com".into(),
                port: 443,
                uuid: "bbbbbbbb-bbbb-cccc-dddd-eeeeeeeeeeee".into(),
                flow: None,
                encryption: "none".into(),
                stream: nimbo_subscription::StreamSettings::default(),
            }),
        };
        let subscription_url = "https://example.com/sub";
        let mut snapshot = PersistedState::default();
        snapshot.subscriptions.push(Subscription {
            url: subscription_url.into(),
            name: None,
            parser_revision: 0,
            meta: Default::default(),
            servers: vec![server_a, server_b.clone()],
            info: None,
            fetched_at: 0,
        });
        snapshot.xray_templates.insert(
            namespaced_xray_template_key(subscription_url, "tpl-a"),
            json!({
                "routing": {
                    "rules": [
                        {
                            "domain": ["domain:a.example"],
                            "outboundTag": "direct"
                        }
                    ]
                },
                "outbounds": [
                    {
                        "tag": "proxy",
                        "protocol": "freedom"
                    }
                ]
            }),
        );
        snapshot.xray_templates.insert(
            namespaced_xray_template_key(subscription_url, "tpl-b"),
            json!({
                "routing": {
                    "rules": [
                        {
                            "domain": ["domain:b.example"],
                            "outboundTag": "direct"
                        }
                    ]
                },
                "outbounds": [
                    {
                        "tag": "proxy",
                        "protocol": "freedom"
                    }
                ]
            }),
        );

        let config =
            build_runtime_xray_config(&server_b, &snapshot, ProxyPorts::default()).unwrap();
        let rules = config["routing"]["rules"].as_array().unwrap();

        assert!(rules.iter().any(|rule| {
            rule.get("domain")
                .and_then(serde_json::Value::as_array)
                .map(|domains| domains.iter().any(|domain| domain == "domain:b.example"))
                .unwrap_or(false)
        }));
        assert!(!rules.iter().any(|rule| {
            rule.get("domain")
                .and_then(serde_json::Value::as_array)
                .map(|domains| domains.iter().any(|domain| domain == "domain:a.example"))
                .unwrap_or(false)
        }));
    }

    #[test]
    fn log_parser_handles_tracing_format() {
        let entry = parse_log_line(
            "nimbo",
            "2026-06-12T14:15:16.123456Z  WARN nimbo_ui::commands: reconnect failed",
        )
        .unwrap();

        assert_eq!(entry.timestamp.as_deref(), Some("2026-06-12 14:15:16"));
        assert_eq!(entry.level, "warn");
        assert_eq!(entry.message, "nimbo_ui::commands: reconnect failed");
    }

    #[test]
    fn warning_with_error_word_stays_warning() {
        let entry = parse_log_line(
            "xray",
            "2026/06/12 14:15:16.123 [Warning] observatory: error ping endpoint",
        )
        .unwrap();

        assert_eq!(entry.level, "warn");
        assert_eq!(entry.timestamp.as_deref(), Some("2026/06/12 14:15:16"));
    }
}

/// Текст отказа, когда TUN требует повышенных прав. На Windows у пользователя
/// есть кнопка перезапуска, на Linux её нет — там подсказываем рабочую команду
/// вместо предложения, которое ничего не сделает.
/// Нужны ли GUI собственные права для TUN. На Linux всю привилегированную
/// работу делает хелпер, поэтому проверять root у интерфейса незачем.
fn tun_requires_local_elevation() -> bool {
    #[cfg(target_os = "linux")]
    {
        !crate::helper_linux::is_available()
    }
    #[cfg(not(target_os = "linux"))]
    {
        true
    }
}

fn elevation_required_message() -> String {
    #[cfg(target_os = "linux")]
    {
        return "Служба Nimbo для TUN не запущена. Переустановите Nimbo или включите её командой                 `sudo systemctl enable --now nimbo-helper`."
            .into();
    }
    #[allow(unreachable_code)]
    if cfg!(windows) {
        "TUN установлен, но для подключения нужен запуск от имени администратора. Перезапусти Nimbo от имени администратора и подключись снова."
            .into()
    } else {
        "TUN требует прав root. Запусти Nimbo через pkexec или sudo — например `pkexec nimbo` — либо используй режим «Прокси», который работает без повышения прав."
            .into()
    }
}

/// Группа правил брандмауэра. По ней правила снимаются одним запросом и не
/// задевают чужие.
#[cfg(windows)]
const KILL_SWITCH_GROUP: &str = "Nimbo Kill Switch";

/// Включает kill switch: политика исходящего трафика становится «блокировать»,
/// и разрешается только то, без чего связь не восстановится.
///
/// Работает через PowerShell-командлеты брандмауэра. Возвращает прежнюю
/// политику по профилям — её нужно вернуть при выключении.
#[cfg(windows)]
fn apply_windows_kill_switch(bypass_ips: &[String], xray_path: &Path) -> Vec<(String, String)> {
    let previous = read_firewall_policy();

    // Снимаем возможные остатки прошлого сеанса: если приложение упало,
    // правила могли пережить перезагрузку.
    let _ = run_powershell(&format!(
        "Remove-NetFirewallRule -Group '{KILL_SWITCH_GROUP}' -ErrorAction SilentlyContinue"
    ));

    let mut script = String::new();
    // Трафик приложений уходит в туннель — разрешаем сам интерфейс целиком.
    script.push_str(&format!(
        "New-NetFirewallRule -DisplayName 'Nimbo tunnel' -Group '{KILL_SWITCH_GROUP}'          -Direction Outbound -Action Allow -InterfaceAlias '{TUN_INTERFACE_NAME}'          -ErrorAction SilentlyContinue | Out-Null; "
    ));
    // Само ядро ходит к серверу через физический адаптер.
    if let Ok(exe) = std::env::current_exe() {
        script.push_str(&format!(
            "New-NetFirewallRule -DisplayName 'Nimbo app' -Group '{KILL_SWITCH_GROUP}'              -Direction Outbound -Action Allow -Program '{}' -ErrorAction SilentlyContinue | Out-Null; ",
            exe.display()
        ));
    }
    {
        script.push_str(&format!(
            "New-NetFirewallRule -DisplayName 'Nimbo core' -Group '{KILL_SWITCH_GROUP}'              -Direction Outbound -Action Allow -Program '{}' -ErrorAction SilentlyContinue | Out-Null; ",
            xray_path.display().to_string().replace('\'', "''")
        ));
    }
    if !bypass_ips.is_empty() {
        let list = bypass_ips.join("','");
        script.push_str(&format!(
            "New-NetFirewallRule -DisplayName 'Nimbo server' -Group '{KILL_SWITCH_GROUP}'              -Direction Outbound -Action Allow -RemoteAddress '{list}' -ErrorAction SilentlyContinue | Out-Null; "
        ));
    }
    // Локальная сеть, DHCP и петля: без них теряются принтеры, роутер и сам
    // процесс получения адреса.
    script.push_str(&format!(
        "New-NetFirewallRule -DisplayName 'Nimbo local' -Group '{KILL_SWITCH_GROUP}'          -Direction Outbound -Action Allow          -RemoteAddress LocalSubnet,127.0.0.1,224.0.0.0/4 -ErrorAction SilentlyContinue | Out-Null;          New-NetFirewallRule -DisplayName 'Nimbo dhcp' -Group '{KILL_SWITCH_GROUP}'          -Direction Outbound -Action Allow -Protocol UDP -RemotePort 67,68          -ErrorAction SilentlyContinue | Out-Null; "
    ));
    script.push_str("Set-NetFirewallProfile -All -DefaultOutboundAction Block");

    if run_powershell(&script).is_err() {
        tracing::warn!("kill switch не включён: брандмауэр отклонил правила");
        let _ = run_powershell(&format!(
            "Remove-NetFirewallRule -Group '{KILL_SWITCH_GROUP}' -ErrorAction SilentlyContinue"
        ));
        return Vec::new();
    }
    previous
}

/// Снимает правила и возвращает политику, которая была до включения.
#[cfg(windows)]
fn clear_windows_kill_switch(previous: Option<Vec<(String, String)>>) {
    let restore = previous.unwrap_or_default();
    let mut script = format!(
        "Remove-NetFirewallRule -Group '{KILL_SWITCH_GROUP}' -ErrorAction SilentlyContinue; "
    );
    if restore.is_empty() {
        // Ничего не сохранили — значит и не включали; на всякий случай
        // возвращаем стандартное поведение Windows.
        script.push_str("Set-NetFirewallProfile -All -DefaultOutboundAction NotConfigured");
    } else {
        for (profile, action) in restore {
            script.push_str(&format!(
                "Set-NetFirewallProfile -Name '{profile}' -DefaultOutboundAction {action}; "
            ));
        }
    }
    let _ = run_powershell(&script);
}

/// Текущая политика исходящего трафика по профилям.
#[cfg(windows)]
fn read_firewall_policy() -> Vec<(String, String)> {
    let output = hidden_output_command("powershell")
        .arg("-NoProfile")
        .arg("-ExecutionPolicy")
        .arg("Bypass")
        .arg("-Command")
        .arg("Get-NetFirewallProfile -All | ForEach-Object { \"$($_.Name)=$($_.DefaultOutboundAction)\" }")
        .output();
    let Ok(output) = output else {
        return Vec::new();
    };
    String::from_utf8_lossy(&output.stdout)
        .lines()
        .filter_map(|line| line.trim().split_once('='))
        .map(|(name, action)| (name.to_string(), action.to_string()))
        .collect()
}

#[cfg(windows)]
fn run_powershell(script: &str) -> Result<(), String> {
    let status = hidden_command("powershell")
        .arg("-NoProfile")
        .arg("-ExecutionPolicy")
        .arg("Bypass")
        .arg("-Command")
        .arg(script)
        .status()
        .map_err(|e| format!("Не удалось вызвать PowerShell: {e}"))?;
    if status.success() {
        Ok(())
    } else {
        Err("PowerShell завершился с ошибкой.".into())
    }
}

#[cfg(not(windows))]
fn clear_windows_kill_switch(_previous: Option<Vec<(String, String)>>) {}

/// Снять правила Kill Switch вручную.
///
/// Если приложение упало при поднятом туннеле, правила фаервола остаются, и
/// интернета нет — а выключить их изнутри приложения было нечем: единственным
/// выходом оставалась консоль администратора.
pub async fn reset_kill_switch(state: &AppState) -> Result<(), String> {
    let _operation = CONNECTION_OPERATION.lock().await;
    #[cfg(windows)]
    if state.snapshot().pending_mihomo_kill_switch
        || nimbo_mihomo::helper::capabilities(&crate::mihomo_runtime::expected_sha_portable()).2
    {
        nimbo_mihomo::helper::reset_kill_switch().await?;
        state
            .mutate(|s| s.pending_mihomo_kill_switch = false)
            .map_err(|_| "STATE_WRITE_FAILED")?;
    }
    // Политика, которая была до включения, лежит в снимке незавершённого
    // туннеля — том самом, что остаётся после падения. По нему и возвращаем
    // исходное поведение брандмауэра, а не «как по умолчанию».
    let previous = state
        .snapshot()
        .pending_tun_snapshot
        .map(|snapshot| snapshot.firewall_policy)
        .filter(|policy| !policy.is_empty());
    if previous.is_some() {
        clear_windows_kill_switch(previous);
    }
    state
        .mutate(|value| {
            if let Some(snapshot) = value.pending_tun_snapshot.as_mut() {
                snapshot.firewall_policy.clear();
            }
        })
        .map_err(|error| error.to_string())?;
    Ok(())
}

/// Список модулей маршрутизации.
pub fn list_routing_modules(state: &AppState) -> Vec<nimbo_xray_config::RoutingModule> {
    state.snapshot().routing_modules
}

/// Validate an imported rule pack before adding it to the module library.
pub fn inspect_rule_pack(text: &str) -> Result<(String, usize), String> {
    if text.len() > 65536 {
        return Err("Максимальный размер модуля 64 КБ".into());
    }
    let parsed = nimbo_xray_config::parse_module(text);
    let name = parsed
        .name
        .filter(|n| {
            !n.trim().is_empty() && n.chars().count() <= 64 && !n.chars().any(char::is_control)
        })
        .ok_or("Укажите название в первой строке #!name=")?;
    if parsed.rules.is_empty() || parsed.skipped_lines > 0 || parsed.rules.len() > 512 {
        return Err("Нужен раздел [Rule] с 1–512 корректными правилами".into());
    }
    Ok((name, parsed.rules.len()))
}

/// Install as disabled. No imported rules are applied without a separate toggle.
pub fn install_rule_pack(state: &AppState, text: String) -> Result<(), String> {
    let (name, _) = inspect_rule_pack(&text)?;
    state.transaction(|s| {
        if s.routing_modules
            .iter()
            .any(|m| m.name.to_lowercase() == name.to_lowercase())
        {
            return Err("Модуль с таким именем уже установлен".into());
        }
        s.routing_modules.push(nimbo_xray_config::RoutingModule {
            id: format!("module-{}", uuid::Uuid::new_v4()),
            name,
            enabled: false,
            text,
        });
        Ok(())
    })
}

#[test]
fn inspect_rule_pack_enforces_import_limits() {
    let valid = "#!name=Test\n[Rule]\nDOMAIN,example.org,PROXY";
    assert_eq!(inspect_rule_pack(valid).unwrap(), ("Test".to_owned(), 1));
    for bad in [
        valid.replace("Test", " "),
        valid.replace("[Rule]", "[Wrong]"),
        format!("{valid}\nunsupported"),
        format!("{valid}\n#{}", "a".repeat(65536)),
        format!("{valid}{}", "\nDOMAIN,example.org,DIRECT".repeat(512)),
    ] {
        assert!(inspect_rule_pack(&bad).is_err());
    }
}

/// Создать или обновить модуль.
///
/// Имя берётся из заголовка `#!name=`, если он есть: человек правит текст, и
/// требовать отдельно менять название значит плодить расхождение.
pub fn save_routing_module(
    state: &AppState,
    id: String,
    name: String,
    text: String,
) -> Result<Vec<nimbo_xray_config::RoutingModule>, String> {
    let parsed = nimbo_xray_config::parse_module(&text);
    let resolved_name = parsed.name.unwrap_or(name);
    state
        .mutate(|s| {
            if let Some(existing) = s.routing_modules.iter_mut().find(|module| module.id == id) {
                existing.name = resolved_name.clone();
                existing.text = text.clone();
            } else {
                s.routing_modules.push(nimbo_xray_config::RoutingModule {
                    id: id.clone(),
                    name: resolved_name.clone(),
                    enabled: true,
                    text: text.clone(),
                });
            }
        })
        .map_err(|e| format!("Не удалось сохранить модуль: {e}"))?;
    Ok(state.snapshot().routing_modules)
}

/// Включить или выключить модуль.
pub fn toggle_routing_module(
    state: &AppState,
    id: String,
) -> Result<Vec<nimbo_xray_config::RoutingModule>, String> {
    state
        .mutate(|s| {
            if let Some(module) = s.routing_modules.iter_mut().find(|module| module.id == id) {
                module.enabled = !module.enabled;
            }
        })
        .map_err(|e| format!("Не удалось переключить модуль: {e}"))?;
    Ok(state.snapshot().routing_modules)
}

/// Удалить модуль.
pub fn delete_routing_module(
    state: &AppState,
    id: String,
) -> Result<Vec<nimbo_xray_config::RoutingModule>, String> {
    state
        .mutate(|s| s.routing_modules.retain(|module| module.id != id))
        .map_err(|e| format!("Не удалось удалить модуль: {e}"))?;
    Ok(state.snapshot().routing_modules)
}

/// Сохраняет измеренные пинги и активный сервер при обновлении подписки, если
/// параметры подключения узла не изменились (даже если панель поменяла имя/ID).
pub(crate) fn preserve_subscription_pings_on_refresh(
    state: &mut PersistedState,
    existing: Option<&Subscription>,
    updated: &Subscription,
    source: &str,
) -> bool {
    let mut active_was_in_servers = true;
    let Some(old_sub) = existing else {
        if let Some(active) = &state.active_server_id {
            active_was_in_servers = updated.servers.iter().any(|srv| &srv.id == active)
                || state.subscriptions.iter().any(|sub| {
                    sub.url != source && sub.servers.iter().any(|srv| &srv.id == active)
                });
        }
        return active_was_in_servers;
    };

    let mut old_by_id: HashMap<String, (String, u64)> = HashMap::new();
    let mut old_by_conn: HashMap<String, Vec<u64>> = HashMap::new();
    let mut old_conn_by_id: HashMap<String, String> = HashMap::new();
    for srv in &old_sub.servers {
        let conn = server_connection_key(srv);
        old_conn_by_id.insert(srv.id.clone(), conn.clone());
        if let Some(ms) = state.server_pings.get(&srv.id).copied() {
            old_by_id.insert(srv.id.clone(), (conn.clone(), ms));
            old_by_conn.entry(conn).or_default().push(ms);
        }
    }

    let mut new_conns: HashMap<String, String> = HashMap::with_capacity(updated.servers.len());
    let mut preserved: Vec<(String, u64)> = Vec::new();
    for srv in &updated.servers {
        let conn = server_connection_key(srv);
        if let Some((old_conn, ms)) = old_by_id.get(&srv.id) {
            if old_conn == &conn {
                preserved.push((srv.id.clone(), *ms));
            }
        } else if let Some(pings) = old_by_conn.get(&conn) {
            if let Some(&first) = pings.first() {
                if pings.iter().all(|&p| p == first) {
                    preserved.push((srv.id.clone(), first));
                }
            }
        }
        new_conns.insert(conn, srv.id.clone());
    }

    if let Some(active) = state.active_server_id.clone() {
        if updated.servers.iter().any(|srv| srv.id == active) {
            active_was_in_servers = true;
        } else if let Some(old_conn) = old_conn_by_id.get(&active) {
            if let Some(new_id) = new_conns.get(old_conn) {
                state.active_server_id = Some(new_id.clone());
                active_was_in_servers = true;
            } else {
                active_was_in_servers = state
                    .subscriptions
                    .iter()
                    .any(|sub| sub.url != source && sub.servers.iter().any(|srv| srv.id == active));
            }
        } else {
            active_was_in_servers = state
                .subscriptions
                .iter()
                .any(|sub| sub.url != source && sub.servers.iter().any(|srv| srv.id == active));
        }
    }

    let still_in_other: HashSet<String> = state
        .subscriptions
        .iter()
        .filter(|sub| sub.url != source)
        .flat_map(|sub| sub.servers.iter().map(|srv| srv.id.clone()))
        .collect();
    let new_ids: HashSet<&str> = updated.servers.iter().map(|srv| srv.id.as_str()).collect();
    for srv in &old_sub.servers {
        if !new_ids.contains(srv.id.as_str()) && !still_in_other.contains(&srv.id) {
            state.server_pings.remove(&srv.id);
        }
    }
    let preserved_ids: HashSet<&str> = preserved.iter().map(|(id, _)| id.as_str()).collect();
    for srv in &updated.servers {
        if old_by_id.contains_key(&srv.id) && !preserved_ids.contains(srv.id.as_str()) {
            state.server_pings.remove(&srv.id);
        }
    }
    for (id, ms) in preserved {
        state.server_pings.insert(id, ms);
    }

    active_was_in_servers
}

#[cfg(test)]
mod refresh_ping_preservation_tests {
    use super::*;
    use nimbo_subscription::{Protocol, StreamSettings, SubscriptionMeta, VlessConfig};

    fn vless_server(id: &str, name: &str, host: &str, port: u16) -> Server {
        Server {
            id: id.into(),
            name: name.into(),
            server_description: None,
            host_uuid: None,
            xray_json_template_uuid: None,
            protocol: Protocol::Vless(VlessConfig {
                address: host.into(),
                port,
                uuid: "00000000-0000-4000-8000-000000000001".into(),
                flow: None,
                encryption: "none".into(),
                stream: StreamSettings::default(),
            }),
        }
    }

    fn sub(url: &str, servers: Vec<Server>) -> Subscription {
        Subscription {
            url: url.into(),
            name: Some("Test".into()),
            parser_revision: 1,
            meta: SubscriptionMeta::default(),
            servers,
            info: None,
            fetched_at: 100,
        }
    }

    #[test]
    fn preserves_ping_and_active_server_on_rename() {
        let url = "https://example.com/sub";
        let old_srv = vless_server("old-id-1", "Germany #1", "de.example.com", 443);
        let removed_srv = vless_server("old-id-2", "France", "fr.example.com", 443);
        let old_sub = sub(url, vec![old_srv, removed_srv]);

        let mut state = PersistedState {
            subscriptions: vec![old_sub.clone()],
            active_server_id: Some("old-id-1".into()),
            ..Default::default()
        };
        state.server_pings.insert("old-id-1".into(), 48);
        state.server_pings.insert("old-id-2".into(), 92);

        let renamed_srv = vless_server("new-id-1", "Germany · Renamed", "de.example.com", 443);
        let updated_sub = sub(url, vec![renamed_srv]);

        let active_kept =
            preserve_subscription_pings_on_refresh(&mut state, Some(&old_sub), &updated_sub, url);
        assert!(active_kept);
        assert_eq!(state.active_server_id.as_deref(), Some("new-id-1"));
        assert_eq!(state.server_pings.get("new-id-1"), Some(&48));
        assert!(!state.server_pings.contains_key("old-id-1"));
        assert!(!state.server_pings.contains_key("old-id-2"));
    }

    #[test]
    fn drops_ping_when_port_or_connection_changes() {
        let url = "https://example.com/sub";
        let old_srv = vless_server("same-id", "Germany", "de.example.com", 443);
        let old_sub = sub(url, vec![old_srv]);
        let mut state = PersistedState {
            subscriptions: vec![old_sub.clone()],
            active_server_id: Some("same-id".into()),
            ..Default::default()
        };
        state.server_pings.insert("same-id".into(), 55);

        let changed_srv = vless_server("same-id", "Germany", "de.example.com", 8443);
        let updated_sub = sub(url, vec![changed_srv]);

        let active_kept =
            preserve_subscription_pings_on_refresh(&mut state, Some(&old_sub), &updated_sub, url);
        assert!(active_kept);
        assert!(!state.server_pings.contains_key("same-id"));
    }
}
