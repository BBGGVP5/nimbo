use std::collections::HashMap;
use url::Url;

use crate::model::{Network, Protocol, Security, Server, StreamSettings, VlessConfig};
use crate::parser::{fingerprint, url_decode, ParseError};

pub fn parse(input: &str) -> Result<Server, ParseError> {
    let url = Url::parse(input).map_err(|e| ParseError::InvalidUrl(e.to_string()))?;
    if url.scheme() != "vless" {
        return Err(ParseError::UnsupportedScheme(url.scheme().to_string()));
    }

    let uuid = url.username().to_string();
    if uuid.is_empty() {
        return Err(ParseError::MissingField("uuid"));
    }
    let host = url.host_str().ok_or(ParseError::MissingField("host"))?;
    let port = url
        .port_or_known_default()
        .ok_or(ParseError::MissingField("port"))?;

    let q: HashMap<String, String> = url.query_pairs().into_owned().collect();

    let stream = StreamSettings {
        network: query_param(&q, &["type", "network"])
            .as_deref()
            .and_then(Network::from_xray_str)
            .unwrap_or_default(),
        security: query_param(&q, &["security"])
            .as_deref()
            .and_then(Security::from_xray_str)
            .unwrap_or_default(),
        host: query_param(&q, &["host", "h"]),
        path: query_param(&q, &["path"]).map(|s| url_decode(&s)),
        sni: query_param(&q, &["sni", "servername", "server_name", "peer"]),
        fingerprint: query_param(&q, &["fp", "fingerprint"]),
        alpn: query_param(&q, &["alpn"]).map(|s| {
            s.split(',')
                .map(|x| x.trim().to_string())
                .filter(|x| !x.is_empty())
                .collect()
        }),
        public_key: query_param(&q, &["pbk", "publickey", "public_key"]),
        short_id: query_param(&q, &["sid", "shortid", "short_id"]),
        spider_x: query_param(&q, &["spx", "spiderx", "spider_x"]),
        mode: query_param(&q, &["mode"]),
        extra: query_param(&q, &["extra"]).map(|s| url_decode(&s)),
        header_type: query_param(&q, &["headerType", "header_type"]),
        service_name: query_param(&q, &["serviceName", "service_name", "servicename"])
            .map(|s| url_decode(&s)),
        authority: query_param(&q, &["authority"]),
        allow_insecure: query_param(&q, &["allowInsecure", "allow_insecure", "insecure"])
            .map(|v| matches!(v.as_str(), "1" | "true" | "TRUE" | "True" | "yes")),
    };

    let cfg = VlessConfig {
        address: host.to_string(),
        port,
        uuid: uuid.clone(),
        flow: query_param(&q, &["flow"]),
        encryption: query_param(&q, &["encryption"]).unwrap_or_else(|| "none".into()),
        stream,
    };

    let name = url
        .fragment()
        .map(url_decode)
        .unwrap_or_else(|| format!("vless-{host}:{port}"));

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
        protocol: Protocol::Vless(cfg),
    })
}

fn query_param(q: &HashMap<String, String>, keys: &[&str]) -> Option<String> {
    q.iter().find_map(|(key, value)| {
        let normalized = key
            .chars()
            .filter(|ch| *ch != '-' && *ch != '_')
            .flat_map(char::to_lowercase)
            .collect::<String>();
        let matches = keys.iter().any(|wanted| {
            wanted
                .chars()
                .filter(|ch| *ch != '-' && *ch != '_')
                .flat_map(char::to_lowercase)
                .collect::<String>()
                == normalized
        });
        if matches {
            let trimmed = value.trim();
            (!trimmed.is_empty()).then(|| trimmed.to_string())
        } else {
            None
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_basic_vless_tcp_tls() {
        let url = "vless://aaaaaaaa-bbbb-cccc-dddd-eeeeeeeeeeee@example.com:443?type=tcp&security=tls&sni=cdn.example.com#My-Server";
        let s = parse(url).unwrap();
        assert_eq!(s.name, "My-Server");
        match s.protocol {
            Protocol::Vless(v) => {
                assert_eq!(v.address, "example.com");
                assert_eq!(v.port, 443);
                assert_eq!(v.uuid, "aaaaaaaa-bbbb-cccc-dddd-eeeeeeeeeeee");
                assert_eq!(v.stream.network, Network::Tcp);
                assert_eq!(v.stream.security, Security::Tls);
                assert_eq!(v.stream.sni.as_deref(), Some("cdn.example.com"));
            }
            _ => panic!("wrong protocol"),
        }
    }

    #[test]
    fn parses_vless_reality_xhttp() {
        let url = "vless://aaaaaaaa-bbbb-cccc-dddd-eeeeeeeeeeee@1.2.3.4:443?type=xhttp&security=reality&pbk=KEYKEYKEY&fp=chrome&sni=microsoft.com&sid=1234&flow=xtls-rprx-vision&mode=auto#srv1";
        let s = parse(url).unwrap();
        match s.protocol {
            Protocol::Vless(v) => {
                assert_eq!(v.flow.as_deref(), Some("xtls-rprx-vision"));
                assert_eq!(v.stream.network, Network::Xhttp);
                assert_eq!(v.stream.security, Security::Reality);
                assert_eq!(v.stream.public_key.as_deref(), Some("KEYKEYKEY"));
                assert_eq!(v.stream.short_id.as_deref(), Some("1234"));
                assert_eq!(v.stream.fingerprint.as_deref(), Some("chrome"));
                assert_eq!(v.stream.mode.as_deref(), Some("auto"));
            }
            _ => panic!("wrong protocol"),
        }
    }

    #[test]
    fn parses_vless_ws() {
        let url = "vless://uuid-here@host.tld:8443?type=ws&security=tls&path=%2Fws-path&host=cdn.host.tld#ws-srv";
        let s = parse(url).unwrap();
        match s.protocol {
            Protocol::Vless(v) => {
                assert_eq!(v.stream.network, Network::Ws);
                assert_eq!(v.stream.path.as_deref(), Some("/ws-path"));
                assert_eq!(v.stream.host.as_deref(), Some("cdn.host.tld"));
            }
            _ => panic!("wrong protocol"),
        }
    }

    #[test]
    fn parses_custom_server_metadata() {
        let url = "vless://aaaaaaaa-bbbb-cccc-dddd-eeeeeeeeeeee@example.com:443?type=tcp&serverDescription=Custom%20desc&hostUuid=host-1&xrayJsonTemplateUuid=tpl-1#srv";
        let s = parse(url).unwrap();
        assert_eq!(s.server_description.as_deref(), Some("Custom desc"));
        assert_eq!(s.host_uuid.as_deref(), Some("host-1"));
        assert_eq!(s.xray_json_template_uuid.as_deref(), Some("tpl-1"));
    }

    #[test]
    fn rejects_non_vless() {
        let err = parse("vmess://foo").unwrap_err();
        assert!(matches!(
            err,
            ParseError::InvalidUrl(_) | ParseError::UnsupportedScheme(_)
        ));
    }
}
