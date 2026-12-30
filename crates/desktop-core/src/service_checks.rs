//! Declarative service-check plugins. Only the built-in endpoints can be queried.
use serde::{Deserialize, Serialize};
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Service {
    YouTube,
    Discord,
    Telegram,
}

impl Service {
    pub fn label(self) -> &'static str {
        match self {
            Self::YouTube => "YouTube",
            Self::Discord => "Discord",
            Self::Telegram => "Telegram",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Plugin {
    pub version: u8,
    pub name: String,
    pub services: Vec<Service>,
    pub rounds: u8,
    pub timeout_ms: u32,
}

impl Plugin {
    pub fn parse(json: &str) -> Result<Self, &'static str> {
        if json.len() > 4096 {
            return Err("Размер до 4 КБ");
        }
        let spec: Self = serde_json::from_str(json).map_err(|_| "Проверьте поля и формат JSON")?;
        spec.validate()?;
        Ok(spec)
    }
    fn validate(&self) -> Result<(), &'static str> {
        if self.version != 1 {
            return Err("Поддерживается версия 1");
        }
        if !(1..=3).contains(&self.rounds) || !(1000..=5000).contains(&self.timeout_ms) {
            return Err("Допустимо 1–3 пробы по 1000–5000 мс");
        }
        if self.name.trim().is_empty()
            || self.name != self.name.trim()
            || self.name.chars().count() > 36
            || self
                .name
                .chars()
                .any(|c| !c.is_alphanumeric() && !" .-_".contains(c))
        {
            return Err("Название до 36 символов без спецзнаков");
        }
        if self.services.is_empty()
            || self.services.len() > 2
            || self.services.contains(&Service::Telegram)
            || self.services.first() == self.services.get(1)
        {
            return Err("Укажите youtube, discord или оба сервиса без повторов");
        }
        Ok(())
    }
    pub fn presets() -> [Self; 3] {
        let make = |name: &str, rounds, timeout_ms| Self {
            version: 1,
            name: name.into(),
            services: vec![Service::YouTube, Service::Discord],
            rounds,
            timeout_ms,
        };
        [
            make("Баланс", 2, 3000),
            make("Быстро", 1, 2000),
            make("Стабильность", 3, 4500),
        ]
    }
}

#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Registry {
    pub plugins: Vec<Plugin>,
    pub selected: String,
}

impl Registry {
    pub fn active(&self) -> Plugin {
        self.all()
            .find(|p| p.name == self.selected)
            .unwrap_or_else(|| Plugin::presets()[0].clone())
    }
    pub fn all(&self) -> impl Iterator<Item = Plugin> + '_ {
        Plugin::presets().into_iter().chain(
            self.plugins
                .iter()
                .take(12)
                .filter(|p| p.validate().is_ok())
                .cloned(),
        )
    }
    pub fn install(&mut self, json: &str) -> Result<(), &'static str> {
        let p = Plugin::parse(json)?;
        if self.plugins.len() >= 12 {
            return Err("Можно установить до 12 плагинов");
        }
        if self
            .all()
            .any(|v| v.name.to_lowercase() == p.name.to_lowercase())
        {
            return Err("Название уже занято");
        }
        self.plugins.push(p);
        Ok(())
    }
}

#[derive(Debug, Clone)]
pub struct Measurement {
    pub service: Service,
    pub samples: Vec<Option<u32>>,
}
impl Measurement {
    pub fn successes(&self) -> usize {
        self.samples.iter().flatten().count()
    }
    pub fn median(&self) -> Option<u32> {
        let mut ok: Vec<u32> = self.samples.iter().flatten().copied().collect();
        if ok.is_empty() {
            return None;
        }
        ok.sort_unstable();
        Some((ok[(ok.len() - 1) / 2] + ok[ok.len() / 2]) / 2)
    }
}

#[derive(Debug, Clone)]
pub struct ResultRow {
    pub strategy: &'static str,
    pub checks: Vec<Measurement>,
    pub available: bool,
}
impl ResultRow {
    pub fn rank(&self) -> Option<(usize, u32)> {
        if !self.available || self.checks.is_empty() {
            return None;
        }
        let mut misses = 0;
        let mut latency = 0;
        for check in &self.checks {
            if check.successes() * 2 <= check.samples.len() {
                return None;
            }
            misses += check.samples.len() - check.successes();
            latency += check.median()?;
        }
        Some((misses, latency))
    }
}
#[derive(Debug, Default, Clone)]
pub struct Report {
    pub plugin: String,
    pub rows: Vec<ResultRow>,
    pub selected: Option<&'static str>,
    pub failed_restarts: Vec<&'static str>,
}

/// Manual checks follow the running standalone engine. Zapret intercepts direct
/// sockets, while standalone Xray only sees clients using its loopback proxy.
pub async fn check_current(plugin: &Plugin, state: &crate::state::AppState) -> ResultRow {
    use crate::dpi_bypass::{BypassEngine, standalone_status, strategy_by_id};
    let (running, _, telegram) = standalone_status(state);
    let engine = state.read(|s| strategy_by_id(&s.preferences.bypass_strategy).engine);
    let (label, port) = match (running, engine) {
        (false, _) => ("baseline", None),
        (true, BypassEngine::XrayFragment) => {
            ("xray", Some(nimbo_xray_config::ProxyPorts::default().http))
        }
        (true, _) => ("active", None),
    };
    check_via(plugin, telegram, label, port).await
}

async fn attempt(service: Service, timeout: Duration, http_port: Option<u16>) -> Option<u32> {
    let builder = reqwest::Client::builder()
        .no_proxy()
        .timeout(timeout)
        .redirect(reqwest::redirect::Policy::none());
    let builder = match http_port {
        Some(port) if service != Service::Telegram => {
            builder.proxy(reqwest::Proxy::https(format!("http://127.0.0.1:{port}")).ok()?)
        }
        _ => builder,
    };
    let (builder, url) = match service {
        Service::YouTube => (builder, "https://www.youtube.com/generate_204"),
        Service::Discord => (builder, "https://discord.com/api/v10/gateway"),
        Service::Telegram => (
            builder.proxy(
                reqwest::Proxy::https(format!(
                    "socks5h://127.0.0.1:{}",
                    crate::dpi_bypass::TELEGRAM_PROXY_PORT
                ))
                .ok()?,
            ),
            "https://web.telegram.org/",
        ),
    };
    let client = builder.build().ok()?;
    let start = Instant::now();
    let mut response = client.get(url).send().await.ok()?;
    let ok = match service {
        Service::YouTube => response.status() == reqwest::StatusCode::NO_CONTENT,
        Service::Discord => {
            if response.status() != reqwest::StatusCode::OK {
                return None;
            }
            let mut body = Vec::new();
            while let Some(bytes) = response.chunk().await.ok()? {
                if body.len() + bytes.len() > 4096 {
                    return None;
                }
                body.extend_from_slice(&bytes);
            }
            serde_json::from_slice::<serde_json::Value>(&body)
                .ok()?
                .get("url")?
                .as_str()?
                .starts_with("wss://")
        }
        Service::Telegram => response.status().is_success() || response.status().is_redirection(),
    };
    ok.then(|| start.elapsed().as_millis().max(1) as u32)
}

#[cfg(all(windows, target_arch = "x86_64"))]
pub(crate) async fn check(plugin: &Plugin, telegram: bool, strategy: &'static str) -> ResultRow {
    check_via(plugin, telegram, strategy, None).await
}

async fn check_via(
    plugin: &Plugin,
    telegram: bool,
    strategy: &'static str,
    http_port: Option<u16>,
) -> ResultRow {
    let mut checks = Vec::new();
    if plugin.validate().is_ok() {
        let mut tasks = tokio::task::JoinSet::new();
        for service in plugin
            .services
            .iter()
            .copied()
            .chain(telegram.then_some(Service::Telegram))
        {
            let timeout = Duration::from_millis(plugin.timeout_ms as u64);
            let rounds = plugin.rounds;
            tasks.spawn(async move {
                let mut samples = Vec::new();
                for _ in 0..rounds {
                    samples.push(attempt(service, timeout, http_port).await);
                }
                Measurement { service, samples }
            });
        }
        while let Some(result) = tasks.join_next().await {
            if let Ok(value) = result {
                checks.push(value)
            }
        }
        checks.sort_by_key(|check| check.service as u8);
    }
    let available =
        !checks.is_empty() && checks.len() == plugin.services.len() + usize::from(telegram);
    ResultRow {
        strategy,
        checks,
        available,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn row(a: &[Option<u32>], b: &[Option<u32>]) -> ResultRow {
        ResultRow {
            strategy: "test",
            available: true,
            checks: vec![
                Measurement {
                    service: Service::Discord,
                    samples: a.to_vec(),
                },
                Measurement {
                    service: Service::YouTube,
                    samples: b.to_vec(),
                },
            ],
        }
    }
    #[tokio::test]
    async fn manual_xray_probe_uses_loopback_and_rejects_bad_gateway() {
        use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
        let listener = tokio::net::TcpListener::bind(("127.0.0.1", 0))
            .await
            .unwrap();
        let port = listener.local_addr().unwrap().port();
        let server = tokio::spawn(async move {
            let (mut client, _) = listener.accept().await.unwrap();
            let mut reader = BufReader::new(&mut client);
            let mut line = String::new();
            reader.read_line(&mut line).await.unwrap();
            assert!(line.starts_with("CONNECT discord.com:443 "));
            client
                .write_all(b"HTTP/1.1 502 Bad Gateway\r\nContent-Length: 0\r\n\r\n")
                .await
                .unwrap();
        });
        let result = attempt(Service::Discord, Duration::from_secs(2), Some(port)).await;
        assert!(result.is_none());
        tokio::time::timeout(Duration::from_secs(3), server)
            .await
            .unwrap()
            .unwrap();
    }

    #[test]
    fn rejects_partial_or_unavailable_service() {
        assert_eq!(row(&[Some(20), None], &[Some(1), Some(2)]).rank(), None);
        assert_eq!(row(&[None], &[Some(33)]).rank(), None);
        let mut r = row(&[Some(12)], &[Some(21)]);
        r.available = false;
        assert_eq!(r.rank(), None);
    }
    #[test]
    fn ranks_stability_first_and_uses_median() {
        let ok = [Some(31), Some(1000), Some(32)];
        let best = row(&ok, &ok);
        assert_eq!(best.rank(), Some((0, 64)));
        let lossy = [Some(1), None, Some(3)];
        assert!(best.rank().unwrap() < row(&lossy, &lossy).rank().unwrap());
        assert!(row(&[Some(3)], &[Some(4)]).rank().unwrap() < best.rank().unwrap());
    }
    #[test]
    fn registry_limits_and_selection_survive_reload() {
        let mut r = Registry::default();
        let data =
            r#"{"version":1,"name":"Voice","services":["discord"],"rounds":3,"timeout_ms":1500}"#;
        for v in ["баланс", "Voice ", " Звук"] {
            assert!(r.install(&data.replace("Voice", v)).is_err());
        }
        for i in 0..12 {
            r.install(&data.replace("Voice", &format!("Set {i}")))
                .unwrap();
        }
        assert!(r.install(data).is_err());
        r.selected = "Set 10".into();
        let mut loaded: Registry =
            serde_json::from_str(&serde_json::to_string(&r).unwrap()).unwrap();
        assert_eq!(loaded.active().name, "Set 10");
        loaded.plugins.remove(10);
        assert_eq!(loaded.active(), Plugin::presets()[0]);
    }

    #[test]
    fn bounded_plugins_no_urls_or_code() {
        let mut r = Registry::default();
        let data =
            r#"{"version":1,"name":"Voice","services":["discord"],"rounds":3,"timeout_ms":1500}"#;
        assert!(r.install(data).is_ok());
        assert!(r.install(data).is_err());
        assert_eq!(r.active().name, "Баланс");
        r.selected = "Voice".to_owned();
        assert_eq!(r.active().rounds, 3);
        for invalid in [
            data.replace("discord", "https://example.com"),
            data.replace("discord", "telegram"),
            data.replace("1500", "60000"),
            data.replace("1500", "1500,\"exec\":true"),
            data.replace("discord", "discord\",\"discord"),
        ] {
            assert!(Plugin::parse(&invalid).is_err());
        }
    }
}
