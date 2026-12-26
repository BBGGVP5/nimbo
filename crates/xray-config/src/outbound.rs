use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use nimbo_subscription::{
    AwgLocalSocks, Hysteria2Config, NaiveConfig, Protocol, Server, ShadowsocksConfig, TrojanConfig,
    VlessConfig, VmessConfig,
};

use crate::transport::build_stream_settings;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Outbound {
    pub tag: String,
    pub protocol: String,
    pub settings: Value,
    #[serde(skip_serializing_if = "Option::is_none", rename = "streamSettings")]
    pub stream_settings: Option<Value>,
}

pub fn server_to_outbound(server: &Server, tag: &str) -> Outbound {
    match &server.protocol {
        Protocol::Vless(cfg) => vless_outbound(tag, cfg),
        Protocol::Vmess(cfg) => vmess_outbound(tag, cfg),
        Protocol::Trojan(cfg) => trojan_outbound(tag, cfg),
        Protocol::Shadowsocks(cfg) => shadowsocks_outbound(tag, cfg),
        Protocol::Hysteria2(cfg) => hysteria2_outbound(tag, cfg),
        Protocol::Naive(cfg) => naive_outbound(tag, cfg),
        Protocol::Awg(cfg) => local_socks_outbound(tag, cfg.local_socks.as_ref()),
        // The official TrustTunnel client runs as a loopback SOCKS sidecar.
        // Without a prepared sidecar the outbound must not leak traffic.
        Protocol::TrustTunnel(cfg) => local_socks_outbound(tag, cfg.local_socks.as_ref()),
    }
}

fn local_socks_outbound(tag: &str, socks: Option<&AwgLocalSocks>) -> Outbound {
    match socks.filter(|s| s.port != 0 && !s.username.is_empty() && !s.password.is_empty()) {
        Some(socks) => Outbound {
            tag: tag.into(),
            protocol: "socks".into(),
            settings: json!({"servers": [{"address": "127.0.0.1", "port": socks.port,
                "users": [{"user": socks.username, "pass": socks.password}]}]}),
            stream_settings: None,
        },
        None => outbound_block(tag),
    }
}

fn naive_outbound(tag: &str, cfg: &NaiveConfig) -> Outbound {
    Outbound {
        tag: tag.into(),
        protocol: "socks".into(),
        settings: json!({
            "servers": [{
                "address": "127.0.0.1",
                "port": cfg.local_port.unwrap_or(10989)
            }]
        }),
        stream_settings: None,
    }
}

pub fn outbound_direct(tag: &str) -> Outbound {
    Outbound {
        tag: tag.into(),
        protocol: "freedom".into(),
        settings: json!({ "domainStrategy": "UseIP" }),
        stream_settings: None,
    }
}

pub fn outbound_block(tag: &str) -> Outbound {
    Outbound {
        tag: tag.into(),
        protocol: "blackhole".into(),
        settings: json!({ "response": { "type": "none" } }),
        stream_settings: None,
    }
}

fn vless_outbound(tag: &str, cfg: &VlessConfig) -> Outbound {
    let mut user = serde_json::Map::new();
    user.insert("id".into(), Value::String(cfg.uuid.clone()));
    user.insert("encryption".into(), Value::String(cfg.encryption.clone()));
    if let Some(flow) = &cfg.flow {
        if !flow.is_empty() {
            user.insert("flow".into(), Value::String(flow.clone()));
        }
    }

    let settings = json!({
        "vnext": [{
            "address": cfg.address,
            "port": cfg.port,
            "users": [Value::Object(user)]
        }]
    });

    Outbound {
        tag: tag.into(),
        protocol: "vless".into(),
        settings,
        stream_settings: Some(build_stream_settings(&cfg.stream)),
    }
}

fn vmess_outbound(tag: &str, cfg: &VmessConfig) -> Outbound {
    let user = json!({
        "id": cfg.uuid,
        "alterId": cfg.alter_id,
        "security": cfg.security,
    });
    let settings = json!({
        "vnext": [{
            "address": cfg.address,
            "port": cfg.port,
            "users": [user]
        }]
    });

    Outbound {
        tag: tag.into(),
        protocol: "vmess".into(),
        settings,
        stream_settings: Some(build_stream_settings(&cfg.stream)),
    }
}

fn trojan_outbound(tag: &str, cfg: &TrojanConfig) -> Outbound {
    let settings = json!({
        "servers": [{
            "address": cfg.address,
            "port": cfg.port,
            "password": cfg.password,
        }]
    });

    Outbound {
        tag: tag.into(),
        protocol: "trojan".into(),
        settings,
        stream_settings: Some(build_stream_settings(&cfg.stream)),
    }
}

fn shadowsocks_outbound(tag: &str, cfg: &ShadowsocksConfig) -> Outbound {
    let settings = json!({
        "servers": [{
            "address": cfg.address,
            "port": cfg.port,
            "method": cfg.method,
            "password": cfg.password,
        }]
    });

    Outbound {
        tag: tag.into(),
        protocol: "shadowsocks".into(),
        settings,
        stream_settings: None,
    }
}

fn hysteria2_outbound(tag: &str, cfg: &Hysteria2Config) -> Outbound {
    let settings = json!({
        "version": 2,
        "address": cfg.address,
        "port": cfg.port
    });

    let mut tls = serde_json::Map::new();
    if let Some(sni) = &cfg.sni {
        tls.insert("serverName".into(), Value::String(sni.clone()));
    }
    let alpn_values: Vec<Value> = match &cfg.alpn {
        Some(alpn) if !alpn.is_empty() => alpn.iter().cloned().map(Value::String).collect(),
        _ => vec![Value::String("h3".into())],
    };
    tls.insert("alpn".into(), Value::Array(alpn_values));
    if cfg.insecure {
        tls.insert("allowInsecure".into(), Value::Bool(true));
    }

    let mut hysteria = serde_json::Map::new();
    hysteria.insert("version".into(), Value::Number(2.into()));
    hysteria.insert("auth".into(), Value::String(cfg.password.clone()));

    let mut stream = serde_json::Map::new();
    stream.insert("network".into(), Value::String("hysteria".into()));
    stream.insert("security".into(), Value::String("tls".into()));
    stream.insert("hysteriaSettings".into(), Value::Object(hysteria));
    stream.insert("tlsSettings".into(), Value::Object(tls));

    if let Some(finalmask) = build_hysteria_finalmask(cfg) {
        stream.insert("finalmask".into(), finalmask);
    }

    Outbound {
        tag: tag.into(),
        protocol: "hysteria".into(),
        settings,
        stream_settings: Some(Value::Object(stream)),
    }
}

fn build_hysteria_finalmask(cfg: &Hysteria2Config) -> Option<Value> {
    let mut root = cfg
        .finalmask
        .as_deref()
        .and_then(|raw| serde_json::from_str::<serde_json::Map<String, Value>>(raw).ok())
        .unwrap_or_default();

    let has_udp = root
        .get("udp")
        .and_then(Value::as_array)
        .is_some_and(|arr| !arr.is_empty());
    if !has_udp {
        if let (Some(obfs), Some(pass)) = (&cfg.obfs, &cfg.obfs_password) {
            if obfs.eq_ignore_ascii_case("salamander") && !pass.trim().is_empty() {
                root.insert(
                    "udp".into(),
                    json!([{
                        "type": "salamander",
                        "settings": { "password": pass.trim() }
                    }]),
                );
            }
        }
    }

    let mut quic_params = root
        .get("quicParams")
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    if let Some(congestion) = cfg
        .congestion
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        quic_params
            .entry("congestion".to_string())
            .or_insert_with(|| Value::String(congestion.to_string()));
    }
    if let Some(up) = cfg
        .up_mbps
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        let normalized = if up.chars().all(|c| c.is_ascii_digit()) {
            format!("{up} mbps")
        } else {
            up.to_string()
        };
        quic_params
            .entry("brutalUp".to_string())
            .or_insert_with(|| Value::String(normalized));
    }
    if let Some(down) = cfg
        .down_mbps
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        let normalized = if down.chars().all(|c| c.is_ascii_digit()) {
            format!("{down} mbps")
        } else {
            down.to_string()
        };
        quic_params
            .entry("brutalDown".to_string())
            .or_insert_with(|| Value::String(normalized));
    }
    if let Some(ports) = cfg
        .ports
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        let interval = cfg
            .hop_interval
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("30");
        quic_params.entry("udpHop".to_string()).or_insert_with(|| {
            json!({
                "ports": ports,
                "interval": interval
            })
        });
    }
    if !quic_params.is_empty() {
        root.insert("quicParams".into(), Value::Object(quic_params));
    }

    (!root.is_empty()).then_some(Value::Object(root))
}
