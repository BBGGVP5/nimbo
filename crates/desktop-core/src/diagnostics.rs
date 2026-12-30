//! Per-server diagnostic processes. No active runtime, routing profile, TUN or
//! system-proxy state is used or changed here.
use crate::latency::{measure_http, PingRoute};
use nimbo_subscription::{Protocol, Server};
use serde_json::{json, Value};
use std::{
    future::Future,
    path::{Path, PathBuf},
    process::Stdio,
    time::Duration,
};
use tokio::{
    io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader},
    process::{Child, Command},
    sync::{OwnedSemaphorePermit, Semaphore},
};

const MAX_PROBES: usize = 6;
/// Every file a probe may create in its private directory.
const DIAGNOSTIC_FILES: [&str; 4] = [
    "xray.json",
    "naive.json",
    "trusttunnel.toml",
    "trusttunnel.log",
];
static SLOTS: std::sync::OnceLock<std::sync::Arc<Semaphore>> = std::sync::OnceLock::new();
fn slots() -> std::sync::Arc<Semaphore> {
    SLOTS
        .get_or_init(|| std::sync::Arc::new(Semaphore::new(MAX_PROBES)))
        .clone()
}

pub(crate) struct Binaries {
    pub xray: PathBuf,
    pub awg: Option<PathBuf>,
    pub naive: Option<PathBuf>,
    pub trusttunnel: Option<PathBuf>,
}

/// Holds the permit until children have been killed AND reaped, including when
/// the caller drops its future. Cleanup is event-driven, never a scheduler.
#[derive(Default)]
struct Resources {
    children: Vec<Child>,
    directory: Option<PathBuf>,
    permit: Option<OwnedSemaphorePermit>,
}

impl Resources {
    fn directory(&mut self, parent: &Path) -> Result<&Path, String> {
        let path = parent.join(format!("probe-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(parent).map_err(|_| "Cannot create diagnostic directory")?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::DirBuilderExt;
            std::fs::DirBuilder::new()
                .mode(0o700)
                .create(&path)
                .map_err(|_| "Cannot create private diagnostic directory")?;
        }
        #[cfg(not(unix))]
        std::fs::create_dir(&path).map_err(|_| "Cannot create diagnostic directory")?;
        self.directory = Some(path);
        Ok(self.directory.as_deref().unwrap())
    }

    fn write_config(&self, name: &str, value: &Value) -> Result<PathBuf, String> {
        use std::io::Write;
        let path = self
            .directory
            .as_ref()
            .ok_or("Missing diagnostic directory")?
            .join(name);
        let mut options = std::fs::OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let mut file = options
            .open(&path)
            .map_err(|_| "Cannot write private diagnostic config")?;
        file.write_all(&serde_json::to_vec(value).map_err(|_| "Invalid diagnostic config")?)
            .map_err(|_| "Cannot write diagnostic config")?;
        Ok(path)
    }

    fn spawn(&mut self, command: &mut Command) -> Result<usize, String> {
        command.stderr(Stdio::null());
        self.spawn_configured(command)
    }

    /// Like `spawn`, but keeps the caller's stdout/stderr redirection.
    fn spawn_configured(&mut self, command: &mut Command) -> Result<usize, String> {
        command.kill_on_drop(true);
        #[cfg(windows)]
        command.creation_flags(0x08000000);
        let child = command
            .spawn()
            .map_err(|_| "Cannot start diagnostic runtime")?;
        self.children.push(child);
        Ok(self.children.len() - 1)
    }

    fn alive(&mut self) -> bool {
        self.children
            .iter_mut()
            .all(|child| matches!(child.try_wait(), Ok(None)))
    }

    async fn cleanup(&mut self) {
        for child in &mut self.children {
            drop(child.stdin.take());
            let _ = child.start_kill();
        }
        for child in &mut self.children {
            let _ = child.wait().await;
        }
        self.children.clear();
        if let Some(path) = self.directory.take() {
            // Only these files are created by this owner. No recursive deletion
            // and no active runtime paths, shared logs, keys or route snapshots.
            for name in DIAGNOSTIC_FILES {
                let _ = std::fs::remove_file(path.join(name));
            }
            let _ = std::fs::remove_dir(path);
        }
        self.permit.take();
    }
}

// Separate owner with NON-recursive Drop: Tokio may drop a newly spawned
// cleanup future during runtime shutdown. Never spawn again from that Drop.
struct Cleanup {
    children: Vec<Child>,
    directory: Option<PathBuf>,
    _permit: Option<OwnedSemaphorePermit>,
}
impl Drop for Cleanup {
    fn drop(&mut self) {
        for child in &mut self.children {
            let _ = child.start_kill();
        }
        if let Some(path) = self.directory.take() {
            for name in DIAGNOSTIC_FILES {
                let _ = std::fs::remove_file(path.join(name));
            }
            let _ = std::fs::remove_dir(path);
        }
    }
}
impl Drop for Resources {
    fn drop(&mut self) {
        if self.children.is_empty() && self.directory.is_none() {
            return;
        }
        let mut pending = Cleanup {
            children: std::mem::take(&mut self.children),
            directory: self.directory.take(),
            _permit: self.permit.take(),
        };
        for child in &mut pending.children {
            let _ = child.start_kill();
        }
        if let Ok(handle) = tokio::runtime::Handle::try_current() {
            handle.spawn(async move {
                for child in &mut pending.children {
                    let _ = child.wait().await;
                }
                pending.children.clear();
                // Drop removes private files and releases the permit after reaping.
            });
        }
    }
}

pub(crate) fn isolated_config(
    server: &Server,
    template: Option<&Value>,
    probe_url: &str,
) -> Result<(PingRoute, Value), String> {
    let mut config = json!({
        "log": {"loglevel":"none"}, "inbounds": [],
        "outbounds": [{"tag":"unmatched-block", "protocol":"blackhole"}],
        "routing": {"domainStrategy":"AsIs", "rules":[]}
    });
    let route = PingRoute::prepare(server, &mut config)?;
    if let Some(template) = template {
        if template.get("outbounds").is_some() {
            config = crate::diagnostic_template::derive(server, template, &config, probe_url)?;
        } else {
            for key in ["dns", "policy", "transport"] {
                if let Some(value) = template.get(key) {
                    config[key] = value.clone();
                }
            }
        }
    }
    Ok((route, config))
}

// A loopback-only inbound, pinned to one STUN address and the same isolated
// outbound as our HTTP test. Never creates a general UDP forwarding endpoint.
pub(crate) async fn gaming_sample(
    server: Server,
    template: Option<Value>,
    binary: &Path,
    parent: &Path,
    target: std::net::SocketAddr,
) -> Result<crate::gaming::Sample, String> {
    let mut resources = Resources::default();
    let result =
        async {
            resources.permit = Some(slots().acquire_owned().await.map_err(|_| "Probe busy")?);
            resources.directory(parent)?;
            let (route, mut config) = isolated_config(
                &server,
                template.as_ref(),
                "https://stun.cloudflare.com:3478",
            )?;
            let tmp = std::net::UdpSocket::bind("127.0.0.1:0").map_err(|_| "UDP unavailable")?;
            let addr = tmp.local_addr().map_err(|_| "UDP bind failed")?;
            let tag = format!("game-{}", uuid::Uuid::new_v4());
            let http_tag = config["inbounds"][0]["tag"]
                .as_str()
                .ok_or("Probe unavailable")?
                .to_owned();
            let tags = config["routing"]["rules"][0]["inboundTag"]
                .as_array_mut()
                .ok_or("No private route")?;
            if !tags.iter().any(|t| t.as_str() == Some(&http_tag)) {
                return Err("Invalid route".into());
            }
            tags.push(json!(tag));
            config["inbounds"].as_array_mut().ok_or("Missing inbound")?.push(json!({
            "tag": tag, "listen": "127.0.0.1", "port": addr.port(), "protocol": "dokodemo-door",
            "settings": {
                "address": target.ip().to_string(), "port": target.port(),
                "network": "udp", "followRedirect": false
            }
        }));
            let path = resources.write_config("xray.json", &config)?;
            let mut cmd = Command::new(binary);
            cmd.args(["run", "-c"])
                .arg(path)
                .stdin(Stdio::null())
                .stdout(Stdio::null());
            drop(tmp);
            resources.spawn(&mut cmd)?;
            ready(&mut resources, route.port).await?;
            let measured = crate::gaming::sample(addr)
                .await
                .map_err(|_| "UDP unavailable")?;
            if !resources.alive() {
                return Err("Core stopped".into());
            }
            Ok(measured)
        }
        .await;
    resources.cleanup().await;
    result
}

pub(crate) fn isolated_batch_config(
    items: &[(Server, Option<Value>)],
) -> Result<(Vec<PingRoute>, Value), String> {
    let mut config = json!({
        "log": {"loglevel":"none"}, "inbounds": [],
        "outbounds": [{"tag":"unmatched-block", "protocol":"blackhole"}],
        "routing": {"domainStrategy":"AsIs", "rules":[]}
    });
    let mut routes = Vec::with_capacity(items.len());
    let mut listeners = Vec::with_capacity(items.len());
    for (server, template) in items {
        let listener = std::net::TcpListener::bind(("127.0.0.1", 0))
            .map_err(|_| "Cannot allocate Nimbo Ping route")?;
        let port = listener
            .local_addr()
            .map_err(|_| "Cannot read Nimbo Ping port")?
            .port();
        listeners.push(listener);
        let route = PingRoute::from_port(server.id.clone(), port);
        route.install(server, &mut config)?;
        if let Some(tpl) = template {
            for key in ["dns", "policy", "transport"] {
                if let Some(value) = tpl.get(key) {
                    if config.get(key).is_none() {
                        config[key] = value.clone();
                    }
                }
            }
        }
        routes.push(route);
    }
    drop(listeners);
    Ok((routes, config))
}

/// Measures a batch of direct Xray nodes (no sidecars or full outbound templates)
/// inside a single isolated `xray` process, reporting each result immediately as it completes.
pub(crate) async fn measure_batch(
    items: Vec<(Server, Option<Value>)>,
    binaries: &Binaries,
    parent: &Path,
    url: &str,
    timeout_ms: u32,
    valid: std::sync::Arc<dyn Fn() -> bool + Send + Sync>,
    on_result: &(dyn Fn(String, Result<u64, String>) + Send + Sync),
) -> Result<(), String> {
    if items.is_empty() {
        return Ok(());
    }
    let mut resources = Resources::default();
    let queue_deadline = tokio::time::sleep(Duration::from_millis(
        u64::from(timeout_ms).saturating_add(5_000),
    ));
    tokio::pin!(queue_deadline);
    let permit = loop {
        if !valid() {
            return Err("Ping cancelled or settings/server changed".into());
        }
        tokio::select! {
            biased;
            _ = &mut queue_deadline => return Err("timeout (batch diagnostic queue)".into()),
            acquired = slots().acquire_owned() => match acquired {
                Ok(permit) => break permit,
                Err(_) => return Err("Diagnostic queue closed".into()),
            },
            _ = tokio::time::sleep(Duration::from_millis(25)) => {}
        }
    };
    resources.permit = Some(permit);

    let batch_res: Result<(), String> = async {
        resources.directory(parent)?;
        let (routes, config) = isolated_batch_config(&items)?;
        let path = resources.write_config("xray.json", &config)?;
        let mut command = Command::new(&binaries.xray);
        command
            .args(["run", "-c"])
            .arg(path)
            .stdin(Stdio::null())
            .stdout(Stdio::null());
        resources.spawn(&mut command)?;
        if let Some(first_route) = routes.first() {
            tokio::time::timeout(
                Duration::from_millis(2500),
                ready(&mut resources, first_route.port),
            )
            .await
            .map_err(|_| "Batch diagnostic runtime startup timeout".to_string())??;
        }

        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
        let mut set = tokio::task::JoinSet::new();
        for route in routes {
            let tx = tx.clone();
            let valid = valid.clone();
            let url = url.to_string();
            let server_id = route.server_id.clone();
            set.spawn(async move {
                let deadline = tokio::time::sleep(Duration::from_millis(u64::from(timeout_ms)));
                tokio::pin!(deadline);
                let op = measure_http(&route, "nimbo", &url, timeout_ms);
                tokio::pin!(op);
                let res = loop {
                    if !valid() {
                        break Err("Ping cancelled or settings/server changed".into());
                    }
                    tokio::select! {
                        biased;
                        _ = &mut deadline => break Err("timeout".into()),
                        r = &mut op => break if valid() { r } else { Err("Ping cancelled or settings/server changed".into()) },
                        _ = tokio::time::sleep(Duration::from_millis(25)) => {},
                    }
                };
                let _ = tx.send((server_id, res));
            });
        }
        drop(tx);

        while let Some((server_id, res)) = rx.recv().await {
            on_result(server_id, res);
            if !valid() {
                set.abort_all();
                break;
            }
        }
        while set.join_next().await.is_some() {}
        Ok(())
    }
    .await;

    resources.cleanup().await;
    batch_res
}

/// The SOCKS port opens before the tunnel exists; wait for the client's own
/// CONNECTED state so the probe measures the endpoint, not a queued dial.
async fn trusttunnel_ready(resources: &mut Resources, log: &Path) -> Result<(), String> {
    use crate::trusttunnel_runtime::{link_state, LinkState};
    loop {
        let text = std::fs::read(log)
            .map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
            .unwrap_or_default();
        match link_state(&text) {
            LinkState::Connected => return Ok(()),
            LinkState::Failed(_) => {
                return Err("TrustTunnel endpoint rejected the connection".into())
            }
            LinkState::Connecting => {}
        }
        if !resources.alive() {
            return Err("Diagnostic runtime exited before readiness".into());
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}

async fn ready(resources: &mut Resources, port: u16) -> Result<(), String> {
    loop {
        if !resources.alive() {
            return Err("Diagnostic runtime exited before readiness".into());
        }
        if tokio::net::TcpStream::connect(("127.0.0.1", port))
            .await
            .is_ok()
        {
            return Ok(());
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
}

async fn prepare_sidecar(
    resources: &mut Resources,
    server: &mut Server,
    binaries: &Binaries,
) -> Result<(), String> {
    match &mut server.protocol {
        Protocol::Awg(config) => {
            *config = nimbo_subscription::parser::awg::parse_ini(&config.config)
                .map_err(|_| "Invalid AWG config")?;
            let mut command = Command::new(
                binaries
                    .awg
                    .as_ref()
                    .ok_or("Verified AWG runtime unavailable")?,
            );
            command.stdin(Stdio::piped()).stdout(Stdio::piped());
            let index = resources.spawn(&mut command)?;
            let username = uuid::Uuid::new_v4().simple().to_string();
            let password = uuid::Uuid::new_v4().simple().to_string();
            let request = json!({"config":config.config, "listen":"127.0.0.1:0", "username":username, "password":password});
            let child = &mut resources.children[index];
            let stdin = child.stdin.as_mut().ok_or("Missing AWG input")?;
            stdin
                .write_all(&serde_json::to_vec(&request).map_err(|_| "Invalid AWG request")?)
                .await
                .map_err(|_| "AWG input failed")?;
            stdin
                .write_all(b"\n")
                .await
                .map_err(|_| "AWG input failed")?;
            stdin.flush().await.map_err(|_| "AWG input failed")?;
            let stdout = child.stdout.as_mut().ok_or("Missing AWG readiness")?;
            let mut line = Vec::new();
            BufReader::new(stdout.take(1025))
                .read_until(b'\n', &mut line)
                .await
                .map_err(|_| "AWG readiness failed")?;
            let port = crate::awg_runtime::parse_ready(&line)?;
            // Authenticate this probe's SOCKS instance before using its route.
            let mut socket = tokio::net::TcpStream::connect(("127.0.0.1", port))
                .await
                .map_err(|_| "AWG SOCKS unavailable")?;
            socket
                .write_all(&[5, 1, 2])
                .await
                .map_err(|_| "AWG authentication failed")?;
            let mut reply = [0; 2];
            socket
                .read_exact(&mut reply)
                .await
                .map_err(|_| "AWG authentication failed")?;
            if reply != [5, 2] {
                return Err("AWG authentication required".into());
            }
            let mut auth = vec![1, username.len() as u8];
            auth.extend(username.as_bytes());
            auth.push(password.len() as u8);
            auth.extend(password.as_bytes());
            socket
                .write_all(&auth)
                .await
                .map_err(|_| "AWG authentication failed")?;
            socket
                .read_exact(&mut reply)
                .await
                .map_err(|_| "AWG authentication failed")?;
            if reply != [1, 0] {
                return Err("AWG authentication rejected".into());
            }
            config.local_socks = Some(nimbo_subscription::AwgLocalSocks {
                port,
                username,
                password,
            });
        }
        Protocol::Naive(config) => {
            let listener = std::net::TcpListener::bind(("127.0.0.1", 0))
                .map_err(|_| "Cannot allocate Naive diagnostic port")?;
            let port = listener
                .local_addr()
                .map_err(|_| "Cannot read Naive diagnostic port")?
                .port();
            let scheme = match config.transport {
                nimbo_subscription::NaiveTransport::Https => "https",
                nimbo_subscription::NaiveTransport::Quic => "quic",
            };
            let host = if config.address.contains(':') {
                format!("[{}]", config.address)
            } else {
                config.address.clone()
            };
            let mut proxy = url::Url::parse(&format!("{scheme}://{host}:{}", config.port))
                .map_err(|_| "Invalid Naive endpoint")?;
            proxy
                .set_username(&config.username)
                .map_err(|_| "Invalid Naive user")?;
            proxy
                .set_password(Some(&config.password))
                .map_err(|_| "Invalid Naive password")?;
            let path = resources.write_config(
                "naive.json",
                &json!({"listen":format!("socks://127.0.0.1:{port}"), "proxy":proxy.as_str()}),
            )?;
            let mut command = Command::new(
                binaries
                    .naive
                    .as_ref()
                    .ok_or("Verified Naive runtime unavailable")?,
            );
            command.arg(path).stdin(Stdio::null()).stdout(Stdio::null());
            drop(listener);
            resources.spawn(&mut command)?;
            ready(resources, port).await?;
            config.local_port = Some(port);
        }
        Protocol::TrustTunnel(config) => {
            let binary = binaries
                .trusttunnel
                .as_ref()
                .ok_or("Verified TrustTunnel runtime unavailable")?;
            let socks = crate::trusttunnel_runtime::new_local_socks()
                .map_err(|_| "Cannot allocate TrustTunnel diagnostic port")?;
            let directory = resources
                .directory
                .clone()
                .ok_or("Missing diagnostic directory")?;
            let config_path = directory.join("trusttunnel.toml");
            let log_path = directory.join("trusttunnel.log");
            crate::trusttunnel_runtime::write_private(
                &config_path,
                &crate::trusttunnel_runtime::render_config(config, &socks, None),
            )
            .map_err(|_| "Cannot write TrustTunnel diagnostic config")?;
            let log = std::fs::File::create(&log_path)
                .map_err(|_| "Cannot create TrustTunnel diagnostic log")?;
            let stderr = log
                .try_clone()
                .map_err(|_| "Cannot create TrustTunnel diagnostic log")?;
            let mut command =
                Command::from(crate::trusttunnel_runtime::command(binary, &config_path));
            command.stdout(log).stderr(stderr);
            resources.spawn_configured(&mut command)?;
            let result = trusttunnel_ready(resources, &log_path).await;
            let _ = std::fs::remove_file(&config_path);
            result?;
            config.local_socks = Some(socks);
        }
        _ => {}
    }
    Ok(())
}

async fn run(
    resources: &mut Resources,
    mut server: Server,
    binaries: Binaries,
    parent: &Path,
    url: &str,
    timeout_ms: u32,
    template: Option<Value>,
) -> Result<u64, String> {
    resources.directory(parent)?;
    prepare_sidecar(resources, &mut server, &binaries).await?;
    let (route, config) = isolated_config(&server, template.as_ref(), url)?;
    #[cfg(test)]
    let config = {
        let mut value = config;
        value["log"]["loglevel"] = "debug".into();
        value
    };
    let path = resources.write_config("xray.json", &config)?;
    let mut command = Command::new(&binaries.xray);
    command
        .args(["run", "-c"])
        .arg(path)
        .stdin(Stdio::null())
        .stdout(Stdio::null());
    #[cfg(test)]
    command.stdout(Stdio::inherit());
    resources.spawn(&mut command)?;
    ready(resources, route.port).await?;
    // A new leastPing instance initially routes to deny until its observer has
    // a healthy member. Retry the private route, not a participant or host route.
    // The measure() owner includes all attempts/sleeps in ONE total deadline
    // and drops this future immediately on cancellation before reaping children.
    let health_startup = config.get("observatory").is_some();
    loop {
        let result = measure_http(&route, "nimbo", url, timeout_ms).await;
        if !resources.alive() {
            return Err("Diagnostic runtime exited during measurement".into());
        }
        if !health_startup || result.is_ok() {
            return result;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
}

pub(crate) async fn measure(
    server: Server,
    resolve: impl Future<Output = Result<Binaries, String>>,
    parent: &Path,
    url: &str,
    timeout_ms: u32,
    valid: impl Fn() -> bool,
    template: Option<Value>,
) -> Result<u64, String> {
    let mut resources = Resources::default();
    let result = {
        let deadline = tokio::time::sleep(Duration::from_millis(u64::from(timeout_ms)));
        tokio::pin!(deadline);
        let permit = loop {
            if !valid() {
                return Err("Ping cancelled or settings/server changed".into());
            }
            tokio::select! {
                biased;
                _ = &mut deadline => return Err("timeout (queue, startup and request)".into()),
                acquired = slots().acquire_owned() => match acquired {
                    Ok(permit) => break permit,
                    Err(_) => return Err("Diagnostic queue closed".into()),
                },
                _ = tokio::time::sleep(Duration::from_millis(20)) => {},
            }
        };
        resources.permit = Some(permit);
        let operation = async {
            let binaries = resolve.await?;
            tokio::task::yield_now().await; // Recheck deadline after synchronous file verification.
            run(
                &mut resources,
                server,
                binaries,
                parent,
                url,
                timeout_ms,
                template,
            )
            .await
        };
        tokio::pin!(operation);
        loop {
            if !valid() {
                break Err("Ping cancelled or settings/server changed".into());
            }
            tokio::select! {
                biased;
                _ = &mut deadline => break Err("timeout (queue, startup and request)".into()),
                result = &mut operation => break if valid() { result } else { Err("Ping cancelled or settings/server changed".into()) },
                _ = tokio::time::sleep(Duration::from_millis(20)) => {},
            }
        }
    };
    resources.cleanup().await;
    result
}

/// Запускает одноразовый изолированный Xray-процесс и передаёт его HTTP-маршрут
/// замыканию `op`, гарантированно подчищая процесс и временные файлы по выходу.
pub(crate) async fn with_isolated_xray_proxy<T, F, Fut>(
    mut server: Server,
    binaries: Binaries,
    parent: &Path,
    template: Option<Value>,
    op: F,
) -> Result<T, String>
where
    F: FnOnce(PingRoute) -> Fut,
    Fut: Future<Output = Result<T, String>>,
{
    let mut resources = Resources::default();
    let result = {
        let permit = tokio::time::timeout(Duration::from_secs(6), slots().acquire_owned())
            .await
            .map_err(|_| "Очередь диагностики переполнена".to_string())?
            .map_err(|_| "Очередь диагностики закрыта".to_string())?;
        resources.permit = Some(permit);
        resources.directory(parent)?;
        prepare_sidecar(&mut resources, &mut server, &binaries).await?;
        let (route, config) = isolated_config(
            &server,
            template.as_ref(),
            "https://www.cloudflare.com/cdn-cgi/trace",
        )?;
        let path = resources.write_config("xray.json", &config)?;
        let mut command = Command::new(&binaries.xray);
        command
            .args(["run", "-c"])
            .arg(path)
            .stdin(Stdio::null())
            .stdout(Stdio::null());
        resources.spawn(&mut command)?;
        ready(&mut resources, route.port).await?;
        op(route).await
    };
    resources.cleanup().await;
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    fn server(id: &str, port: u16) -> Server {
        Server {
            id: id.into(),
            name: id.into(),
            server_description: None,
            host_uuid: None,
            xray_json_template_uuid: None,
            protocol: Protocol::Vless(nimbo_subscription::VlessConfig {
                address: "127.0.0.1".into(),
                port,
                uuid: "aaaaaaaa-bbbb-cccc-dddd-eeeeeeeeeeee".into(),
                flow: None,
                encryption: "none".into(),
                stream: Default::default(),
            }),
        }
    }

    #[test]
    fn isolated_configs_have_distinct_routes_and_no_direct_or_active_state() {
        let (a, ca) = isolated_config(&server("a", 23451), None, "https://probe.example").unwrap();
        let (b, cb) = isolated_config(&server("b", 23452), None, "https://probe.example").unwrap();
        assert!(a != b);
        for (config, port) in [(ca, 23451), (cb, 23452)] {
            assert_eq!(config["inbounds"].as_array().unwrap().len(), 1);
            let outs = config["outbounds"].as_array().unwrap();
            assert_eq!(outs.len(), 2);
            assert_eq!(outs[0]["protocol"], "blackhole");
            assert_eq!(outs[1]["protocol"], "vless");
            assert_eq!(outs[1]["settings"]["vnext"][0]["port"], port);
            assert_eq!(config["routing"]["rules"][0]["outboundTag"], outs[1]["tag"]);
            assert!(!config.to_string().contains("freedom"));
        }
    }

    #[test]
    fn isolated_config_preserves_tls_verification_and_server_identity() {
        let mut srv = server("tls", 443);
        if let Protocol::Vless(cfg) = &mut srv.protocol {
            cfg.stream.security = nimbo_subscription::Security::Tls;
            cfg.stream.sni = Some("vpn.example".into());
        }
        let (_, config) = isolated_config(&srv, None, "https://probe.example").unwrap();
        let stream = &config["outbounds"][1]["streamSettings"];
        assert_eq!(stream["security"], "tls");
        assert_eq!(stream["tlsSettings"]["serverName"], "vpn.example");
        assert!(stream["tlsSettings"].get("allowInsecure").is_none());
    }

    #[tokio::test]
    async fn cancelled_before_start_does_not_resolve_or_create_resources() {
        let parent =
            std::env::temp_dir().join(format!("nimbo-diagnostic-test-{}", uuid::Uuid::new_v4()));
        let resolve = async {
            panic!("must not resolve binaries");
            #[allow(unreachable_code)]
            Ok(Binaries {
                xray: PathBuf::new(),
                awg: None,
                naive: None,
                trusttunnel: None,
            })
        };
        assert!(measure(
            server("a", 1),
            resolve,
            &parent,
            "http://test.invalid",
            100,
            || false,
            None
        )
        .await
        .is_err());
        assert!(!parent.exists());
    }

    #[tokio::test]
    async fn total_deadline_includes_resolution_without_spawning() {
        let parent =
            std::env::temp_dir().join(format!("nimbo-diagnostic-test-{}", uuid::Uuid::new_v4()));
        let result = measure(
            server("a", 1),
            std::future::pending(),
            &parent,
            "http://test.invalid",
            30,
            || true,
            None,
        )
        .await;
        assert!(result.unwrap_err().contains("timeout"));
        assert!(!parent.exists());
    }
}

#[cfg(test)]
#[path = "diagnostics_tests.rs"]
mod integration;
