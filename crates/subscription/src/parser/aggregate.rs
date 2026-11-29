use crate::model::Server;
use crate::parser::{
    awg, b64_decode_str, hysteria2, naive, shadowsocks, trojan, trusttunnel, vless, vmess,
    xray_json, ParseError,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Base64Aggregate,
    AwgIni,
    PlainList,
    XrayJson,
    TrustTunnelJson,
    SingboxJson,
    ClashYaml,
    Unknown,
}

pub fn detect_format(body: &str) -> Format {
    let trimmed = body.trim();
    if awg::looks_like_ini(trimmed) {
        return Format::AwgIni;
    }
    if trimmed.is_empty() {
        return Format::Unknown;
    }

    if trimmed.starts_with('{') || trimmed.starts_with('[') {
        if let Ok(value) = serde_json::from_str::<serde_json::Value>(trimmed) {
            let probe = match &value {
                serde_json::Value::Array(items) => items.first(),
                serde_json::Value::Object(_) => Some(&value),
                _ => None,
            };
            if trusttunnel::looks_like_subscription_json(&value) {
                return Format::TrustTunnelJson;
            }
            if let Some(node) = probe {
                if node.get("outbounds").is_some() {
                    if has_singbox_marker(node) {
                        return Format::SingboxJson;
                    }
                    return Format::XrayJson;
                }
            }
        }
    }

    if trimmed
        .lines()
        .map(str::trim)
        .any(|l| !l.is_empty() && looks_like_proxy_url(l))
    {
        return Format::PlainList;
    }

    if trimmed.starts_with("proxies:") || trimmed.contains("\nproxies:") {
        return Format::ClashYaml;
    }

    if let Ok(decoded) = b64_decode_str(trimmed) {
        if decoded
            .lines()
            .any(|l| !l.is_empty() && looks_like_proxy_url(l.trim()))
        {
            return Format::Base64Aggregate;
        }
    }

    Format::Unknown
}

pub fn parse_aggregate(body: &str) -> Result<Vec<Server>, ParseError> {
    let trimmed = body.trim();
    // Base64 aggregates are the most common panel payload. Decoding once here
    // avoids `detect_format` decoding the same bytes and then decoding again in
    // the match arm below.
    if let Some(decoded) = decode_base64_aggregate(trimmed) {
        return parse_plain_list(&decoded);
    }
    match detect_format(trimmed) {
        Format::AwgIni => awg::parse(body).map(|server| vec![server]),
        Format::Base64Aggregate => {
            let decoded = b64_decode_str(body.trim())?;
            parse_plain_list(&decoded)
        }
        Format::PlainList => parse_plain_list(body),
        Format::XrayJson => xray_json::parse(body),
        Format::TrustTunnelJson => trusttunnel::parse_subscription_json(body).map(|s| vec![s]),
        Format::SingboxJson | Format::ClashYaml => Err(ParseError::InvalidUrl(
            "sing-box/clash subscription formats not yet supported".into(),
        )),
        Format::Unknown => Err(ParseError::Empty),
    }
}

/// Returns the decoded body only when it is a base64 aggregate. The guards are
/// the same cheap checks `detect_format` performs before its base64 probe, so a
/// payload that is not base64 never reaches the decoder here.
fn decode_base64_aggregate(trimmed: &str) -> Option<String> {
    if trimmed.is_empty()
        || trimmed.contains("://")
        || trimmed.starts_with('{')
        || trimmed.starts_with('[')
        || trimmed.starts_with("proxies:")
        || trimmed.contains("\nproxies:")
        || awg::looks_like_ini(trimmed)
    {
        return None;
    }
    let decoded = b64_decode_str(trimmed).ok()?;
    let looks_like_list = decoded
        .lines()
        .map(str::trim)
        .any(|line| !line.is_empty() && looks_like_proxy_url(line));
    looks_like_list.then_some(decoded)
}

fn parse_plain_list(text: &str) -> Result<Vec<Server>, ParseError> {
    let mut out = Vec::new();
    let mut last_err: Option<ParseError> = None;

    for raw_line in text.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        match parse_single(line) {
            Ok(server) => out.push(server),
            Err(e) => {
                tracing::debug!("skipping unparseable subscription entry");
                last_err = Some(e);
            }
        }
    }

    if out.is_empty() {
        return Err(last_err.unwrap_or(ParseError::Empty));
    }
    Ok(out)
}

pub fn parse_single(line: &str) -> Result<Server, ParseError> {
    let line = line.trim();
    if awg::is_uri(line) || awg::looks_like_ini(line) {
        return awg::parse(line);
    }
    if line.starts_with("vless://") {
        vless::parse(line)
    } else if line.starts_with("vmess://") {
        vmess::parse(line)
    } else if line.starts_with("trojan://") {
        trojan::parse(line)
    } else if line.starts_with("ss://") {
        shadowsocks::parse(line)
    } else if line.starts_with("hysteria2://") || line.starts_with("hy2://") {
        hysteria2::parse(line)
    } else if line.starts_with("naive://")
        || line.starts_with("naive+https://")
        || line.starts_with("naive+quic://")
    {
        naive::parse(line)
    } else if trusttunnel::is_uri(line) {
        trusttunnel::parse(line)
    } else {
        Err(ParseError::UnsupportedScheme(
            line.split("://").next().unwrap_or("").to_string(),
        ))
    }
}

fn looks_like_proxy_url(line: &str) -> bool {
    awg::is_uri(line)
        || line.starts_with("vless://")
        || line.starts_with("vmess://")
        || line.starts_with("trojan://")
        || line.starts_with("ss://")
        || line.starts_with("hysteria2://")
        || line.starts_with("hy2://")
        || line.starts_with("naive://")
        || line.starts_with("naive+https://")
        || line.starts_with("naive+quic://")
        || line.starts_with("tuic://")
        || trusttunnel::is_uri(line)
}

fn has_singbox_marker(v: &serde_json::Value) -> bool {
    let Some(outs) = v.get("outbounds").and_then(|x| x.as_array()) else {
        return false;
    };
    for o in outs {
        if matches!(
            o.get("type").and_then(|x| x.as_str()),
            Some(
                "vless"
                    | "vmess"
                    | "trojan"
                    | "shadowsocks"
                    | "hysteria2"
                    | "tuic"
                    | "selector"
                    | "urltest"
                    | "direct"
                    | "block"
                    | "dns"
            )
        ) {
            return true;
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use base64::Engine;

    const VLESS_LINE: &str =
        "vless://aaaaaaaa-bbbb-cccc-dddd-eeeeeeeeeeee@ex.com:443?type=tcp&security=tls#srv";
    const TROJAN_LINE: &str = "trojan://pwd@h.tld:443?security=tls&sni=h.tld#trojan-srv";
    const SS_LINE: &str = "ss://aes-256-gcm:p@h.tld:8388#ss-srv";
    const HY2_LINE: &str = "hysteria2://secret@hy.tld:443?sni=cdn.hy.tld#hy2-srv";
    const NAIVE_LINE: &str = "naive+https://user:secret@naive.tld:443#naive-srv";
    // hostname=tt.tld, addresses=tt.tld:443, username=u, password=p
    const TT_LINE: &str = "tt://?AQZ0dC50bGQCCnR0LnRsZDo0NDMFAXUGAXA";

    #[test]
    fn detects_plain_list() {
        let body = format!("{VLESS_LINE}\n{TROJAN_LINE}\n");
        assert_eq!(detect_format(&body), Format::PlainList);
    }

    #[test]
    fn detects_base64_aggregate() {
        let body = format!("{VLESS_LINE}\n{TROJAN_LINE}\n{SS_LINE}\n");
        let encoded = base64::engine::general_purpose::STANDARD.encode(&body);
        assert_eq!(detect_format(&encoded), Format::Base64Aggregate);
    }

    #[test]
    fn detects_xray_json() {
        let body = r#"{"outbounds":[{"protocol":"vless","tag":"a"}]}"#;
        assert_eq!(detect_format(body), Format::XrayJson);
    }

    #[test]
    fn detects_singbox_json() {
        let body = r#"{"outbounds":[{"type":"vless","tag":"a"}]}"#;
        assert_eq!(detect_format(body), Format::SingboxJson);
    }

    #[test]
    fn parses_plain_list_aggregate() {
        let body = format!("{VLESS_LINE}\n{TROJAN_LINE}\n{SS_LINE}\n{HY2_LINE}\n{NAIVE_LINE}\n");
        let servers = parse_aggregate(&body).unwrap();
        assert_eq!(servers.len(), 5);
    }

    #[test]
    fn parses_base64_aggregate() {
        let body = format!("{VLESS_LINE}\n{TROJAN_LINE}\n{SS_LINE}");
        let encoded = base64::engine::general_purpose::STANDARD.encode(&body);
        let servers = parse_aggregate(&encoded).unwrap();
        assert_eq!(servers.len(), 3);
    }

    #[test]
    fn skips_unparseable_lines_but_keeps_good_ones() {
        let body = format!("# comment\n\n{VLESS_LINE}\nnot-a-url\n{TROJAN_LINE}\n");
        let servers = parse_aggregate(&body).unwrap();
        assert_eq!(servers.len(), 2);
    }

    #[test]
    fn detects_base64_trusttunnel_list_and_endpoint_json() {
        let encoded = base64::engine::general_purpose::STANDARD.encode(format!(
            "{TT_LINE}
"
        ));
        assert_eq!(detect_format(&encoded), Format::Base64Aggregate);
        assert_eq!(parse_aggregate(&encoded).unwrap().len(), 1);
        let json = r#"{"hostname":"h","address":"h:443","username":"u","password":"p","upstream_protocol":"http2"}"#;
        assert_eq!(detect_format(json), Format::TrustTunnelJson);
        assert_eq!(parse_aggregate(json).unwrap().len(), 1);
    }

    #[test]
    fn empty_returns_error() {
        let err = parse_aggregate("").unwrap_err();
        assert!(matches!(err, ParseError::Empty));
    }
}
