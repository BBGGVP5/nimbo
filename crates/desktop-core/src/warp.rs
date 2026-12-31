//! Consumer WARP provisioning. Only public keys leave the device.
//! The registration token lives only until MASQUE enrollment completes.
use base64::{engine::general_purpose::STANDARD as B64, Engine};
use p256::{elliptic_curve::rand_core::OsRng, pkcs8::EncodePublicKey};
use serde_json::{json, Value};
use std::net::Ipv4Addr;
use std::time::Duration;

const REG: &str = "https://api.cloudflareclient.com/v0a4471/reg";
const INVALID: &str = "Cloudflare вернул неполные данные WARP";
const NETWORK: &str = "Не удалось связаться с Cloudflare WARP";
pub const TERMS: &str = "https://www.cloudflare.com/application/terms/";

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Transport {
    AmneziaWg,
    Masque,
}
impl Transport {
    pub fn label(self) -> &'static str {
        match self {
            Self::AmneziaWg => "AmneziaWG",
            Self::Masque => "MASQUE",
        }
    }
    pub fn name(self) -> String {
        format!("WARP · {}", self.label())
    }
}

async fn send(request: reqwest::RequestBuilder, payload: Value) -> Result<Value, String> {
    let mut res = request
        .header("CF-Client-Version", "a-6.35-4471")
        .header("Content-Type", "application/json; charset=UTF-8")
        .body(payload.to_string())
        .send()
        .await
        .map_err(|_| NETWORK)?;
    if !res.status().is_success() {
        return Err(format!("Cloudflare WARP · HTTP {}", res.status().as_u16()));
    }
    let mut data = Vec::new();
    while let Some(bytes) = res.chunk().await.map_err(|_| NETWORK)? {
        if data.len() + bytes.len() > 128 * 1024 {
            return Err(INVALID.into());
        }
        data.extend_from_slice(&bytes);
    }
    serde_json::from_slice(&data).map_err(|_| INVALID.into())
}

pub async fn create(transport: Transport, accepted: bool) -> Result<String, String> {
    if !accepted {
        return Err("Подтвердите условия WARP".into());
    }
    let client = reqwest::Client::builder()
        .user_agent("Nimbo")
        .https_only(true)
        .redirect(reqwest::redirect::Policy::none())
        .timeout(Duration::from_secs(18))
        .build()
        .map_err(|_| NETWORK)?;
    let wg = x25519_dalek::StaticSecret::random_from_rng(OsRng);
    let public = B64.encode(x25519_dalek::PublicKey::from(&wg).as_bytes());
    let account = send(
        client.post(REG),
        json!({
            "key":public,"key_type":"curve25519","tunnel_type":"wireguard",
            "model":"PC","locale":"en_US","os_version":"","fcm_token":"","install_id":"",
            "serial_number": &uuid::Uuid::new_v4().simple().to_string()[..16],
            "tos":chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis,true)
        }),
    )
    .await?;
    if transport == Transport::AmneziaWg {
        return profile(transport, &account, B64.encode(wg.to_bytes()));
    }
    let id = uuid::Uuid::parse_str(account["id"].as_str().ok_or(INVALID)?).map_err(|_| INVALID)?;
    let token = account["token"]
        .as_str()
        .filter(|s| !s.is_empty())
        .ok_or(INVALID)?;
    let secret = p256::SecretKey::random(&mut OsRng);
    let public = secret
        .public_key()
        .to_public_key_der()
        .map_err(|_| INVALID)?;
    let data = send(
        client.patch(format!("{REG}/{id}")).bearer_auth(token),
        json!({"key":B64.encode(public.as_bytes()),"key_type":"secp256r1","tunnel_type":"masque"}),
    )
    .await?;
    profile(
        transport,
        &data,
        B64.encode(secret.to_sec1_der().map_err(|_| INVALID)?.as_slice()),
    )
}

fn profile(transport: Transport, account: &Value, private: String) -> Result<String, String> {
    let conf = &account["config"];
    let peer = &conf["peers"][0];
    let ip = conf["interface"]["addresses"]["v4"]
        .as_str()
        .ok_or(INVALID)?
        .parse::<Ipv4Addr>()
        .map_err(|_| INVALID)?;
    let endpoint = peer["endpoint"]["v4"]
        .as_str()
        .ok_or(INVALID)?
        .split(':')
        .next()
        .ok_or(INVALID)?
        .parse::<Ipv4Addr>()
        .map_err(|_| INVALID)?;
    if endpoint.is_unspecified()
        || endpoint.is_loopback()
        || endpoint.is_private()
        || endpoint.is_link_local()
    {
        return Err(INVALID.into());
    }
    let key = peer["public_key"]
        .as_str()
        .ok_or(INVALID)?
        .replace("-----BEGIN PUBLIC KEY-----", "")
        .replace("-----END PUBLIC KEY-----", "")
        .replace(['\r', '\n', ' '], "");
    let bytes = B64.decode(&key).map_err(|_| INVALID)?;
    let wg = transport == Transport::AmneziaWg;
    let mut base = json!({"name":"","server":endpoint,"ip":ip,"private-key":private,
        "public-key":key,"udp":true,"mtu":1280});
    let ports: &[u16] = if wg {
        if bytes.len() != 32 {
            return Err(INVALID.into());
        }
        let reserved = B64
            .decode(conf["client_id"].as_str().ok_or(INVALID)?)
            .map_err(|_| INVALID)?;
        if reserved.len() != 3 {
            return Err(INVALID.into());
        }
        base["type"] = json!("wireguard");
        base["reserved"] = json!(reserved);
        base["amnezia-wg-option"] = json!({"jc":3,"jmin":40,"jmax":70});
        &[2408, 500, 4500]
    } else {
        use p256::pkcs8::DecodePublicKey;
        p256::PublicKey::from_public_key_der(&bytes).map_err(|_| INVALID)?;
        base["type"] = json!("masque");
        &[443, 500]
    };
    let mut names = vec![];
    let mut proxies = vec![];
    for port in ports {
        let name = format!("{} · UDP {}", transport.label(), port);
        base["name"] = json!(name);
        base["port"] = json!(port);
        names.push(name);
        proxies.push(base.clone());
    }
    Ok(
        json!({"dns":{"enable":true,"nameserver":["https://1.1.1.1/dns-query#WARP"]},
        "proxies":proxies,"proxy-groups":[{"name":"WARP","type":"select","proxies":names}],
        "rules":["MATCH,WARP"]})
        .to_string(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn both_profiles_pin_keys_and_never_embed_account_token() {
        let mut data = json!({"token":"never-save","config":{"client_id":"AQID","interface":{"addresses":{"v4":"172.16.0.2"}},
            "peers":[{"public_key":B64.encode([4u8;32]),"endpoint":{"v4":"162.159.192.1:0"}}]}});
        for t in [Transport::AmneziaWg, Transport::Masque] {
            let private = if t == Transport::Masque {
                let key = p256::SecretKey::random(&mut OsRng);
                data["config"]["peers"][0]["public_key"] =
                    json!(B64.encode(key.public_key().to_public_key_der().unwrap().as_bytes()));
                B64.encode(key.to_sec1_der().unwrap().as_slice())
            } else {
                B64.encode([1u8; 32])
            };
            let text = profile(t, &data, private).unwrap();
            assert!(!text.contains("never-save") && !text.contains("skip-cert-verify"));
            assert!(nimbo_mihomo::looks_like_mihomo(&text));
            // Exercise the packaged parser when available. No account or network is needed.
            if let Some(bin) = std::env::var_os("NIMBO_TEST_MIHOMO") {
                use std::io::Write;
                use std::process::{Command, Stdio};
                for op in ["inspect", "validate-tun"] {
                    let mut proc = Command::new(&bin)
                        .arg(op)
                        .stdin(Stdio::piped())
                        .stdout(Stdio::piped())
                        .spawn()
                        .unwrap();
                    proc.stdin
                        .take()
                        .unwrap()
                        .write_all(text.as_bytes())
                        .unwrap();
                    let out = proc.wait_with_output().unwrap();
                    let result: Value = serde_json::from_slice(&out.stdout).unwrap();
                    if op == "inspect" {
                        assert_eq!(result["data"]["strictIssues"], json!([]), "Mihomo proxy admission");
                    }
                    assert!(
                        out.status.success() && result["success"] == true,
                        "{t:?} {op} failed: {:?}",
                        result["error"]
                    );
                }
            }
            let parsed: Value = serde_json::from_str(&text).unwrap();
            let nodes = parsed["proxies"].as_array().unwrap();
            assert_eq!(nodes.len(), if t == Transport::Masque { 2 } else { 3 });
            for (i, node) in nodes.iter().enumerate() {
                assert_eq!(parsed["proxy-groups"][0]["proxies"][i], node["name"]);
            }
        }
        assert!(profile(Transport::AmneziaWg, &json!({}), "".into()).is_err());
    }
    #[tokio::test]
    async fn no_registration_without_consent() {
        assert!(create(Transport::Masque, false).await.is_err());
    }
}
