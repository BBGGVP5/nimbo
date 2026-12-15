use std::collections::HashMap;

use url::Url;

use crate::model::{Hysteria2Config, Protocol, Server};
use crate::parser::{fingerprint, url_decode, ParseError};

pub fn parse(input: &str) -> Result<Server, ParseError> {
    let (normalized_input, path_port_range) = normalize_port_hopping_url(input);
    let url = Url::parse(&normalized_input).map_err(|e| ParseError::InvalidUrl(e.to_string()))?;
    if url.scheme() != "hysteria2" && url.scheme() != "hy2" {
        return Err(ParseError::UnsupportedScheme(url.scheme().to_string()));
    }

    let host = url.host_str().ok_or(ParseError::MissingField("host"))?;
    let port = url.port_or_known_default().unwrap_or(443);
    let q: HashMap<String, String> = url.query_pairs().into_owned().collect();

    let password = query_param(&q, &["auth", "auth-str", "auth_str", "authstring", "password"])
        .or_else(|| {
            let mut auth = url_decode(url.username()).trim().to_string();
            if let Some(password) = url.password() {
                let password = url_decode(password);
                auth = if auth.is_empty() {
                    password
                } else {
                    format!("{auth}:{password}")
                };
            }
            (!auth.is_empty()).then_some(auth)
        })
        .ok_or(ParseError::MissingField("auth"))?;

    let finalmask_raw = query_param(&q, &["fm", "finalmask", "finalMask"]);
    let finalmask_parsed = finalmask_raw
        .as_deref()
        .and_then(|raw| serde_json::from_str::<serde_json::Value>(raw).ok());

    let fm_salamander = finalmask_parsed
        .as_ref()
        .and_then(extract_salamander_from_finalmask);
    let quic_params = finalmask_parsed.as_ref().and_then(|v| v.get("quicParams"));
    let udp_hop = quic_params.and_then(|q| q.get("udpHop"));

    let obfs = query_param(&q, &["obfs", "obfs-type", "obfstype"])
        .or_else(|| fm_salamander.as_ref().map(|(kind, _)| kind.clone()));
    let obfs_password = query_param(
        &q,
        &[
            "obfs-password",
            "obfs_password",
            "obfsPassword",
            "obfs-param",
            "obfs_param",
            "obfsParam",
            "salamander-password",
            "salamander_password",
        ],
    )
    .or_else(|| fm_salamander.and_then(|(_, pass)| pass));

    let ports = query_param(&q, &["mport", "ports", "porthopping", "port_hopping"])
        .or(path_port_range)
        .or_else(|| {
            udp_hop
                .and_then(|h| h.get("ports"))
                .and_then(|v| v.as_str())
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
        });
    let hop_interval = query_param(&q, &["hopInterval", "hop_interval", "hop-interval", "interval"])
        .or_else(|| {
            udp_hop
                .and_then(|h| h.get("interval"))
                .map(value_to_string)
                .flatten()
        });
    let up_mbps = query_param(&q, &["upmbps", "up", "upload"]).or_else(|| {
        quic_params
            .and_then(|q| q.get("brutalUp").or_else(|| q.get("up")))
            .and_then(value_to_string)
    });
    let down_mbps = query_param(&q, &["downmbps", "down", "download"]).or_else(|| {
        quic_params
            .and_then(|q| q.get("brutalDown").or_else(|| q.get("down")))
            .and_then(value_to_string)
    });
    let congestion = query_param(&q, &["congestion", "cc"]).or_else(|| {
        quic_params
            .and_then(|q| q.get("congestion"))
            .and_then(|v| v.as_str())
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
    });

    let cfg = Hysteria2Config {
        address: host.to_string(),
        port,
        password,
        sni: query_param(&q, &["sni", "peer", "servername", "server_name"]),
        alpn: query_param(&q, &["alpn"])
            .map(|value| {
                value
                    .split(',')
                    .map(|item| item.trim().to_string())
                    .filter(|item| !item.is_empty())
                    .collect()
            })
            .filter(|items: &Vec<String>| !items.is_empty()),
        insecure: query_param(&q, &["insecure", "allowInsecure", "allow_insecure"])
            .map(|value| matches!(value.as_str(), "1" | "true" | "TRUE" | "True" | "yes"))
            .unwrap_or(false),
        obfs,
        obfs_password,
        finalmask: finalmask_raw,
        ports,
        hop_interval,
        up_mbps,
        down_mbps,
        congestion,
    };

    let name = url
        .fragment()
        .map(url_decode)
        .unwrap_or_else(|| format!("hysteria2-{host}:{port}"));

    Ok(Server {
        id: fingerprint(input),
        name,
        server_description: query_param(
            &q,
            &[
                "serverDescription",
                "server_description",
                "server-description",
            ],
        ),
        host_uuid: query_param(&q, &["hostUuid", "host_uuid", "host-uuid"]),
        xray_json_template_uuid: query_param(
            &q,
            &[
                "xrayJsonTemplateUuid",
                "xray_json_template_uuid",
                "xray-json-template-uuid",
            ],
        ),
        protocol: Protocol::Hysteria2(cfg),
    })
}

fn query_param(q: &HashMap<String, String>, keys: &[&str]) -> Option<String> {
    q.iter().find_map(|(key, value)| {
        let normalized = normalize_key(key);
        let matches = keys
            .iter()
            .any(|wanted| normalize_key(wanted) == normalized);
        if matches {
            let trimmed = value.trim();
            (!trimmed.is_empty()).then(|| trimmed.to_string())
        } else {
            None
        }
    })
}

fn normalize_key(value: &str) -> String {
    value
        .chars()
        .filter(|ch| *ch != '-' && *ch != '_')
        .flat_map(char::to_lowercase)
        .collect()
}

fn normalize_port_hopping_url(input: &str) -> (String, Option<String>) {
    let trimmed = input.trim();
    let Some(scheme_end) = trimmed.find("://") else {
        return (trimmed.to_string(), None);
    };
    let after_scheme = &trimmed[scheme_end + 3..];
    let authority_end = after_scheme.find(['/', '?', '#']).unwrap_or(after_scheme.len());
    let authority = &after_scheme[..authority_end];
    let host_port = authority.rsplit_once('@').map(|(_, hp)| hp).unwrap_or(authority);
    let port_sep = if let Some(bracket_end) = host_port.find(']') {
        host_port[bracket_end..].find(':').map(|i| bracket_end + i)
    } else {
        host_port.rfind(':')
    };
    let Some(sep_idx) = port_sep else {
        return (trimmed.to_string(), None);
    };
    let port_part = &host_port[sep_idx + 1..];
    if !port_part.contains('-') && !port_part.contains(',') {
        return (trimmed.to_string(), None);
    }
    let Some(first_port) = port_part
        .split(['-', ','])
        .next()
        .map(str::trim)
        .filter(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_digit()))
    else {
        return (trimmed.to_string(), None);
    };
    let global_port_start = scheme_end + 3 + (authority.len() - host_port.len()) + sep_idx + 1;
    let global_port_end = scheme_end + 3 + authority_end;
    let mut normalized = String::with_capacity(trimmed.len());
    normalized.push_str(&trimmed[..global_port_start]);
    normalized.push_str(first_port);
    normalized.push_str(&trimmed[global_port_end..]);
    (normalized, Some(port_part.to_string()))
}

fn extract_salamander_from_finalmask(value: &serde_json::Value) -> Option<(String, Option<String>)> {
    let udp = value.get("udp")?.as_array()?;
    udp.iter().find_map(|entry| {
        let kind = entry.get("type")?.as_str()?;
        if kind.eq_ignore_ascii_case("salamander") {
            let pass = entry
                .get("settings")
                .and_then(|s| s.get("password"))
                .and_then(|p| p.as_str())
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty());
            Some(("salamander".to_string(), pass))
        } else {
            None
        }
    })
}

fn value_to_string(value: &serde_json::Value) -> Option<String> {
    if let Some(s) = value.as_str() {
        let trimmed = s.trim();
        (!trimmed.is_empty()).then(|| trimmed.to_string())
    } else if let Some(n) = value.as_u64() {
        Some(n.to_string())
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_hysteria2_uri() {
        let s =
            parse("hysteria2://secret@example.com:443?sni=cdn.example.com&alpn=h3&insecure=1#hy2")
                .unwrap();
        assert_eq!(s.name, "hy2");
        match s.protocol {
            Protocol::Hysteria2(h) => {
                assert_eq!(h.address, "example.com");
                assert_eq!(h.port, 443);
                assert_eq!(h.password, "secret");
                assert_eq!(h.sni.as_deref(), Some("cdn.example.com"));
                assert_eq!(h.alpn.as_deref(), Some(&["h3".to_string()][..]));
                assert!(h.insecure);
            }
            _ => panic!("wrong protocol"),
        }
    }

    #[test]
    fn parses_hysteria2_finalmask_and_port_hopping() {
        let fm = "%7B%22udp%22%3A%5B%7B%22type%22%3A%22salamander%22%2C%22settings%22%3A%7B%22password%22%3A%22sal-secret%22%7D%7D%5D%2C%22quicParams%22%3A%7B%22congestion%22%3A%22bbr%22%7D%7D";
        let s = parse(&format!(
            "hysteria2://auth-pass@ru.nebu.rest:20000-20500/?sni=ru.nebu.rest&fm={fm}#%F0%9F%87%B7%F0%9F%87%BA%20%D0%A0%D0%BE%D1%81%D1%81%D0%B8%D1%8F%20%C2%B7%20%D0%91%D0%B5%D0%B7%20%D1%80%D0%B5%D0%BA%D0%BB%D0%B0%D0%BC%D1%8B%20%C2%B7%20Hyst2"
        ))
        .unwrap();
        match s.protocol {
            Protocol::Hysteria2(h) => {
                assert_eq!(h.address, "ru.nebu.rest");
                assert_eq!(h.port, 20000);
                assert_eq!(h.ports.as_deref(), Some("20000-20500"));
                assert_eq!(h.obfs.as_deref(), Some("salamander"));
                assert_eq!(h.obfs_password.as_deref(), Some("sal-secret"));
                assert_eq!(h.congestion.as_deref(), Some("bbr"));
                assert!(h.finalmask.is_some());
            }
            _ => panic!("wrong protocol"),
        }
    }
}
