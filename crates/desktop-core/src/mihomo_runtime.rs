//! Desktop ownership adapter for the shared native wire API.
//! Linux TUN is delegated to a pinned root broker; no GUI elevation or Xray conversion.
use crate::commands::{CONNECTION_INTENT, CONNECTION_OPERATION};
#[allow(unused_imports)]
use crate::platform::{AppHandle, Manager, State};
use crate::state::{AppState, ConnectionMode, PersistedState};
use nimbo_mihomo::{
    process::Session,
    wire::{Snapshot, VerifiedBinary},
    CoreKind, FullProfile, ProfileKind, ProfileSummary,
};
use serde::Serialize;
use serde_json::Value;
use std::{path::Path, sync::atomic::Ordering};

/// Resource folder for this build. The Tauri build script injects it, but the
/// shared core is also compiled standalone; fall back to the running target.
fn platform() -> &'static str {
    if let Some(value) = option_env!("NIMBO_MIHOMO_PLATFORM") {
        if !value.is_empty() {
            return value;
        }
    }
    match (std::env::consts::OS, std::env::consts::ARCH) {
        ("windows", "x86_64") => "windows-x64",
        ("windows", "x86") => "windows-x86",
        ("windows", "aarch64") => "windows-arm64",
        ("linux", "x86_64") => "linux-x64",
        ("linux", "aarch64") => "linux-arm64",
        _ => "",
    }
}

fn manifest_sha(path: &Path) -> Option<String> {
    let text = std::fs::read_to_string(path).ok()?;
    let value: Value = serde_json::from_str(&text).ok()?;
    value
        .get("sha256")?
        .as_str()
        .filter(|sha| sha.len() == 64)
        .map(str::to_owned)
}

/// Pinned core digest: build-time env first, then the staged manifest.
fn expected_sha(app: &AppHandle) -> String {
    let mut roots = Vec::new();
    if let Ok(root) = app.path().resource_dir() {
        roots.push(root.join("resources"));
        roots.push(root);
    }
    expected_sha_in(&roots)
}

/// Same digest lookup without an `AppHandle` (used by standalone commands).
#[cfg(any(windows, test))]
pub(crate) fn expected_sha_portable() -> String {
    expected_sha_in(&[])
}

fn expected_sha_in(extra_roots: &[std::path::PathBuf]) -> String {
    if let Some(value) = option_env!("NIMBO_MIHOMO_SHA256") {
        if value.len() == 64 {
            return value.to_owned();
        }
    }
    let platform = platform();
    if platform.is_empty() {
        return String::new();
    }
    let mut roots = extra_roots.to_vec();
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            roots.push(dir.join("resources"));
        }
    }
    #[cfg(debug_assertions)]
    roots.push(crate::resources::dir());
    roots
        .into_iter()
        .find_map(|root| {
            manifest_sha(
                &root
                    .join("mihomo")
                    .join(platform)
                    .join("build-manifest.json"),
            )
        })
        .unwrap_or_default()
}

fn binary(app: &AppHandle) -> Result<VerifiedBinary, String> {
    let expected = expected_sha(app);
    if expected.is_empty() {
        return Err("CORE_UNAVAILABLE".into());
    }
    let platform = platform();
    let name = if cfg!(windows) {
        "nimbo-mihomo.exe"
    } else {
        "nimbo-mihomo"
    };
    let relative = Path::new("mihomo").join(platform).join(name);
    let mut paths = Vec::new();
    if let Ok(root) = app.path().resource_dir() {
        paths.push(root.join("resources").join(&relative));
        paths.push(root.join(&relative));
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(root) = exe.parent() {
            paths.push(root.join("resources").join(&relative));
        }
    }
    #[cfg(debug_assertions)]
    paths.push(crate::resources::dir().join(relative));
    if let Some(binary) = paths
        .into_iter()
        .find_map(|p| VerifiedBinary::verify(&p, &expected).ok())
    {
        return Ok(binary);
    }
    #[cfg(target_os = "linux")]
    {
        let resource = app.path().resource_dir().map_err(|_| "CORE_UNAVAILABLE")?;
        let cache = app
            .path()
            .app_cache_dir()
            .map_err(|_| "CORE_UNAVAILABLE")?
            .join("verified-mihomo")
            .join(&expected);
        for root in [resource.join("resources/mihomo"), resource.join("mihomo")] {
            let archive = root.join(platform).join("nimbo-mihomo.zip");
            if let Ok(path) = crate::helper_linux::materialize_mihomo(&archive, &cache, &expected) {
                if let Ok(binary) = VerifiedBinary::verify(&path, &expected) {
                    return Ok(binary);
                }
            }
        }
    }
    Err("CORE_UNAVAILABLE".into())
}
#[derive(Serialize)]
pub struct CoreAvailability {
    core: CoreKind,
    selector_available: bool,
    binary_verified: bool,
    inspect_available: bool,
    system_proxy_available: bool,
    tun_available: bool,
    both_available: bool,
    kill_switch_available: bool,
    reason: Option<String>,
}
pub fn get_core_availability(app: AppHandle) -> Vec<CoreAvailability> {
    let xray_supported = crate::xray_release::current().is_ok();
    let xray = crate::xray_release::current()
        .ok()
        .and_then(|asset| {
            crate::commands::xray_candidate_paths(&app)
                .ok()
                .and_then(|paths| {
                    let custom = std::env::var_os("NIMBO_XRAY_PATH").map(std::path::PathBuf::from);
                    asset
                        .select_runtime(custom.as_deref(), &paths)
                        .ok()
                        .flatten()
                })
        })
        .is_some();
    let awg = crate::awg_runtime::binary(&app).is_ok();
    let tun = crate::commands::get_tun_status(app.clone())
        .is_ok_and(|status| status.installed && !status.needs_admin_restart);
    let mihomo = binary(&app).is_ok();
    let mihomo_sha = expected_sha(&app);
    #[cfg(windows)]
    let (mihomo_tun, mihomo_both, mihomo_ks) = nimbo_mihomo::helper::capabilities(&mihomo_sha);
    #[cfg(target_os = "linux")]
    let (mihomo_tun, mihomo_both, mihomo_ks) =
        (nimbo_mihomo::helper::available(&mihomo_sha), false, false);
    #[cfg(not(any(windows, target_os = "linux")))]
    let (mihomo_tun, mihomo_both, mihomo_ks) = (false, false, false);
    vec![
        CoreAvailability {
            core: CoreKind::Xray,
            // The existing Xray path can install its pinned runtime on connect.
            selector_available: xray_supported,
            binary_verified: xray,
            inspect_available: false,
            system_proxy_available: xray && cfg!(windows),
            tun_available: xray && tun,
            both_available: xray && tun && cfg!(windows),
            kill_switch_available: xray && tun && cfg!(windows),
            reason: (!xray).then(|| "PINNED_CORE_NOT_INSTALLED".into()),
        },
        CoreAvailability {
            core: CoreKind::Awg,
            selector_available: awg && xray_supported,
            binary_verified: awg,
            inspect_available: false,
            system_proxy_available: awg && xray && cfg!(windows),
            tun_available: awg && xray && tun,
            both_available: awg && xray && tun && cfg!(windows),
            kill_switch_available: awg && xray && tun && cfg!(windows),
            reason: (!(awg && xray)).then(|| "AWG_REQUIRES_VERIFIED_ADAPTER_AND_XRAY".into()),
        },
        CoreAvailability {
            core: CoreKind::Mihomo,
            selector_available: mihomo && cfg!(any(windows, target_os = "linux")),
            binary_verified: mihomo,
            inspect_available: mihomo,
            system_proxy_available: mihomo && cfg!(windows),
            tun_available: mihomo && mihomo_tun,
            both_available: mihomo && mihomo_both,
            kill_switch_available: mihomo && mihomo_ks,
            reason: if !mihomo {
                Some("CORE_UNAVAILABLE".into())
            } else if cfg!(any(windows, target_os = "linux")) {
                (!mihomo_tun).then(|| "MIHOMO_HELPER_REQUIRED".into())
            } else {
                Some("MANAGED_PROXY_ONLY_TUN_DNS_KS_UNAVAILABLE".into())
            },
        },
    ]
}
pub fn get_core_profiles(state: &AppState) -> Value {
    let s = state.snapshot();
    serde_json::json!({"preferred_core":nimbo_mihomo::selection::CorePreference::from(s.core_profiles.preferred_core),"active_profile_id":s.core_profiles.active_profile_id,
        "profiles":s.core_profiles.profiles.iter().map(FullProfile::summary).collect::<Vec<_>>()})
}
#[derive(Serialize)]
pub struct ImportResult {
    pub profile: ProfileSummary,
    pub inspection_error: Option<String>,
}
/// Generated profiles are usable immediately or not committed at all.
pub async fn import_warp_profile(app: AppHandle, state: &AppState, name: String, source: String) -> Result<(), String> {
    let mut profile = FullProfile::new(name, ProfileKind::MihomoYaml, source).map_err(String::from)?;
    let inspection = nimbo_mihomo::process::inspect(&binary(&app)?, &profile).await
        .map_err(|_| "Mihomo не принял профиль WARP".to_owned())?;
    profile.attach_inspection(inspection).map_err(String::from)?;
    state.transaction(|s| {
        if s.core_profiles.profiles.len() >= 1024 { return Err("TOO_MANY_PROFILES".into()); }
        s.core_profiles.profiles.push(profile);
        Ok(())
    })
}

pub async fn import_mihomo_profile(
    app: AppHandle,
    state: &AppState,
    name: String,
    source: String,
) -> Result<ImportResult, String> {
    let mut profile =
        FullProfile::new(name, ProfileKind::MihomoYaml, source).map_err(String::from)?;
    let inspection_error = match binary(&app) {
        Ok(bin) => match nimbo_mihomo::process::inspect(&bin, &profile).await {
            Ok(i) => {
                profile.attach_inspection(i).map_err(String::from)?;
                None
            }
            Err(e) => Some(e),
        },
        Err(e) => Some(e),
    };
    let summary = profile.summary();
    state.transaction(|s| {
        if s.core_profiles.profiles.len() >= 1024 {
            return Err("TOO_MANY_PROFILES".into());
        }
        s.core_profiles.profiles.push(profile);
        Ok(())
    })?;
    Ok(ImportResult {
        profile: summary,
        inspection_error,
    })
}
pub async fn import_mihomo_profile_url(
    app: AppHandle,
    state: &AppState,
    name: String,
    url: String,
) -> Result<ImportResult, String> {
    // Neither URL nor headers are persisted; import never changes the active core.
    let source = nimbo_mihomo::download::fetch_source(&url)
        .await
        .map_err(String::from)?;
    import_mihomo_profile(app, state, name, source).await
}
pub fn export_core_profile(state: &AppState, profile_id: String) -> Result<String, String> {
    let s = state.snapshot();
    let p = s.core_profiles.profile(&profile_id).map_err(String::from)?;
    p.verify().map_err(String::from)?;
    Ok(p.original_text.clone())
}
pub async fn replace_core_profile(
    state: &AppState,
    profile_id: String,
    revision: u64,
    source: String,
) -> Result<ProfileSummary, String> {
    let _lock = CONNECTION_OPERATION.lock().await;
    state.transaction(|s| {
        if s.connected && s.core_profiles.active_profile_id.as_deref() == Some(&profile_id) {
            return Err("PROFILE_ACTIVE".into());
        }
        let p = s
            .core_profiles
            .profile_mut(&profile_id)
            .map_err(String::from)?;
        p.replace_source(revision, source).map_err(String::from)?;
        Ok(p.summary())
    })
}
pub async fn inspect_core_profile(
    app: AppHandle,
    state: &AppState,
    profile_id: String,
) -> Result<ProfileSummary, String> {
    let p = state
        .snapshot()
        .core_profiles
        .profile(&profile_id)
        .map_err(String::from)?
        .clone();
    let i = nimbo_mihomo::process::inspect(&binary(&app)?, &p).await?;
    state.transaction(|s| {
        let current = s
            .core_profiles
            .profile_mut(&profile_id)
            .map_err(String::from)?;
        if current.revision != p.revision {
            return Err("STALE_REVISION".into());
        }
        current.attach_inspection(i).map_err(String::from)?;
        Ok(current.summary())
    })
}
pub async fn remove_core_profile(state: &AppState, profile_id: String) -> Result<(), String> {
    let _lock = CONNECTION_OPERATION.lock().await;
    state.transaction(|s| {
        if s.connected && s.core_profiles.active_profile_id.as_deref() == Some(&profile_id) {
            return Err("PROFILE_ACTIVE".into());
        }
        s.core_profiles.profile(&profile_id).map_err(String::from)?;
        s.core_profiles.profiles.retain(|p| p.id != profile_id);
        if s.core_profiles.active_profile_id.as_deref() == Some(&profile_id) {
            s.core_profiles.active_profile_id = None;
        }
        Ok(())
    })
}
pub async fn set_core_preference(
    state: &AppState,
    core: Option<nimbo_mihomo::selection::CorePreference>,
) -> Result<(), String> {
    {
        let _lock = CONNECTION_OPERATION.lock().await;
        state.transaction(|s| {
            // Preference applies to the next connection. Do not touch the active
            // profile, processes, network ownership or connection intent here.
            if s.connected || s.auto_subscription_url.is_some() {
                s.session_core_preference.get_or_insert(
                    nimbo_mihomo::selection::CorePreference::from(s.core_profiles.preferred_core),
                );
            }
            s.core_profiles.preferred_core = core.unwrap_or_default().core();
            Ok(())
        })?;
    }
    // Saving changes the next connection only. Source refresh happens outside the connection lock.
    let urls = state
        .snapshot()
        .subscriptions
        .into_iter()
        .filter(|sub| sub.url.starts_with("https://") || sub.url.starts_with("http://"))
        .map(|sub| sub.url)
        .collect::<Vec<_>>();
    let mut failed = false;
    for batch in urls.chunks(3) {
        let app_state = state;
        let refresh = |index: usize| async move {
            match batch.get(index) {
                Some(url) => crate::commands::refresh_subscription_inner(app_state, url.clone())
                    .await
                    .is_ok(),
                None => true,
            }
        };
        let results = tokio::join!(refresh(0), refresh(1), refresh(2));
        failed |= !(results.0 && results.1 && results.2);
    }
    if failed {
        return Err("SUBSCRIPTION_CORE_REFRESH_FAILED".into());
    }
    Ok(())
}
#[derive(Serialize)]
pub struct RuntimeStatus {
    pub running: bool,
    pub profile_id: Option<String>,
    pub session_id: Option<String>,
    pub native_generation: Option<u64>,
    pub mixed_address: Option<String>,
    pub network_owner: String,
}
pub fn get_mihomo_status(state: &AppState) -> RuntimeStatus {
    state.runtime(|r| match r.mihomo.as_mut() {
        Some(m) => RuntimeStatus {
            running: m.is_running(),
            profile_id: Some(m.profile_id.clone()),
            session_id: Some(m.session_id.clone()),
            native_generation: Some(m.controller().generation()),
            mixed_address: Some(m.info.mixed_address.clone()),
            network_owner: m.info.network_owner.clone(),
        },
        None => RuntimeStatus {
            running: false,
            profile_id: None,
            session_id: None,
            native_generation: None,
            mixed_address: None,
            network_owner: "none".into(),
        },
    })
}
fn session_controller(
    state: &AppState,
    profile_id: &str,
    session_id: &str,
) -> Result<nimbo_mihomo::controller::Controller, String> {
    state.runtime(|r| {
        let m = r.mihomo.as_mut().ok_or("NOT_RUNNING")?;
        if !m.owns(profile_id, session_id) {
            return Err("STALE_GENERATION".into());
        }
        if !m.is_running() {
            return Err("CORE_EXITED".into());
        }
        Ok(m.controller())
    })
}
pub fn check_network_mode(mode: ConnectionMode, kill_switch: bool) -> Result<(), String> {
    if cfg!(windows) && mode.uses_tun() {
        return Ok(());
    }
    if cfg!(target_os = "linux") && mode == ConnectionMode::Tun {
        return if kill_switch {
            Err("MIHOMO_KILL_SWITCH_UNAVAILABLE".into())
        } else {
            Ok(())
        };
    }
    nimbo_mihomo::selection::ensure_mihomo_network(
        mode == ConnectionMode::SystemProxy,
        kill_switch,
        cfg!(windows),
    )
}

pub(crate) fn preflight_profile(
    snapshot: &PersistedState,
    profile_id: &str,
) -> Result<FullProfile, String> {
    let profile = snapshot
        .core_profiles
        .profile(profile_id)
        .map_err(String::from)?;
    nimbo_mihomo::selection::ensure_compatible(
        snapshot.core_profiles.preferred_core,
        profile.kind.required_core(),
    )?;
    check_network_mode(
        snapshot.connection_mode,
        snapshot.preferences.connection_kill_switch,
    )?;
    if profile.kind != ProfileKind::MihomoYaml {
        return Err("UNSUPPORTED_CORE".into());
    }
    profile.verify().map_err(String::from)?;
    Ok(profile.clone())
}
/// Release the connection owner promptly when disconnect/switch cancels a slow
/// provider/delay call. Dropping a start future reaps its owned subprocess.
async fn await_current<T>(
    ticket: u64,
    intent: &std::sync::atomic::AtomicU64,
    operation: impl std::future::Future<Output = Result<T, String>>,
) -> Result<T, String> {
    if intent.load(Ordering::SeqCst) != ticket {
        return Err("CONNECTION_CANCELLED".into());
    }
    tokio::select! {
        result=operation=>{
            if intent.load(Ordering::SeqCst)!=ticket{Err("CONNECTION_CANCELLED".into())}else{result}
        },
        _=async{while intent.load(Ordering::SeqCst)==ticket{tokio::time::sleep(std::time::Duration::from_millis(25)).await;}}=>Err("CONNECTION_CANCELLED".into()),
    }
}

pub async fn connect_mihomo_profile(
    app: AppHandle,
    state: &AppState,
    profile_id: String,
) -> Result<RuntimeStatus, String> {
    let snapshot = state.snapshot();
    preflight_profile(&snapshot, &profile_id)?;
    binary(&app)?;
    let ticket = CONNECTION_INTENT.fetch_add(1, Ordering::SeqCst) + 1;
    let _lock = CONNECTION_OPERATION.lock().await;
    let snapshot = state.snapshot();
    let result = connect_profile_inner(app, state, profile_id, snapshot, ticket).await?;
    crate::on_demand::manual_connected(state, ticket)?;
    Ok(result)
}

pub async fn prepare_mihomo_tun(app: AppHandle, state: &AppState) -> Result<(), String> {
    let _lock = CONNECTION_OPERATION.lock().await;
    if state.snapshot().connected {
        return Err("DISCONNECT_BEFORE_CORE_CHANGE".into());
    }
    #[cfg(target_os = "linux")]
    {
        let binary = binary(&app)?;
        let sha = expected_sha(&app);
        tokio::task::spawn_blocking(move || {
            crate::helper_linux::install_mihomo(&app, binary.path())
        })
        .await
        .map_err(|_| "HELPER_INSTALL_FAILED")??;
        if !nimbo_mihomo::helper::available(&sha) {
            return Err("MIHOMO_HELPER_REQUIRED".into());
        }
        Ok(())
    }
    #[cfg(windows)]
    {
        let sha = expected_sha(&app);
        tokio::task::spawn_blocking(move || crate::helper::install(&app))
            .await
            .map_err(|_| "HELPER_INSTALL_FAILED")?
            .map_err(|_| "HELPER_INSTALL_FAILED")?;
        if !nimbo_mihomo::helper::available(&sha) {
            return Err("MIHOMO_HELPER_REQUIRED".into());
        }
        Ok(())
    }
    #[cfg(not(any(windows, target_os = "linux")))]
    {
        let _ = app;
        Err("MIHOMO_TUN_UNAVAILABLE".into())
    }
}
#[cfg(any(windows, target_os = "linux"))]
async fn connect_tun_inner(
    app: AppHandle,
    state: &AppState,
    profile: FullProfile,
    bin: VerifiedBinary,
    snapshot: PersistedState,
    ticket: u64,
) -> Result<RuntimeStatus, String> {
    // Root/source admission completes before touching a still-working session.
    await_current(
        ticket,
        &CONNECTION_INTENT,
        nimbo_mihomo::helper::preflight({
            let mut request = nimbo_mihomo::process::tun_request(
                &bin,
                &profile,
                snapshot.connection_mode == ConnectionMode::Both,
            )?;
            request.kill_switch = snapshot.preferences.connection_kill_switch;
            request.ad_blocking = snapshot.preferences.ad_blocking_enabled;
            request
        }),
    )
    .await?;
    crate::commands::stop_runtime(state)?;
    state.transaction(|s| {
        s.connected = false;
        s.connected_at = None;
        s.pending_mihomo_kill_switch = snapshot.preferences.connection_kill_switch;
        Ok(())
    })?;
    let session = await_current(
        ticket,
        &CONNECTION_INTENT,
        Session::start_tun_policy(
            &bin,
            &profile,
            snapshot.connection_mode == ConnectionMode::Both,
            snapshot.preferences.connection_kill_switch,
            snapshot.preferences.ad_blocking_enabled,
        ),
    )
    .await?;
    let proxy = if snapshot.connection_mode == ConnectionMode::Both {
        let port = nimbo_mihomo::wire::loopback_address(&session.info.mixed_address)?.port();
        let saved = Some(crate::mihomo_proxy::snapshot()?);
        state.transaction(|s| {
            if CONNECTION_INTENT.load(Ordering::SeqCst) != ticket {
                return Err("CONNECTION_CANCELLED".into());
            }
            s.pending_system_proxy_snapshot = saved.clone();
            s.pending_mihomo_proxy_port = Some(port);
            Ok(())
        })?;
        if let Err(e) = crate::mihomo_proxy::apply(port) {
            if crate::mihomo_proxy::owns(port).unwrap_or(false) {
                let _ = crate::mihomo_proxy::restore(saved);
            }
            return Err(e);
        }
        saved
    } else {
        None
    };
    if let Err(error) = state.transaction(|s| {
        if CONNECTION_INTENT.load(Ordering::SeqCst) != ticket {
            return Err("CONNECTION_CANCELLED".into());
        }
        if s.connection_mode != snapshot.connection_mode
            || s.preferences.connection_kill_switch != snapshot.preferences.connection_kill_switch
        {
            return Err("CONNECTION_CANCELLED".into());
        }
        if s.core_profiles
            .profile(&profile.id)
            .map_err(String::from)?
            .source_digest
            != profile.source_digest
        {
            return Err("STALE_REVISION".into());
        }
        s.connected = true;
        s.connected_at = Some(
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_millis() as u64,
        );
        s.active_server_id = None;
        s.auto_subscription_url = None;
        s.active_subscription_url = s
            .subscriptions
            .iter()
            .find(|sub| sub.meta.mihomo_profile_id.as_deref() == Some(&profile.id))
            .map(|sub| sub.url.clone());
        s.session_gaming = false;
        s.core_profiles.active_profile_id = Some(profile.id.clone());
        s.session_core_preference = Some(nimbo_mihomo::selection::CorePreference::from(
            snapshot.core_profiles.preferred_core,
        ));
        Ok(())
    }) {
        if let Some(port) = state.snapshot().pending_mihomo_proxy_port {
            if crate::mihomo_proxy::owns(port).unwrap_or(false) {
                let _ = crate::mihomo_proxy::restore(proxy);
            }
        }
        return Err(error);
    }
    state.runtime(|r| {
        r.system_proxy_snapshot = proxy;
        r.ad_blocking_active = snapshot.preferences.ad_blocking_enabled;
        r.mihomo = Some(session);
    });
    let _ = app.refresh_tray();
    Ok(get_mihomo_status(state))
}

/// Caller owns CONNECTION_OPERATION. Lifecycle restoration supplies its durable
/// session snapshot; manual connections supply the pending preference snapshot.
pub(crate) async fn connect_profile_inner(
    app: AppHandle,
    state: &AppState,
    profile_id: String,
    snapshot: PersistedState,
    ticket: u64,
) -> Result<RuntimeStatus, String> {
    let profile = preflight_profile(&snapshot, &profile_id)?;
    let bin = binary(&app)?;
    if snapshot.preferences.ad_blocking_enabled {
        let inspection = await_current(
            ticket,
            &CONNECTION_INTENT,
            nimbo_mihomo::process::inspect(&bin, &profile),
        )
        .await?;
        // Reject incompatible mode before stopping a still-working connection.
        if inspection.graph.get("mode").and_then(Value::as_str) != Some("rule") {
            return Err("AD_BLOCKING_REQUIRES_RULE_MODE".into());
        }
    }
    #[cfg(any(windows, target_os = "linux"))]
    if snapshot.connection_mode.uses_tun() {
        return connect_tun_inner(app, state, profile, bin, snapshot, ticket).await;
    }
    // Reject unsupported YAML features before disrupting the current runtime.
    let inspection = await_current(
        ticket,
        &CONNECTION_INTENT,
        nimbo_mihomo::process::inspect(&bin, &profile),
    )
    .await?;
    if !inspection.issues.is_empty() {
        return Err("UNSUPPORTED_FIELD".into());
    }
    if CONNECTION_INTENT.load(Ordering::SeqCst) != ticket {
        return Err("CONNECTION_CANCELLED".into());
    }
    crate::commands::stop_runtime(state)?;
    state.transaction(|s| {
        s.connected = false;
        s.connected_at = None;
        Ok(())
    })?;
    let data_dir = crate::commands::nimbo_data_dir()?
        .join("mihomo")
        .join(&profile.id)
        .join(&profile.source_digest);
    let session = await_current(
        ticket,
        &CONNECTION_INTENT,
        Session::start_policy(
            &bin,
            &profile,
            &data_dir,
            snapshot.preferences.ad_blocking_enabled,
        ),
    )
    .await?;
    if CONNECTION_INTENT.load(Ordering::SeqCst) != ticket {
        return Err("CONNECTION_CANCELLED".into());
    }
    let port = nimbo_mihomo::wire::loopback_address(&session.info.mixed_address)?.port();
    // Native owns proxy/provider sockets only. Nimbo owns exactly this OS proxy snapshot.
    let proxy = Some(crate::mihomo_proxy::snapshot()?);
    // Durable recovery journal precedes the first host mutation.
    state.transaction(|s| {
        check_network_mode(s.connection_mode, s.preferences.connection_kill_switch)?;
        if CONNECTION_INTENT.load(Ordering::SeqCst) != ticket {
            return Err("CONNECTION_CANCELLED".into());
        }
        s.pending_system_proxy_snapshot = proxy.clone();
        s.pending_mihomo_proxy_port = Some(port);
        Ok(())
    })?;
    if let Err(error) = crate::mihomo_proxy::apply(port) {
        if crate::mihomo_proxy::restore(proxy.clone()).is_ok() {
            let _ = state.transaction(|s| {
                s.pending_system_proxy_snapshot = None;
                s.pending_mihomo_proxy_port = None;
                Ok(())
            });
        }
        return Err(error);
    }
    if let Err(error) = state.transaction(|s| {
        if CONNECTION_INTENT.load(Ordering::SeqCst) != ticket {
            return Err("CONNECTION_CANCELLED".into());
        }
        if s.core_profiles
            .profile(&profile_id)
            .map_err(String::from)?
            .source_digest
            != profile.source_digest
        {
            return Err("STALE_REVISION".into());
        }
        s.pending_system_proxy_snapshot = proxy.clone();
        s.pending_mihomo_proxy_port = Some(port);
        s.connected = true;
        s.connected_at = Some(
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_millis() as u64,
        );
        s.active_server_id = None;
        s.auto_subscription_url = None;
        s.active_subscription_url = s
            .subscriptions
            .iter()
            .find(|sub| sub.meta.mihomo_profile_id.as_deref() == Some(&profile_id))
            .map(|sub| sub.url.clone());
        s.session_gaming = false;
        s.core_profiles.active_profile_id = Some(profile_id);
        s.session_core_preference = Some(nimbo_mihomo::selection::CorePreference::from(
            snapshot.core_profiles.preferred_core,
        ));
        Ok(())
    }) {
        if crate::mihomo_proxy::restore(proxy).is_ok() {
            let _ = state.transaction(|s| {
                s.pending_system_proxy_snapshot = None;
                s.pending_mihomo_proxy_port = None;
                Ok(())
            });
        }
        return Err(error);
    }
    state.runtime(|r| {
        r.system_proxy_snapshot = proxy;
        r.ad_blocking_active = snapshot.preferences.ad_blocking_enabled;
        r.mihomo = Some(session);
    });
    let _ = app.refresh_tray();
    Ok(get_mihomo_status(state))
}
pub async fn mihomo_snapshot(
    state: &AppState,
    profile_id: String,
    session_id: String,
) -> Result<Snapshot, String> {
    let ticket = CONNECTION_INTENT.load(Ordering::SeqCst);
    let _lock = CONNECTION_OPERATION.lock().await;
    let c = session_controller(state, &profile_id, &session_id)?;
    await_current(ticket, &CONNECTION_INTENT, c.snapshot()).await
}
pub async fn mihomo_select(
    state: &AppState,
    profile_id: String,
    session_id: String,
    group: String,
    name: String,
) -> Result<Snapshot, String> {
    let ticket = CONNECTION_INTENT.load(Ordering::SeqCst);
    let _lock = CONNECTION_OPERATION.lock().await;
    let c = session_controller(state, &profile_id, &session_id)?;
    let snapshot = await_current(ticket, &CONNECTION_INTENT, c.select(&group, &name)).await?;
    // Selection is persisted only after the native response confirms actual 'now'.
    state.transaction(|s| {
        if CONNECTION_INTENT.load(Ordering::SeqCst) != ticket {
            return Err("CONNECTION_CANCELLED".into());
        }
        s.core_profiles
            .profile_mut(&profile_id)
            .map_err(String::from)?
            .selections
            .insert(group, name);
        Ok(())
    })?;
    Ok(snapshot)
}
pub fn active_mihomo_session_info(state: &AppState) -> Option<(String, String)> {
    state.runtime(|r| {
        if let Some(m) = r.mihomo.as_mut() {
            if m.is_running() {
                return Some((m.profile_id.clone(), m.session_id.clone()));
            }
        }
        None
    })
}
pub async fn select_profile_group_node(
    state: &AppState,
    profile_id: String,
    group: String,
    name: String,
) -> Result<Option<Snapshot>, String> {
    let running = state.runtime(|r| {
        if let Some(m) = r.mihomo.as_mut() {
            if m.is_running() && m.profile_id == profile_id {
                return Some(m.session_id.clone());
            }
        }
        None
    });
    if let Some(session_id) = running {
        return mihomo_select(state, profile_id, session_id, group, name)
            .await
            .map(Some);
    }
    state.transaction(|s| {
        s.core_profiles
            .profile_mut(&profile_id)
            .map_err(String::from)?
            .selections
            .insert(group, name);
        Ok(())
    })?;
    Ok(None)
}
pub async fn mihomo_refresh_provider(
    state: &AppState,
    profile_id: String,
    session_id: String,
    name: String,
) -> Result<Snapshot, String> {
    let ticket = CONNECTION_INTENT.load(Ordering::SeqCst);
    let _lock = CONNECTION_OPERATION.lock().await;
    // Native bridge performs strict atomic replacement. Never bypass it via REST.
    let c = session_controller(state, &profile_id, &session_id)?;
    await_current(ticket, &CONNECTION_INTENT, c.refresh_provider(&name)).await
}
pub async fn mihomo_refresh_rule_provider(
    state: &AppState,
    profile_id: String,
    session_id: String,
    name: String,
) -> Result<Snapshot, String> {
    let ticket = CONNECTION_INTENT.load(Ordering::SeqCst);
    let _lock = CONNECTION_OPERATION.lock().await;
    let c = session_controller(state, &profile_id, &session_id)?;
    await_current(ticket, &CONNECTION_INTENT, c.refresh_rule_provider(&name)).await
}
pub async fn mihomo_delay(
    state: &AppState,
    profile_id: String,
    session_id: String,
    name: String,
    url: String,
    timeout_ms: u64,
    expected_status: Option<String>,
) -> Result<Value, String> {
    let ticket = CONNECTION_INTENT.load(Ordering::SeqCst);
    let _lock = CONNECTION_OPERATION.lock().await;
    let c = session_controller(state, &profile_id, &session_id)?;
    await_current(
        ticket,
        &CONNECTION_INTENT,
        c.delay(&name, &url, timeout_ms, expected_status.as_deref()),
    )
    .await
}

fn offline_probe_profile(
    snapshot: &PersistedState,
    profile_id: &str,
    digest: &str,
    revision: u64,
) -> Result<FullProfile, String> {
    if snapshot.connected {
        return Err("BUSY".into());
    }
    let profile = snapshot
        .core_profiles
        .profile(profile_id)
        .map_err(String::from)?;
    if profile.source_digest != digest || profile.revision != revision {
        return Err("STALE_REVISION".into());
    }
    if profile.kind != ProfileKind::MihomoYaml {
        return Err("UNSUPPORTED_CORE".into());
    }
    profile.verify().map_err(String::from)?;
    Ok(profile.clone())
}

// AppHandle/State are injected; keep the six named IPC fields compatible with
// existing clients rather than changing the wire envelope for a lint threshold.
#[allow(clippy::too_many_arguments)]
pub async fn mihomo_probe(
    app: AppHandle,
    state: &AppState,
    profile_id: String,
    source_digest: String,
    revision: u64,
    name: String,
    url: String,
    timeout_ms: u64,
) -> Result<nimbo_mihomo::wire::OfflineProbeResult, String> {
    let ticket = CONNECTION_INTENT.load(Ordering::SeqCst);
    let _lock = CONNECTION_OPERATION.lock().await;
    let busy = state.runtime(|r| {
        r.mihomo.is_some()
            || r.xray.is_some()
            || r.naive.is_some()
            || r.trusttunnel.is_some()
            || r.awg.is_some()
            || r.tun2socks.is_some()
            || r.tun_snapshot.is_some()
    });
    if busy {
        return Err("BUSY".into());
    }
    let profile = offline_probe_profile(&state.snapshot(), &profile_id, &source_digest, revision)?;
    let result = await_current(
        ticket,
        &CONNECTION_INTENT,
        nimbo_mihomo::process::probe(&binary(&app)?, &profile, &name, &url, timeout_ms),
    )
    .await?;
    // Replacing/refreshing a stored source is independent of connection intent.
    offline_probe_profile(&state.snapshot(), &profile_id, &source_digest, revision)?;
    Ok(result)
}
/// Called by existing periodic monitor, serialized with user connection operations.
/// Do not reconnect automatically: a failure must not resurrect cancelled intent.
pub async fn reconcile_process_exit(app: &AppHandle) {
    let Ok(_lock) = CONNECTION_OPERATION.try_lock() else {
        return;
    };
    let state = app.state();
    let failed = state.runtime(|r| r.mihomo.as_mut().is_some_and(|m| !m.is_running()));
    if failed {
        let _ = crate::commands::stop_runtime(state);
        let _ = state.transaction(|s| {
            s.connected = false;
            s.connected_at = None;
            Ok(())
        });
        let _ = app.refresh_tray();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn staged_manifest_supplies_the_core_digest() {
        let sha = expected_sha_portable();
        assert_eq!(sha.len(), 64, "no staged Mihomo manifest: {sha:?}");
        assert!(sha.chars().all(|ch| ch.is_ascii_hexdigit()));
    }

    #[test]
    fn offline_probe_admission_is_readonly_and_does_not_require_connection_mode() {
        let mut state = PersistedState::default();
        let p = FullProfile::new(
            "Fixture".into(),
            ProfileKind::MihomoYaml,
            "proxies: [{name: local, type: direct}]\n".into(),
        )
        .unwrap();
        state.core_profiles.profiles.push(p.clone());
        state.connection_mode = ConnectionMode::Both;
        state.preferences.connection_kill_switch = true;
        let admitted = offline_probe_profile(&state, &p.id, &p.source_digest, p.revision).unwrap();
        assert_eq!(admitted.original_text, p.original_text);
        assert!(!state.connected);
        assert!(offline_probe_profile(&state, &p.id, "other", p.revision).is_err());
        assert!(offline_probe_profile(&state, &p.id, &p.source_digest, p.revision + 1).is_err());
        state.connected = true;
        assert!(offline_probe_profile(&state, &p.id, &p.source_digest, p.revision).is_err());
        assert_eq!(state.core_profiles.profiles[0].selections, p.selections);
    }
    #[test]
    fn mihomo_preflight_preserves_connected_state_and_source_on_incompatible_mode() {
        let mut snapshot = PersistedState::default();
        let source = "# exact\r\nproxy-groups: [{name: Pick, type: select, proxies: [DIRECT]}]\r\nrules: [MATCH,Pick]\r\n";
        let profile =
            FullProfile::new("Fixture".into(), ProfileKind::MihomoYaml, source.into()).unwrap();
        let id = profile.id.clone();
        snapshot.core_profiles.profiles.push(profile);
        snapshot.connected = true;
        snapshot.active_server_id = Some("existing-xray".into());
        for mode in [ConnectionMode::Tun, ConnectionMode::Both] {
            snapshot.connection_mode = mode;
            let preflight = preflight_profile(&snapshot, &id);
            if (cfg!(windows) && mode.uses_tun())
                || (cfg!(target_os = "linux") && mode == ConnectionMode::Tun)
            {
                // Source/mode admission is pure: actual protected helper
                // readiness is checked separately before old-session teardown.
                assert_eq!(
                    preflight.unwrap().original_text.as_bytes(),
                    source.as_bytes()
                );
            } else {
                assert!(preflight
                    .err()
                    .expect("mode unexpectedly admitted")
                    .contains("MIHOMO_TUN_UNAVAILABLE"));
            }
        }
        snapshot.connection_mode = ConnectionMode::SystemProxy;
        snapshot.preferences.connection_kill_switch = true;
        assert!(preflight_profile(&snapshot, &id)
            .err()
            .unwrap()
            .contains("MIHOMO_KILL_SWITCH_UNAVAILABLE"));
        snapshot.preferences.connection_kill_switch = false;
        assert_eq!(preflight_profile(&snapshot, &id).is_ok(), cfg!(windows));
        snapshot.core_profiles.preferred_core = Some(CoreKind::Xray);
        assert!(preflight_profile(&snapshot, &id)
            .err()
            .unwrap()
            .starts_with("CORE_MISMATCH:"));
        assert!(snapshot.connected);
        assert_eq!(snapshot.active_server_id.as_deref(), Some("existing-xray"));
        assert_eq!(
            snapshot.core_profiles.profiles[0].original_text.as_bytes(),
            source.as_bytes()
        );
    }
    #[tokio::test]
    async fn cancelled_slow_operation_releases_owner_and_drops_future() {
        use std::sync::{
            atomic::{AtomicBool, AtomicU64},
            Arc,
        };
        struct Dropped(Arc<AtomicBool>);
        impl Drop for Dropped {
            fn drop(&mut self) {
                self.0.store(true, Ordering::SeqCst);
            }
        }
        let intent = Arc::new(AtomicU64::new(1));
        let next = intent.clone();
        let dropped = Arc::new(AtomicBool::new(false));
        let flag = dropped.clone();
        tokio::spawn(async move {
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
            next.store(2, Ordering::SeqCst);
        });
        let operation = async move {
            let _drop = Dropped(flag);
            std::future::pending::<Result<(), String>>().await
        };
        let result = tokio::time::timeout(
            std::time::Duration::from_secs(1),
            await_current(1, &intent, operation),
        )
        .await
        .unwrap();
        assert_eq!(result.unwrap_err(), "CONNECTION_CANCELLED");
        assert!(dropped.load(Ordering::SeqCst));
    }
    #[tokio::test]
    async fn stale_queued_operation_is_never_dispatched() {
        let intent = std::sync::atomic::AtomicU64::new(2);
        let future = async {
            panic!("stale operation dispatched");
            #[allow(unreachable_code)]
            Ok::<(), String>(())
        };
        assert_eq!(
            await_current(1, &intent, future).await.unwrap_err(),
            "CONNECTION_CANCELLED"
        );
    }
    #[test]
    fn host_network_modes_fail_closed_before_runtime_start() {
        if cfg!(any(windows, target_os = "linux")) {
            assert!(check_network_mode(ConnectionMode::Tun, false).is_ok());
        } else {
            assert_eq!(
                check_network_mode(ConnectionMode::Tun, false).unwrap_err(),
                "MIHOMO_TUN_UNAVAILABLE"
            );
        }
        if cfg!(windows) {
            assert!(check_network_mode(ConnectionMode::Both, false).is_ok());
            assert!(check_network_mode(ConnectionMode::Both, true).is_ok());
            assert!(check_network_mode(ConnectionMode::Tun, true).is_ok());
        } else {
            assert_eq!(
                check_network_mode(ConnectionMode::Both, false).unwrap_err(),
                "MIHOMO_TUN_UNAVAILABLE"
            );
            if cfg!(target_os = "linux") {
                assert_eq!(
                    check_network_mode(ConnectionMode::Tun, true).unwrap_err(),
                    "MIHOMO_KILL_SWITCH_UNAVAILABLE"
                );
            }
        }
        assert_eq!(
            check_network_mode(ConnectionMode::SystemProxy, true).unwrap_err(),
            "MIHOMO_KILL_SWITCH_UNAVAILABLE"
        );
    }
}
