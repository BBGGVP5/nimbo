use serde::{Deserialize, Serialize};

use crate::userinfo::SubscriptionInfo;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Subscription {
    pub url: String,
    pub name: Option<String>,
    /// Revision of the parser that produced the persisted server list.
    /// Missing in legacy state, so serde intentionally defaults it to zero.
    #[serde(default)]
    pub parser_revision: u32,
    #[serde(default)]
    pub meta: SubscriptionMeta,
    pub servers: Vec<Server>,
    pub info: Option<SubscriptionInfo>,
    pub fetched_at: i64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SubscriptionMeta {
    /// Complete source-preserving companion; the normal source URL remains authoritative.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mihomo_profile_id: Option<String>,
    pub description: Option<String>,
    pub support_url: Option<String>,
    pub website_url: Option<String>,
    pub show_on_home: Option<bool>,
    pub update_interval_minutes: Option<u32>,
    #[serde(default)]
    pub app_proxy_rules: Vec<SubscriptionAppProxyRule>,
    /// Brand logo URL (or data: URI) from the `nimbo-logo` header.
    #[serde(default)]
    pub logo_url: Option<String>,
    /// Provider theme contract from the `nimbo-theme` header.
    #[serde(default)]
    pub theme: Option<SubscriptionTheme>,
    /// Provider-controlled TLS ClientHello fragmentation from `nimbo-tls-fragment`.
    #[serde(default)]
    pub tls_fragment: Option<TlsFragmentConfig>,
    /// Зеркала сабпейджа из заголовка `nimbo-mirrors`: клиент перебирает их,
    /// когда основной домен подписки недоступен.
    #[serde(default)]
    pub mirrors: Vec<String>,
    /// Ссылка, по которой подписка реально загрузилась в прошлый раз. Пусто —
    /// значит работал основной домен.
    #[serde(default)]
    pub active_url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct TlsFragmentConfig {
    pub enabled: bool,
    pub packets: String,
    pub length: String,
    pub interval: String,
}

/// Provider-supplied theme, parsed from the `<filter>,<accent>,<orb1>,<orb2>,<blur>`
/// header contract. All parts are optional so a partial header still applies.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct SubscriptionTheme {
    /// Color-derivation filter: fidelity | vibrant | monochrome | neutral | expressive.
    pub filter: Option<String>,
    /// Accent color, `#rrggbb`.
    pub accent: Option<String>,
    /// First background orb color, `#rrggbb`.
    pub orb1: Option<String>,
    /// Second background orb color, `#rrggbb`.
    pub orb2: Option<String>,
    /// Background blur intensity.
    pub blur: Option<u32>,
    /// Interface style from the `nimbo-style` header: `nebula` (Glass) or `material_you`.
    pub ui_style: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SubscriptionAppProxyRule {
    pub id: String,
    pub name: String,
    pub executable_path: String,
    pub mode: SubscriptionAppProxyMode,
    pub enabled: bool,
    pub source: Option<String>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum SubscriptionAppProxyMode {
    Direct,
    Proxy,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Server {
    pub id: String,
    pub name: String,
    #[serde(default, alias = "serverDescription", alias = "server-description")]
    pub server_description: Option<String>,
    #[serde(default, alias = "hostUuid", alias = "host-uuid")]
    pub host_uuid: Option<String>,
    #[serde(
        default,
        rename = "xrayJsonTemplateUuid",
        alias = "xray_json_template_uuid"
    )]
    pub xray_json_template_uuid: Option<String>,
    pub protocol: Protocol,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Protocol {
    Vless(VlessConfig),
    Vmess(VmessConfig),
    Trojan(TrojanConfig),
    Shadowsocks(ShadowsocksConfig),
    Hysteria2(Hysteria2Config),
    Naive(NaiveConfig),
    Awg(AwgConfig),
    #[serde(rename = "trusttunnel")]
    TrustTunnel(TrustTunnelConfig),
}

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum TrustTunnelUpstream {
    #[default]
    Http2,
    Http3,
}

/// TrustTunnel endpoint (`tt://?` deep link, AdGuard). The desktop runs the
/// official client as a loopback SOCKS sidecar, like NaiveProxy.
#[derive(Clone, Serialize, Deserialize)]
pub struct TrustTunnelConfig {
    /// Dial host of the first endpoint address (IP or domain).
    pub address: String,
    pub port: u16,
    /// Every endpoint address as `host:port`; the official client pings them all.
    #[serde(default)]
    pub addresses: Vec<String>,
    /// Name the endpoint certificate is issued for.
    pub hostname: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub custom_sni: Option<String>,
    #[serde(default = "default_true")]
    pub has_ipv6: bool,
    pub username: String,
    pub password: String,
    #[serde(default)]
    pub skip_verification: bool,
    /// PEM chain to verify the endpoint against instead of system CAs.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub certificate: Option<String>,
    #[serde(default)]
    pub upstream: TrustTunnelUpstream,
    #[serde(default)]
    pub anti_dpi: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub client_random_prefix: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub client_random_auth_key: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub dns_upstreams: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subscription_url: Option<String>,
    /// Runtime-only authenticated loopback SOCKS exposed by the TrustTunnel
    /// sidecar. Never accepted from or persisted into an imported profile.
    #[serde(skip)]
    pub local_socks: Option<AwgLocalSocks>,
}

impl TrustTunnelConfig {
    /// SNI sent in the ClientHello: `custom_sni` when set, else the hostname.
    pub fn tls_server_name(&self) -> &str {
        self.custom_sni
            .as_deref()
            .filter(|value| !value.trim().is_empty())
            .unwrap_or(&self.hostname)
    }
}

impl std::fmt::Debug for TrustTunnelConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TrustTunnelConfig")
            .field("address", &self.address)
            .field("port", &self.port)
            .field("hostname", &self.hostname)
            .field("upstream", &self.upstream)
            .finish_non_exhaustive()
    }
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum NaiveTransport {
    #[default]
    Https,
    Quic,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NaiveConfig {
    pub address: String,
    pub port: u16,
    pub username: String,
    pub password: String,
    #[serde(default)]
    pub transport: NaiveTransport,
    /// Runtime-only local SOCKS port exposed by the NaiveProxy sidecar.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub local_port: Option<u16>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VlessConfig {
    pub address: String,
    pub port: u16,
    pub uuid: String,
    pub flow: Option<String>,
    #[serde(default = "default_encryption")]
    pub encryption: String,
    pub stream: StreamSettings,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VmessConfig {
    pub address: String,
    pub port: u16,
    pub uuid: String,
    #[serde(default)]
    pub alter_id: u32,
    #[serde(default = "default_vmess_security")]
    pub security: String,
    pub stream: StreamSettings,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TrojanConfig {
    pub address: String,
    pub port: u16,
    pub password: String,
    pub stream: StreamSettings,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ShadowsocksConfig {
    pub address: String,
    pub port: u16,
    pub method: String,
    pub password: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Hysteria2Config {
    pub address: String,
    pub port: u16,
    pub password: String,
    pub sni: Option<String>,
    pub alpn: Option<Vec<String>>,
    pub insecure: bool,
    pub obfs: Option<String>,
    pub obfs_password: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub finalmask: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ports: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hop_interval: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub up_mbps: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub down_mbps: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub congestion: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct StreamSettings {
    pub network: Network,
    pub security: Security,
    pub host: Option<String>,
    pub path: Option<String>,
    pub sni: Option<String>,
    pub fingerprint: Option<String>,
    pub alpn: Option<Vec<String>>,
    pub public_key: Option<String>,
    pub short_id: Option<String>,
    pub spider_x: Option<String>,
    pub mode: Option<String>,
    pub extra: Option<String>,
    pub header_type: Option<String>,
    pub service_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub authority: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub allow_insecure: Option<bool>,
}

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Network {
    #[default]
    Tcp,
    Ws,
    Grpc,
    H2,
    Xhttp,
    HttpUpgrade,
    Quic,
    Kcp,
}

impl Network {
    pub fn from_xray_str(s: &str) -> Option<Self> {
        Some(match s.to_ascii_lowercase().as_str() {
            "tcp" | "raw" | "" => Network::Tcp,
            "ws" | "websocket" => Network::Ws,
            "grpc" => Network::Grpc,
            "h2" | "http" | "http/2" => Network::H2,
            "xhttp" | "splithttp" => Network::Xhttp,
            "httpupgrade" => Network::HttpUpgrade,
            "quic" => Network::Quic,
            "kcp" | "mkcp" => Network::Kcp,
            _ => return None,
        })
    }
}

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Security {
    #[default]
    None,
    Tls,
    Reality,
}

impl Security {
    pub fn from_xray_str(s: &str) -> Option<Self> {
        Some(match s.to_ascii_lowercase().as_str() {
            "" | "none" => Security::None,
            "tls" => Security::Tls,
            "reality" => Security::Reality,
            _ => return None,
        })
    }
}

fn default_encryption() -> String {
    "none".into()
}

fn default_vmess_security() -> String {
    "auto".into()
}

/// AWG 3.1 and standard WireGuard use the same userspace runtime.
#[derive(Clone, Serialize, Deserialize)]
pub struct AwgConfig {
    pub address: String,
    pub port: u16,
    pub config: String,
    /// Never accept or persist local credentials from an imported profile.
    #[serde(skip)]
    pub local_socks: Option<AwgLocalSocks>,
}

#[derive(Clone)]
pub struct AwgLocalSocks {
    pub port: u16,
    pub username: String,
    pub password: String,
}

impl std::fmt::Debug for AwgConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("AwgConfig { [redacted] }")
    }
}
