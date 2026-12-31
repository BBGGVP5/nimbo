//! Application state machine: polls the core, renders screens, runs actions.

use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use eframe::egui::{
    self, Align, Align2, Color32, CornerRadius, FontId, Id, Layout, Margin, Rect, RichText, Stroke,
    Vec2,
};
use nimbo_desktop_core::commands::{
    self, ActiveConnection, AppStatus, ConnectionState, ServerPing, SubscriptionSettingsPatch,
    TrafficStats, TunInstallStatus,
};
use nimbo_desktop_core::cross_sync::{self, CrossSyncManager};
use nimbo_desktop_core::news::{self, NewsOrigin, NewsSnapshot};
use nimbo_desktop_core::platform::{AppHandle, Platform as _};
use nimbo_desktop_core::state::{
    AppPreferences, AppProxyRule, ConnectionMode, PersistedState, ThemeMode,
};
use nimbo_mihomo::selection::CorePreference;
use nimbo_subscription::{Protocol, Subscription};

use crate::format;
use crate::i18n::Lang;

use crate::icons;
use crate::model::{
    self, Action, AppRuleRow, AppView, Busy, ConnState, ConnectionRow, CorePref, LogRow,
    ModuleDraft, ModuleRow, NotificationKind, NotificationRow, PrefField, PrefsPatch, ProxyPatch,
    RoutingRow, Screen, StatsView, StatusView, SyncDeviceRow, ToastKind,
};
use crate::platform::{self, DesktopPlatform};
use crate::screens;
use crate::theme::{self, Theme, ThemeOptions};
use crate::tray::{self, Tray, TrayEvent};
use crate::widgets;

const NEWS_FALLBACK: &str = include_str!("../../../news/news-fallback.json");
const UI_STATE_KEY: &str = "nimbo_ui";

#[derive(Debug, Clone)]
pub struct Toast {
    pub text: String,
    pub kind: ToastKind,
}

impl Toast {
    fn info(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            kind: ToastKind::Info,
        }
    }

    fn success(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            kind: ToastKind::Success,
        }
    }
}

enum Msg {
    Done(Result<Option<Toast>, String>),
    SubDone(Result<Option<Toast>, String>),
    SilentSubDone(String, Result<(), String>),
    Prefs(Result<Box<AppPreferences>, String>),
    GameSample(u64, String, Option<nimbo_desktop_core::gaming::Sample>),
    GameEnd(u64, Result<(), String>),
    GameBaseline(u64, nimbo_desktop_core::gaming::Sample),
    GameLive(u64, Result<Option<u32>, String>),
    PingProgress(ServerPing),
    Pings(Result<Vec<ServerPing>, String>),
    News(NewsSnapshot),
    Tun(Result<TunInstallStatus, String>),
    Stats(Result<TrafficStats, String>),
    Connections(u64, Result<Vec<ActiveConnection>, String>),
    NetworkCheck(Result<nimbo_desktop_core::network_check::NetworkCheckReport, String>),
    NetPing(Result<nimbo_desktop_core::network_check::NetworkPingReport, String>),
    NetSpeedStage(u64, &'static str, Result<f64, String>),
    OnDemand(Result<nimbo_desktop_core::on_demand::Status, String>),
    KillSwitchReset(Result<(), String>),
    BackupImported(Result<Box<PersistedState>, String>),
    UpdateChecked(Result<nimbo_desktop_core::updater::UpdateInfo, String>),
    UpdateProgress(nimbo_desktop_core::updater::DownloadProgress),
    UpdateDownloaded(Result<std::path::PathBuf, String>),
    Mihomo(Result<Option<Toast>, String>),
    MihomoInspect(Result<nimbo_mihomo::ProfileSummary, String>),
    MihomoSnapshot(String, Result<nimbo_mihomo::wire::Snapshot, String>),
    CheckedServices(nimbo_desktop_core::service_checks::Report),
    BypassDone(Result<nimbo_desktop_core::dpi_bypass::BypassStatus, String>),
    ZapretInstalled(Result<std::path::PathBuf, String>),
    Apps(Vec<nimbo_desktop_core::commands::InstalledApp>),
    PickedApp(Result<Option<String>, String>),
    ImportedAppRules(Result<Option<Vec<nimbo_desktop_core::state::AppProxyRule>>, String>),
    SyncSession(Result<cross_sync::SyncSessionView, String>),
    WarpDone(Result<(), String>),
    ComparisonMeasured(u64, nimbo_desktop_core::network_check::ServerInspectReport),
    ServerInspected(
        String,
        Result<nimbo_desktop_core::network_check::ServerInspectReport, String>,
    ),
    FailoverProbe(bool),
}

#[derive(Debug, Default, serde::Serialize, serde::Deserialize)]
struct PersistedUi {
    #[serde(default)]
    screen: String,
    #[serde(default)]
    hint_dismissed: bool,
    #[serde(default)]
    notifications: Vec<NotificationRow>,
    /// Finished VPN sessions (React keeps them in localStorage `nimbo.sessionHistory.v1`).
    #[serde(default)]
    sessions: Vec<model::SessionRecord>,
}

pub struct NimboApp {
    platform: Arc<DesktopPlatform>,
    handle: AppHandle,
    runtime: tokio::runtime::Runtime,
    tx: Sender<Msg>,
    rx: Receiver<Msg>,
    view: AppView,
    prefs: AppPreferences,
    actions: Vec<Action>,
    tray: Option<Tray>,
    sync: CrossSyncManager,
    hint_dismissed: bool,
    last_status: Instant,
    last_stats: Instant,
    /// Stats polls since start; every third one also samples connections for
    /// the per-app estimate (React samples them every 3 s while connected).
    stats_ticks: u32,
    connections_generation: u64,
    connections_pending: bool,
    tray_hidden_since: Option<Instant>,
    tray_economizing: bool,
    last_remote_tick: Instant,
    last_sync_poll: Instant,
    last_sub_auto_check: Instant,
    last_failover_check: Instant,
    failover_failures: u32,
    failover_failed_ids: std::collections::HashMap<String, Instant>,
    auto_refresh_in_flight: std::collections::HashSet<String>,
    last_auto_refresh_attempt: std::collections::HashMap<String, Instant>,
    news_inflight: bool,
    update_cancel: Option<Arc<std::sync::atomic::AtomicBool>>,
    last_state_revision: u64,
    pending_ping_after_sub: bool,
    launch_start: Option<Instant>,
}

impl NimboApp {
    pub fn new(
        platform: Arc<DesktopPlatform>,
        handle: AppHandle,
        cc: &eframe::CreationContext<'_>,
        initial_route: Option<String>,
    ) -> Self {
        let persisted = cc
            .storage
            .and_then(|storage| eframe::get_value::<PersistedUi>(storage, UI_STATE_KEY))
            .unwrap_or_default();
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()
            .expect("tokio runtime");
        let (tx, rx) = mpsc::channel();
        let prefs = commands::get_preferences(handle.state());
        let snapshot = handle.state().snapshot();
        let lang = Lang::resolve(prefs.language);
        let theme = resolve_theme(&prefs, cc.egui_ctx.system_theme());
        let mut settings =
            model::settings_from(&prefs, core_pref(&snapshot), snapshot.connection_mode);
        #[cfg(windows)]
        {
            let helper = commands::helper_status(handle.clone());
            settings.helper_installed = helper.installed;
            settings.helper_running = helper.running;
        }
        if let Ok(tun) = commands::get_tun_status(handle.clone()) {
            settings.tun_ready = tun.installed;
            settings.tun_message = tun.message;
        }
        let mut view = AppView::new(lang, theme.clone(), settings);
        view.gaming.session_active = snapshot.connected && snapshot.session_gaming;
        view.screen = Screen::from_route(&persisted.screen).unwrap_or(Screen::Home);
        if let Some(route) = initial_route.as_deref().and_then(Screen::from_route) {
            view.screen = route;
        }
        view.notifications = persisted.notifications.clone();
        view.stats.sessions = persisted.sessions.clone();
        view.stats.sessions.truncate(model::SESSION_HISTORY_LIMIT);
        view.notifications.truncate(60);
        theme::set_display_font(prefs.display_font);
        theme::apply(&cc.egui_ctx, &theme);
        theme::install_fonts(&cc.egui_ctx);

        let mut app = Self {
            hint_dismissed: persisted.hint_dismissed,
            platform,
            handle,
            runtime,
            tx,
            rx,
            view,
            prefs,
            actions: Vec::new(),
            tray: None,
            sync: CrossSyncManager::default(),
            last_status: Instant::now() - Duration::from_secs(5),
            last_stats: Instant::now() - Duration::from_secs(5),
            stats_ticks: 0,
            connections_generation: 0,
            connections_pending: false,
            tray_hidden_since: None,
            tray_economizing: false,
            last_remote_tick: Instant::now(),
            last_sync_poll: Instant::now() - Duration::from_secs(5),
            last_sub_auto_check: Instant::now(),
            last_failover_check: Instant::now(),
            failover_failures: 0,
            failover_failed_ids: std::collections::HashMap::new(),
            auto_refresh_in_flight: std::collections::HashSet::new(),
            last_auto_refresh_attempt: std::collections::HashMap::new(),
            news_inflight: false,
            update_cancel: None,
            last_state_revision: 0,
            pending_ping_after_sub: false,
            launch_start: None,
        };

        let device = commands::get_device_info();
        app.view.about.device_id = device.hwid.clone();
        app.view.about.hostname = device.hostname.clone();
        app.view.about.os = format_os_label(&device.os, &device.os_version);
        app.view.about.user_agent = device.user_agent.clone();
        app.view.new_year_hint = theme::seasonal_hint_visible(
            news::now_epoch_millis(),
            app.prefs.seasonal_theme == "new_year",
            app.hint_dismissed,
        );
        app.sync.attach(app.handle.clone());
        app.reload_routing();
        app.reload_modules();
        app.reload_app_rules();
        app.reload_sync_devices();
        app.reload_mihomo();
        app.view.settings.run_through_menu =
            commands::get_run_through_nimbo_context_menu_enabled().unwrap_or(false);
        app.refresh_now();
        let tray_snap = app.tray_snapshot(&cc.egui_ctx);
        app.tray = Tray::new(&app.view.theme, tray_snap);
        app.refresh_news(&cc.egui_ctx, false);

        if app.prefs.check_updates_on_launch {
            app.actions.push(Action::CheckUpdates);
        }
        if app.prefs.subscriptions_update_on_launch && !app.view.subscriptions.is_empty() {
            app.pending_ping_after_sub = app.prefs.subscriptions_ping_after_update;
            app.actions.push(Action::RefreshAllSubs);
        } else if app.prefs.ping_on_launch && !app.view.servers.is_empty() {
            let ids: Vec<String> = app.view.servers.iter().map(|row| row.id.clone()).collect();
            let toast = app.ping(ids, &cc.egui_ctx);
            if toast {
                app.view.busy = Some(Busy::Ping);
            }
        }
        if app.prefs.auto_connect_on_launch {
            if let Some(id) = app.handle.state().read(|s| s.active_server_id.clone()) {
                app.connect(id, &cc.egui_ctx);
            }
        }

        app
    }

    fn spawn<F>(&self, ctx: &egui::Context, future: F)
    where
        F: std::future::Future<Output = Msg> + Send + 'static,
    {
        let tx = self.tx.clone();
        let ctx = ctx.clone();
        self.runtime.spawn(async move {
            let message = future.await;
            let _ = tx.send(message);
            ctx.request_repaint();
        });
    }

    fn refresh_now(&mut self) {
        let state = self.handle.state();
        self.last_state_revision = state.revision();
        let status = commands::get_status(state);
        let snapshot = state.snapshot();
        self.view.gaming.session_active = snapshot.connected && snapshot.session_gaming;
        let next_status = status_view(&status, &snapshot, self.view.lang);
        if next_status.state != self.view.status.state
            || next_status.server_id != self.view.status.server_id
            || next_status.mode != self.view.status.mode
        {
            self.view.stats.clear_connections();
            self.connections_generation = self.connections_generation.wrapping_add(1);
            self.connections_pending = false;
        }
        self.view.status = next_status;
        self.view.settings.connection_mode = snapshot.connection_mode;
        self.view.settings.ad_blocking = snapshot.preferences.ad_blocking_enabled;
        self.view.servers = server_rows(&snapshot);
        self.view.server_transports = snapshot
            .subscriptions
            .iter()
            .flat_map(|sub| sub.servers.iter())
            .map(|server| (server.id.clone(), model::transport_label(&server.protocol)))
            .collect();
        self.view.subscriptions = subscription_rows(&snapshot);
        self.view.extras.proxy.socks_port = status.socks_port;
        self.view.extras.proxy.http_port = status.http_port;
        self.view.extras.proxy.username = status.socks_username.clone();
        self.view.extras.proxy.password = status.socks_password.clone();
        self.view.extras.proxy.require_auth = status.require_socks_auth;
        self.view.extras.proxy.block_udp = status.block_socks_udp;
        self.view.extras.ua_override = snapshot.user_agent_override.clone();
        self.view.extras.sub_meta = snapshot
            .subscriptions
            .iter()
            .filter_map(|sub| {
                let desc = sub.meta.description.clone().unwrap_or_default();
                let support = sub.meta.support_url.clone();
                let website = sub.meta.website_url.clone();
                if desc.is_empty() && support.is_none() && website.is_none() {
                    None
                } else {
                    Some((
                        sub.url.clone(),
                        model::SubMeta {
                            description: desc,
                            support_url: support,
                            website_url: website,
                        },
                    ))
                }
            })
            .collect();
        let od = nimbo_desktop_core::on_demand::get_on_demand(state);
        self.view.extras.on_demand.supported = od.supported;
        self.view.extras.on_demand.phase = od.phase;
        self.view.extras.on_demand.paused = od.paused;
        self.view.extras.on_demand.target_name = od.target_name;
        if !self.view.extras.on_demand.loaded {
            self.view.extras.on_demand.loaded = true;
            self.view.extras.on_demand.ssids = od.settings.trusted_ssids.join("\n");
            self.view.extras.on_demand.draft = od.settings;
        }
        self.view.routing_active = snapshot.active_routing_profile.clone();
        self.view.about.build = option_env!("NIMBO_GIT_SHA").unwrap_or("dev").to_owned();
        let bs = nimbo_desktop_core::dpi_bypass::current_status(state);
        self.view.bypass = model::BypassView {
            active: bs.active,
            running_standalone: bs.running_standalone,
            zapret_installed: bs.zapret_installed,
            zapret2_installed: bs.zapret2_installed,
            zapret2_strategy: bs.zapret2_strategy,
            telegram_running: bs.telegram_running,
            strategy_id: bs.strategy_id,
            busy: self.view.bypass.busy,
        };
        self.track_session(status.connected_at);
    }

    fn reload_mihomo(&mut self) {
        let value = nimbo_desktop_core::mihomo_runtime::get_core_profiles(self.handle.state());
        self.view.mihomo.preferred_core = value
            .get("preferred_core")
            .and_then(|value| value.as_str())
            .unwrap_or("auto")
            .to_owned();
        let active = value
            .get("active_profile_id")
            .and_then(|value| value.as_str())
            .map(str::to_owned);
        let raw_profiles = value
            .get("profiles")
            .and_then(|value| value.as_array())
            .cloned()
            .unwrap_or_default();
        self.view.mihomo.profiles = raw_profiles
            .iter()
            .filter_map(|profile| {
                let id = profile.get("id")?.as_str()?.to_owned();
                let name = profile.get("name")?.as_str()?.to_owned();
                let kind = profile
                    .get("kind")
                    .and_then(|value| value.as_str())
                    .unwrap_or("mihomo_yaml")
                    .replace('_', " ");
                let revision = profile
                    .get("revision")
                    .and_then(|value| value.as_u64())
                    .unwrap_or(0);
                let inspection = profile.get("inspection");
                let issues = inspection
                    .and_then(|value| value.get("issues"))
                    .and_then(|value| value.as_array())
                    .map(|issues| issues.len())
                    .unwrap_or(0);
                let validated = inspection
                    .and_then(|value| value.get("native_validated"))
                    .and_then(|value| value.as_bool())
                    .unwrap_or(false);
                Some(model::MihomoProfileRow {
                    active: active.as_deref() == Some(id.as_str()),
                    id,
                    name,
                    kind,
                    revision,
                    issues,
                    validated,
                })
            })
            .collect();

        let target_profile = active
            .as_deref()
            .and_then(|aid| {
                raw_profiles
                    .iter()
                    .find(|p| p.get("id").and_then(|v| v.as_str()) == Some(aid))
            })
            .or_else(|| raw_profiles.first());
        let mut parsed_groups = Vec::new();
        if let Some(p) = target_profile {
            let pid = p
                .get("id")
                .and_then(|v| v.as_str())
                .unwrap_or_default()
                .to_owned();
            let selections = p.get("selections").and_then(|v| v.as_object());
            if let Some(groups) = p
                .pointer("/inspection/graph/groups")
                .and_then(|v| v.as_array())
            {
                for g in groups {
                    if g.get("hidden").and_then(|v| v.as_bool()) == Some(true) {
                        continue;
                    }
                    let Some(gname) = g.get("name").and_then(|v| v.as_str()) else {
                        continue;
                    };
                    let gtype = g
                        .get("type")
                        .and_then(|v| v.as_str())
                        .unwrap_or("select")
                        .to_owned();
                    let mut choices: Vec<String> = g
                        .get("proxies")
                        .and_then(|v| v.as_array())
                        .map(|arr| {
                            arr.iter()
                                .filter_map(|x| x.as_str().map(str::to_owned))
                                .collect()
                        })
                        .unwrap_or_default();
                    let current = selections
                        .and_then(|m| m.get(gname))
                        .and_then(|v| v.as_str())
                        .map(str::to_owned)
                        .or_else(|| choices.first().cloned());
                    if choices.is_empty() {
                        if let Some(c) = &current {
                            choices.push(c.clone());
                        }
                    }
                    parsed_groups.push(model::MihomoGroupRow {
                        profile_id: pid.clone(),
                        group: gname.to_owned(),
                        kind: gtype,
                        current,
                        choices,
                    });
                }
            }
        }
        if !parsed_groups.is_empty() {
            self.view.mihomo.groups = parsed_groups;
            if self.view.mihomo.active_group_index >= self.view.mihomo.groups.len() {
                self.view.mihomo.active_group_index = 0;
            }
        } else {
            self.view.mihomo.groups.clear();
            self.view.mihomo.active_group_index = 0;
        }
        self.view.mihomo.loaded = true;
    }

    fn reload_routing(&mut self) {
        let list = commands::list_routing_profiles(self.handle.state());
        let active = list.active.clone();
        self.view.routing_active = active.clone();
        self.view.routing = list
            .profiles
            .into_iter()
            .map(|profile| RoutingRow {
                active: profile.id == active,
                id: profile.id,
                name: profile.name,
                description: profile.description,
                builtin: profile.builtin,
                rules: profile.rules_count,
                action: profile.action,
                strategy: profile.strategy,
            })
            .collect();
    }

    fn reload_modules(&mut self) {
        self.view.modules = commands::list_routing_modules(self.handle.state())
            .into_iter()
            .map(|module| ModuleRow {
                rules: module
                    .text
                    .lines()
                    .filter(|line| !line.trim().is_empty())
                    .count(),
                id: module.id,
                name: module.name,
                enabled: module.enabled,
                text: module.text,
            })
            .collect();
    }

    fn reload_app_rules(&mut self) {
        self.view.app_rules = commands::list_app_proxy_rules(self.handle.state())
            .into_iter()
            .map(|rule| AppRuleRow {
                id: rule.id,
                name: rule.name,
                path: rule.executable_path,
                proxy: matches!(rule.mode, nimbo_desktop_core::state::AppProxyMode::Proxy),
                enabled: rule.enabled,
            })
            .collect();
    }

    fn reload_sync_devices(&mut self) {
        self.view.sync_devices = cross_sync::cross_sync_list_devices(self.handle.state())
            .into_iter()
            .map(sync_device_row)
            .collect();
    }

    /// Copies the core pairing session into the sync page view (React `setSession`).
    fn apply_sync_session(&mut self, session: cross_sync::SyncSessionView) {
        let live = matches!(
            session.state.as_str(),
            "showing_qr"
                | "awaiting_approval"
                | "paired"
                | "awaiting_import_confirmation"
                | "export_authorized"
                | "completed"
        );
        let finished_now = session.state == "completed"
            && self.view.sync_pair_state.as_deref() != Some("completed");
        if finished_now {
            // React refreshes every subscription the import added.
            if let Some(result) = &session.result {
                for url in &result.added_subscriptions {
                    self.actions.push(Action::RefreshSub(url.clone()));
                }
            }
        }
        let view = &mut self.view;
        view.sync_pair_state = Some(session.state.clone());
        view.sync_pair_code = if live { session.comparison_code } else { None };
        let remote = session.remote_device.map(|fallback| {
            let info = session.remote_device_info.unwrap_or_default();
            model::SyncRemoteView {
                name: if info.name.is_empty() {
                    fallback
                } else {
                    info.name
                },
                platform: if info.platform.is_empty() {
                    "android".into()
                } else {
                    info.platform
                },
                os: [Some(info.os_name), info.os_version]
                    .into_iter()
                    .flatten()
                    .filter(|part| !part.is_empty())
                    .collect::<Vec<_>>()
                    .join(" "),
                app_version: info.app_version.unwrap_or_default(),
                architecture: info.architecture.unwrap_or_default(),
                subscriptions: session
                    .remote_inventory
                    .as_ref()
                    .map_or(0, |inventory| inventory.subscriptions as u32),
                subscription_names: session.remote_subscriptions,
            }
        });
        let pairing = &mut view.sync_session;
        pairing.qr_payload = if live { session.qr_payload } else { None };
        pairing.expires_at_ms = session.expires_at_ms;
        pairing.remote = remote;
        pairing.error = session.error;
        pairing.added_subscriptions = session
            .result
            .map_or(0, |result| result.added_subscriptions.len());
        view.sync_devices = session.devices.into_iter().map(sync_device_row).collect();
    }

    /// React polls traffic every second while connected (speed history, session
    /// totals for the history) and connections every 3 s (per-app estimate); the
    /// Statistics screen additionally refreshes its open tab.
    fn poll_stats(&mut self, now: Instant, ctx: &egui::Context) {
        let connected = self.view.status.state == ConnState::Connected;
        let on_stats = self.view.screen == Screen::Statistics && !self.tray_economizing;
        let period = if self.tray_economizing {
            Duration::from_secs(5)
        } else if connected {
            Duration::from_secs(1)
        } else {
            Duration::from_secs(2)
        };
        if !(connected || on_stats) || now.duration_since(self.last_stats) < period {
            return;
        }
        self.last_stats = now;
        self.stats_ticks = self.stats_ticks.wrapping_add(1);
        self.refresh_stats(ctx);
        let tab = on_stats.then_some(self.view.stats_tab);
        if tab == Some(model::StatsTab::Connections) {
            self.reload_stats_rules();
        }
        if connected
            && (tab == Some(model::StatsTab::Connections) || self.stats_ticks.is_multiple_of(3))
        {
            self.refresh_connections(ctx);
        }
        if tab == Some(model::StatsTab::Logs) {
            self.refresh_logs();
        }
    }

    /// Rules of the active routing profile, flattened like React's `rules` memo.
    fn reload_stats_rules(&mut self) {
        let state = self.handle.state();
        let active = commands::list_routing_profiles(state).active;
        self.view.stats.rules = commands::get_routing_profile(state, active)
            .map(|profile| stats_rules(&profile))
            .unwrap_or_default();
        self.view.stats.rules_loaded = true;
    }

    /// `applyTarget` of `Connections.tsx`: move `raw` into the chosen list of the
    /// active routing profile (or drop it), save, and reconnect if connected.
    fn route_target(&mut self, raw: &str, action: Option<model::RuleAction>, ctx: &egui::Context) {
        let lang = self.view.lang;
        let Some((target, ip)) = model::normalize_rule_target(raw) else {
            self.view.push_toast(
                lang.tr(
                    "Введите домен, IP или geo/geosite правило.",
                    "Enter a domain, IP, or geo/geosite rule.",
                ),
                ToastKind::Error,
            );
            return;
        };
        let state = self.handle.state();
        let active = commands::list_routing_profiles(state).active;
        let result = commands::get_routing_profile(state, active).and_then(|mut profile| {
            for list in [
                &mut profile.block_domains,
                &mut profile.block_ips,
                &mut profile.proxy_domains,
                &mut profile.proxy_ips,
                &mut profile.direct_domains,
                &mut profile.direct_ips,
            ] {
                list.retain(|item| item != &target);
            }
            if let Some(action) = action {
                let list = match (action, ip) {
                    (model::RuleAction::Block, false) => &mut profile.block_domains,
                    (model::RuleAction::Block, true) => &mut profile.block_ips,
                    (model::RuleAction::Proxy, false) => &mut profile.proxy_domains,
                    (model::RuleAction::Proxy, true) => &mut profile.proxy_ips,
                    (model::RuleAction::Direct, false) => &mut profile.direct_domains,
                    (model::RuleAction::Direct, true) => &mut profile.direct_ips,
                };
                list.push(target.clone());
            }
            commands::update_routing_profile(state, profile)
        });
        match result {
            Ok(profile) => {
                self.view.stats.rules = stats_rules(&profile);
                self.view.stats.rules_loaded = true;
                self.reload_routing();
                self.view.push_toast(
                    if action.is_some() {
                        lang.tr("Правило сохранено", "Rule saved")
                    } else {
                        lang.tr("Правило удалено", "Rule removed")
                    },
                    ToastKind::Info,
                );
                self.reapply_if_connected(ctx);
            }
            Err(error) => screens::backend_error(&mut self.view, error),
        }
    }

    /// `applyProcessRule` of `Connections.tsx`: upsert a per-app rule by executable.
    fn route_process(&mut self, path: &str, name: &str, proxy: bool, ctx: &egui::Context) {
        let lang = self.view.lang;
        let path = path.trim();
        if path.is_empty() {
            self.view.push_toast(
                lang.tr(
                    "Windows не сообщил путь процесса — правило приложения создать нельзя.",
                    "Windows did not report the process path, so an app rule cannot be created.",
                ),
                ToastKind::Error,
            );
            return;
        }
        let key = |value: &str| {
            let normalized = value.trim().replace('\\', "/").to_lowercase();
            normalized
                .rsplit('/')
                .find(|part| !part.is_empty())
                .map(str::to_owned)
                .unwrap_or(normalized)
        };
        let wanted = key(path);
        let state = self.handle.state();
        let mut rules = commands::list_app_proxy_rules(state);
        let id = rules
            .iter()
            .find(|rule| key(&rule.executable_path) == wanted)
            .map(|rule| rule.id.clone())
            .unwrap_or_else(|| format!("{}-{}", now_secs() * 1000, rules.len()));
        rules.retain(|rule| key(&rule.executable_path) != wanted);
        rules.push(AppProxyRule {
            id,
            name: name.to_owned(),
            executable_path: path.to_owned(),
            mode: if proxy {
                nimbo_desktop_core::state::AppProxyMode::Proxy
            } else {
                nimbo_desktop_core::state::AppProxyMode::Direct
            },
            enabled: true,
        });
        match commands::set_app_proxy_rules(state, rules) {
            Ok(_) => {
                self.reload_app_rules();
                self.view.push_toast(
                    lang.tr("Правило приложения применено.", "App rule applied."),
                    ToastKind::Info,
                );
                self.reapply_if_connected(ctx);
            }
            Err(error) => screens::backend_error(&mut self.view, error),
        }
    }

    fn reapply_if_connected(&mut self, ctx: &egui::Context) {
        if self.view.status.state != ConnState::Connected || self.view.status.server_id.is_none() {
            return;
        }
        self.view.push_toast(
            self.view
                .lang
                .tr("Переподключаем туннель...", "Reconnecting the tunnel..."),
            ToastKind::Info,
        );
        let handle = self.handle.clone();
        self.spawn(ctx, async move {
            Msg::Done(
                commands::reapply_runtime_config(handle.clone(), handle.state())
                    .await
                    .map(|_| None),
            )
        });
    }

    /// Port of the React store's session bookkeeping (`sessionStartedAt` resets and
    /// `closeSession`): runs after every status refresh.
    fn track_session(&mut self, connected_at: Option<u64>) {
        let connected = self.view.status.state == ConnState::Connected;
        let started = if connected {
            connected_at.map(|secs| secs * 1000)
        } else {
            None
        };
        let status = &self.view.status;
        let stats = &mut self.view.stats;
        if connected {
            stats.session_server = Some((
                status.server_id.clone(),
                status.server_name.clone().unwrap_or_default(),
                status.ping_ms,
            ));
        }
        if started == stats.session_started_ms {
            return;
        }
        if let Some(previous) = stats.session_started_ms {
            close_session(stats, previous, now_secs() * 1000);
        }
        stats.session_started_ms = started;
        stats.session_last = None;
        stats.speed_history.clear();
        stats.app_traffic.clear();
        stats.app_traffic_mark = (0, 0);
    }

    fn refresh_stats(&self, ctx: &egui::Context) {
        let handle = self.handle.clone();
        self.spawn(ctx, async move {
            match commands::get_traffic_stats(handle.clone(), handle.state()).await {
                Ok(stats) => Msg::Stats(Ok(stats)),
                Err(error) => Msg::Stats(Err(error)),
            }
        });
    }

    fn refresh_connections(&mut self, ctx: &egui::Context) {
        if self.connections_pending {
            return;
        }
        self.connections_pending = true;
        let generation = self.connections_generation;
        let handle = self.handle.clone();
        self.spawn(ctx, async move {
            Msg::Connections(
                generation,
                commands::list_active_connections(handle.state()).await,
            )
        });
    }

    fn refresh_logs(&mut self) {
        self.view.stats.logs = commands::get_tunnel_logs(Some(200))
            .unwrap_or_default()
            .into_iter()
            .map(|entry| LogRow {
                source: entry.source,
                level: entry.level,
                time: entry.timestamp.unwrap_or_default(),
                message: entry.message,
            })
            .collect();
    }

    fn load_installed_apps(&self, ctx: &egui::Context) {
        let tx = self.tx.clone();
        let ctx = ctx.clone();
        self.runtime.spawn(async move {
            let apps = tokio::task::spawn_blocking(commands::list_installed_apps)
                .await
                .unwrap_or_default();
            let _ = tx.send(Msg::Apps(apps));
            ctx.request_repaint();
        });
    }

    fn add_app_rule(&mut self, path: &str) {
        let mut rules = self.handle.state().snapshot().app_proxy_rules;
        if rules
            .iter()
            .any(|rule| rule.executable_path.eq_ignore_ascii_case(path))
        {
            self.view.push_toast(
                self.view
                    .lang
                    .tr("Приложение уже в списке", "The app is already listed"),
                ToastKind::Info,
            );
            return;
        }
        let name = std::path::Path::new(path)
            .file_stem()
            .map(|value| value.to_string_lossy().to_string())
            .filter(|value| !value.trim().is_empty())
            .unwrap_or_else(|| path.to_owned());
        rules.push(AppProxyRule {
            id: format!("app-{}", news::now_epoch_millis()),
            name,
            executable_path: path.to_owned(),
            mode: if self.view.apps_bypass {
                nimbo_desktop_core::state::AppProxyMode::Direct
            } else {
                nimbo_desktop_core::state::AppProxyMode::Proxy
            },
            enabled: true,
        });
        match commands::set_app_proxy_rules(self.handle.state(), rules) {
            Ok(_) => {
                self.reload_app_rules();
                self.view.push_toast(
                    self.view.lang.tr("Приложение добавлено", "App added"),
                    ToastKind::Success,
                );
            }
            Err(error) => screens::backend_error(&mut self.view, error),
        }
    }

    fn apply_preferences(&mut self, prefs: AppPreferences, ctx: &egui::Context) {
        self.prefs = prefs;
        self.view
            .bypass
            .strategy_id
            .clone_from(&self.prefs.bypass_strategy);
        let snapshot = self.handle.state().snapshot();
        let theme = resolve_theme(&self.prefs, ctx.system_theme());
        let lang = Lang::resolve(self.prefs.language);
        let helper_installed = self.view.settings.helper_installed;
        let helper_running = self.view.settings.helper_running;
        let tun_ready = self.view.settings.tun_ready;
        let tun_message = self.view.settings.tun_message.clone();
        self.view.settings =
            model::settings_from(&self.prefs, core_pref(&snapshot), snapshot.connection_mode);
        self.view.settings.helper_installed = helper_installed;
        self.view.settings.helper_running = helper_running;
        self.view.settings.tun_ready = tun_ready;
        self.view.settings.tun_message = tun_message;
        self.view.theme = theme.clone();
        self.view.lang = lang;
        self.view.new_year_hint = theme::seasonal_hint_visible(
            news::now_epoch_millis(),
            self.prefs.seasonal_theme == "new_year",
            self.hint_dismissed,
        );
        theme::set_display_font(self.prefs.display_font);
        theme::apply(ctx, &theme);
        let _ = self.handle.refresh_tray();
    }

    fn refresh_news(&mut self, ctx: &egui::Context, force: bool) {
        if self.news_inflight {
            return;
        }
        self.news_inflight = true;
        self.view.about.loading = true;
        self.view.about.error = None;
        self.view.busy = Some(Busy::News);
        let handle = self.handle.clone();
        let agent = if self.view.about.user_agent.is_empty() {
            "Nimbo".to_owned()
        } else {
            self.view.about.user_agent.clone()
        };
        self.spawn(ctx, async move {
            let snapshot = news::load_project_news(
                &handle,
                news::now_epoch_millis(),
                force,
                NEWS_FALLBACK,
                &agent,
            )
            .await;
            Msg::News(snapshot)
        });
    }

    fn ping(&mut self, ids: Vec<String>, ctx: &egui::Context) -> bool {
        if ids.is_empty() {
            return false;
        }
        self.view.ping_progress = Some((0, ids.len()));
        self.view.busy = Some(Busy::Ping);
        let handle = self.handle.clone();
        let tx = self.tx.clone();
        let ui_ctx = ctx.clone();
        self.spawn(ctx, async move {
            let result = commands::ping_servers_with_progress(
                handle.clone(),
                handle.state(),
                ids,
                move |ping| {
                    let _ = tx.send(Msg::PingProgress(ping));
                    ui_ctx.request_repaint();
                },
            )
            .await;
            Msg::Pings(result)
        });
        true
    }

    fn tray_snapshot(&self, ctx: &egui::Context) -> tray::TraySnapshot {
        let favs = screens::profiles::favorites(ctx);
        let recent = screens::profiles::recent_servers(ctx);
        let quick_servers = tray::select_tray_quick_servers(
            &self.view.servers,
            &favs,
            &recent,
            &self.view.settings.latency_protocol,
            &self.view.settings.prefs.latency_display_format,
            5,
        );
        tray::TraySnapshot {
            lang: self.view.lang,
            connected: self.view.status.state == ConnState::Connected,
            active_label: self.view.status.server_name.clone(),
            quick_servers,
        }
    }

    fn connect(&mut self, id: String, ctx: &egui::Context) {
        self.connect_with_gaming(id, ctx, false);
    }

    fn connect_with_gaming(&mut self, id: String, ctx: &egui::Context, gaming: bool) {
        self.failover_failures = 0;
        screens::profiles::record_recent_server(ctx, &id);
        if let Some(row) = self.view.servers.iter().find(|row| row.id == id) {
            self.view.status.state = ConnState::Connecting;
            self.view.status.server_id = Some(id.clone());
            self.view.status.server_name = Some(row.name.clone());
            self.view.status.protocol = Some(row.protocol.clone());
        }
        self.view.busy = Some(Busy::Connect);
        let lang = self.view.lang;
        let handle = self.handle.clone();
        self.spawn(ctx, async move {
            let result =
                commands::connect_server_with_gaming(handle.clone(), handle.state(), id, gaming)
                    .await;
            match result {
                Ok(_) => Msg::Done(Ok(Some(Toast::success(lang.tr("Подключено", "Connected"))))),
                Err(error) => Msg::Done(Err(error)),
            }
        });
    }

    fn disconnect(&mut self, ctx: &egui::Context) {
        self.view.busy = Some(Busy::Connect);
        let lang = self.view.lang;
        let handle = self.handle.clone();
        self.spawn(ctx, async move {
            let result = commands::disconnect_server(handle.clone(), handle.state()).await;
            match result {
                Ok(_) => Msg::Done(Ok(Some(Toast::info(lang.tr("Отключено", "Disconnected"))))),
                Err(error) => Msg::Done(Err(error)),
            }
        });
    }

    fn toggle_connection(&mut self, ctx: &egui::Context) {
        match self.view.status.state {
            ConnState::Connected | ConnState::Connecting => self.disconnect(ctx),
            _ => {
                let target = self
                    .view
                    .status
                    .server_id
                    .clone()
                    .or_else(|| self.view.servers.first().map(|row| row.id.clone()));
                match target {
                    Some(id) => self.connect(id, ctx),
                    None => {
                        self.view.screen = Screen::Profiles;
                        self.view.push_toast(
                            self.view
                                .lang
                                .tr("Сначала добавьте подписку", "Add a subscription first"),
                            ToastKind::Info,
                        );
                    }
                }
            }
        }
    }

    fn update_tray_economy(&mut self, ctx: &egui::Context, now: Instant) {
        if !cfg!(windows) || !self.prefs.tray_economy_mode || !self.platform.window_in_tray() {
            if self.tray_economizing {
                self.last_stats = now - Duration::from_secs(5);
            }
            self.tray_hidden_since = None;
            self.tray_economizing = false;
            return;
        }
        let hidden_since = *self.tray_hidden_since.get_or_insert(now);
        if self.tray_economizing || now.duration_since(hidden_since) < Duration::from_secs(30) {
            return;
        }
        self.tray_economizing = true;
        ctx.forget_all_images();
        ctx.clear_animations();
        ctx.memory_mut(|memory| memory.caches = Default::default());
        #[cfg(windows)]
        // The current process owns this pseudo-handle. The tunnel runtime stays alive.
        unsafe {
            use windows_sys::Win32::System::{
                ProcessStatus::EmptyWorkingSet, Threading::GetCurrentProcess,
            };
            EmptyWorkingSet(GetCurrentProcess());
        }
    }

    fn pump(&mut self, ctx: &egui::Context) {
        for event in tray::poll_events() {
            match event {
                TrayEvent::Show => self.platform.show_main_window(),
                TrayEvent::Toggle => self.actions.push(Action::ToggleConnection),
                TrayEvent::ConnectServer(id) => self.actions.push(Action::ConnectServer(id)),
                TrayEvent::PingAll => self.actions.push(Action::PingAll),
                TrayEvent::Quit => {
                    self.handle.exit(0);
                }
            }
        }

        while let Ok(message) = self.rx.try_recv() {
            self.apply_message(message, ctx);
        }

        let now = Instant::now();
        self.update_tray_economy(ctx, now);
        if now.duration_since(self.last_status) >= Duration::from_secs(1) {
            self.last_status = now;
            let state = self.handle.state();
            let rev = state.revision();
            if self.view.bypass.zapret2_strategy.is_some() && !self.view.bypass.busy {
                let (running, strategy, telegram) =
                    nimbo_desktop_core::dpi_bypass::standalone_status(state);
                self.view.bypass.active = strategy.is_some();
                self.view.bypass.running_standalone = running;
                self.view.bypass.zapret2_strategy = strategy;
                self.view.bypass.telegram_running = telegram;
            }
            if rev != self.last_state_revision {
                self.refresh_now();
            } else if self.view.status.state == ConnState::Connected {
                let connected_at = state.read(|s| s.connected_at);
                self.view.status.uptime_secs = connected_at
                    .map(|started| now_secs().saturating_sub(started))
                    .filter(|seconds| *seconds > 0);
            }
            if self.view.screen == Screen::Home && !self.view.mihomo.busy && !self.tray_economizing
            {
                if let Some((pid, sid)) =
                    nimbo_desktop_core::mihomo_runtime::active_mihomo_session_info(
                        self.handle.state(),
                    )
                {
                    let handle = self.handle.clone();
                    let p = pid.clone();
                    self.spawn(ctx, async move {
                        let res = nimbo_desktop_core::mihomo_runtime::mihomo_snapshot(
                            handle.state(),
                            pid,
                            sid,
                        )
                        .await;
                        Msg::MihomoSnapshot(p, res)
                    });
                }
            }
        }
        #[cfg(windows)]
        if let Some(id) = screens::gaming::auto_route(&mut self.view, ctx, now) {
            self.connect_with_gaming(id, ctx, true);
        }
        self.poll_stats(now, ctx);
        let gaming = &mut self.view.gaming;
        let route = (self.view.screen == Screen::Gaming
            && !self.tray_economizing
            && gaming.monitor
            && self.view.status.state == ConnState::Connected
            && self.view.status.mode.uses_tun())
        .then(|| self.view.status.server_id.clone())
        .flatten();
        if gaming.route != route {
            gaming.live.clear();
            gaming.next_probe = None;
            gaming.live_generation += 1;
            gaming.live_error = false;
            gaming.route = route;
        }
        if gaming.route.is_some() && gaming.next_probe.is_none_or(|next| now >= next) {
            let epoch = gaming.live_generation;
            gaming.next_probe = Some(now + Duration::from_secs(4));
            self.spawn(ctx, async move {
                Msg::GameLive(epoch, nimbo_desktop_core::gaming::live_probe().await)
            });
        }
        if self.view.remote.is_some()
            && now.duration_since(self.last_remote_tick) >= Duration::from_millis(250)
        {
            self.last_remote_tick = now;
            self.view.remote = self.sync.remote_active();
            if let Some((id, _)) = &self.view.remote {
                if !self
                    .handle
                    .state()
                    .read(|s| s.paired_devices.iter().any(|d| &d.device_id == id))
                {
                    self.sync.set_remote(None);
                    self.view.remote = None;
                }
            }
            let status = cross_sync::RemoteStatus {
                connected: self.view.status.state == ConnState::Connected,
                busy: self.view.busy.is_some()
                    || self.view.status.state == ConnState::Connecting
                    || self.view.gaming.cancel.is_some(),
                current: self.view.status.server_id.clone(),
                servers: self
                    .view
                    .servers
                    .iter()
                    .take(500)
                    .enumerate()
                    .map(|(i, row)| {
                        let name = if row.name.contains("://")
                            || row.name.contains('@')
                            || row.name.contains('?')
                        {
                            format!("Server {}", i + 1)
                        } else {
                            row.name
                                .chars()
                                .filter(|c| !c.is_control())
                                .take(72)
                                .collect()
                        };
                        (row.id.clone(), name)
                    })
                    .collect(),
            };
            if let Some(cmd) = self.sync.remote_tick(status) {
                self.view
                    .push_toast("Nimbo Remote".to_string(), ToastKind::Info);
                match cmd {
                    cross_sync::RemoteCommand::Connect(id) => self.connect(id, ctx),
                    cross_sync::RemoteCommand::Disconnect => self.disconnect(ctx),
                }
            }
        }
        if self.view.screen == Screen::Sync
            && now.duration_since(self.last_sync_poll) >= Duration::from_millis(800)
        {
            self.last_sync_poll = now;
            let session = cross_sync::cross_sync_status(self.handle.state(), &self.sync);
            self.apply_sync_session(session);
        }
        if now.duration_since(self.last_sub_auto_check) >= Duration::from_secs(60) {
            self.last_sub_auto_check = now;
            if self.view.status.state == ConnState::Disconnected && self.view.busy.is_none() {
                let now_unix = now_secs() as i64;
                let global_hours = self.prefs.subscriptions_update_interval_hours;
                let auto_enabled = self.prefs.subscriptions_auto_update;
                let due_urls: Vec<String> = self
                    .view
                    .subscriptions
                    .iter()
                    .filter(|sub| {
                        let lower = sub.url.to_ascii_lowercase();
                        lower.starts_with("http://") || lower.starts_with("https://")
                    })
                    .filter(|sub| {
                        let interval_secs = sub
                            .interval_minutes
                            .filter(|&m| m > 0)
                            .map(|m| m as i64 * 60)
                            .or_else(|| {
                                if auto_enabled && global_hours > 0 {
                                    Some(global_hours as i64 * 3600)
                                } else {
                                    None
                                }
                            });
                        let Some(interval) = interval_secs else {
                            return false;
                        };
                        let fetched_secs = if sub.fetched_at_ms > 10_000_000_000 {
                            sub.fetched_at_ms / 1000
                        } else {
                            sub.fetched_at_ms
                        };
                        now_unix.saturating_sub(fetched_secs) >= interval
                    })
                    .filter(|sub| !self.auto_refresh_in_flight.contains(&sub.url))
                    .filter(|sub| {
                        self.last_auto_refresh_attempt
                            .get(&sub.url)
                            .is_none_or(|prev| {
                                now.duration_since(*prev) >= Duration::from_secs(600)
                            })
                    })
                    .map(|sub| sub.url.clone())
                    .collect();
                for url in due_urls {
                    self.auto_refresh_in_flight.insert(url.clone());
                    self.last_auto_refresh_attempt.insert(url.clone(), now);
                    let handle = self.handle.clone();
                    self.spawn(ctx, async move {
                        let res = commands::refresh_subscription(handle.state(), url.clone())
                            .await
                            .map(|_| ());
                        Msg::SilentSubDone(url, res)
                    });
                }
            }
        }
        if self.view.status.state == ConnState::Connected
            && self.prefs.connection_auto_failover
            && self.view.busy.is_none()
            && !self.view.mihomo.profiles.iter().any(|p| p.active)
            && now.duration_since(self.last_failover_check) >= Duration::from_secs(20)
        {
            self.last_failover_check = now;
            let handle = self.handle.clone();
            self.spawn(ctx, async move {
                let ok =
                    nimbo_desktop_core::network_check::probe_active_proxy_health(handle.state())
                        .await;
                Msg::FailoverProbe(ok)
            });
        }
        self.view.prune_toasts(Duration::from_millis(3900));
    }

    fn apply_message(&mut self, message: Msg, ctx: &egui::Context) {
        match message {
            Msg::Done(result) => {
                self.view.busy = None;
                self.refresh_now();
                match result {
                    Ok(Some(toast)) => {
                        self.view.notify(
                            notif_kind(toast.kind),
                            toast.text.clone(),
                            news::now_epoch_millis(),
                        );
                        self.view.push_toast(toast.text, toast.kind)
                    }
                    Ok(None) => {}
                    Err(error) => {
                        self.view.status.state = if self.handle.state().snapshot().connected {
                            ConnState::Connected
                        } else {
                            ConnState::Disconnected
                        };
                        screens::backend_error(&mut self.view, error);
                    }
                }
            }
            Msg::WarpDone(result) => {
                self.view.library.warp_busy = false;
                self.view.library.warp_consent = false;
                self.reload_mihomo();
                match result {
                    Ok(()) => {
                        self.view.library.warp_dialog = false;
                        self.view.show_add_sub = false;
                        if self.view.screen == Screen::Profiles
                            || self.view.screen == Screen::Servers
                        {
                            self.handle_action(Action::Navigate(Screen::Mihomo), ctx);
                        }
                        let msg = self.view.lang.tr(
                            "WARP добавлен в профили Mihomo",
                            "WARP added to Mihomo profiles",
                        );
                        self.view.push_toast(msg, model::ToastKind::Success);
                    }
                    Err(error) => screens::backend_error(&mut self.view, error),
                }
            }
            Msg::ComparisonMeasured(run, mut report) => {
                let lib = &mut self.view.library;
                if run == lib.speed_run && lib.speed_pending.first() == Some(&report.server_id) {
                    lib.speed_pending.remove(0);
                    report.exit_ip = None;
                    lib.measurements.insert(report.server_id.clone(), report);
                    self.measure_next_server(ctx);
                }
            }
            Msg::ServerInspected(server_id, result) => {
                if let Some(inspector) = &mut self.view.extras.server_inspector {
                    if inspector.meta.id == server_id {
                        inspector.testing = false;
                        match result {
                            Ok(report) => {
                                inspector.error = report.error.clone();
                                inspector.report = Some(report);
                            }
                            Err(err) => {
                                inspector.error = Some(err);
                            }
                        }
                    }
                }
            }
            Msg::FailoverProbe(ok) => {
                if ok {
                    self.failover_failures = 0;
                    return;
                }
                if self.view.status.state != ConnState::Connected
                    || !self.prefs.connection_auto_failover
                    || self.view.busy.is_some()
                {
                    return;
                }
                self.failover_failures = self.failover_failures.saturating_add(1);
                if self.failover_failures < 3 {
                    return;
                }
                self.failover_failures = 0;
                let Some(current_id) = self.view.status.server_id.clone() else {
                    return;
                };
                let now = Instant::now();
                self.failover_failed_ids
                    .retain(|_, ts| now.duration_since(*ts) < Duration::from_secs(60));
                self.failover_failed_ids.insert(current_id.clone(), now);
                let current_row = self.view.servers.iter().find(|s| s.id == current_id);
                let current_sub = current_row
                    .map(|s| s.subscription_url.as_str())
                    .unwrap_or("");
                let current_name = current_row.map(|s| s.name.as_str()).unwrap_or("");
                let candidates: Vec<(String, String, String, Option<u64>)> = self
                    .view
                    .servers
                    .iter()
                    .map(|s| {
                        (
                            s.id.clone(),
                            s.subscription_url.clone(),
                            s.name.clone(),
                            s.ping_ms,
                        )
                    })
                    .collect();
                let favs = screens::profiles::favorites(ctx);
                let failed_set: std::collections::HashSet<String> =
                    self.failover_failed_ids.keys().cloned().collect();
                if let Some(next_id) = nimbo_desktop_core::recovery_policy::pick_failover_candidate(
                    &current_id,
                    current_sub,
                    current_name,
                    &candidates,
                    &favs,
                    &failed_set,
                ) {
                    let next_name = self
                        .view
                        .servers
                        .iter()
                        .find(|s| s.id == next_id)
                        .map(|s| s.name.clone())
                        .unwrap_or_else(|| next_id.clone());
                    let msg = if self.view.lang.is_ru() {
                        format!("Сервер не отвечает — переключено на {next_name}")
                    } else {
                        format!("Server unresponsive — switched to {next_name}")
                    };
                    self.view.push_toast(msg.clone(), ToastKind::Info);
                    self.view
                        .notify(NotificationKind::Activity, msg, news::now_epoch_millis());
                    self.connect_with_gaming(next_id, ctx, self.view.gaming.session_active);
                }
            }
            Msg::SyncSession(result) => {
                self.view.sync_session.busy = false;
                match result {
                    Ok(session) => self.apply_sync_session(session),
                    Err(error) => self.view.sync_session.error = Some(error),
                }
            }
            Msg::Stats(result) => match result {
                Ok(stats) => {
                    let connected = self.view.status.state == ConnState::Connected;
                    let mut next = stats_view(&stats, std::mem::take(&mut self.view.stats));
                    if !connected {
                        next.speed_history.clear();
                    } else if stats.session_available {
                        next.session_last = Some((stats.session_download, stats.session_upload));
                        if stats.speed_available {
                            next.speed_history.push(model::SpeedSample {
                                at_ms: now_secs() * 1000,
                                download: stats.download_speed,
                                upload: stats.upload_speed,
                            });
                            let extra = next
                                .speed_history
                                .len()
                                .saturating_sub(model::SPEED_HISTORY_LIMIT);
                            next.speed_history.drain(..extra);
                        }
                    }
                    self.view.stats = next;
                }
                // Background polls run on every screen; only surface errors here.
                Err(error) if self.view.screen == Screen::Statistics => {
                    screens::backend_error(&mut self.view, error)
                }
                Err(_) => {}
            },
            Msg::Mihomo(result) => {
                self.view.mihomo.busy = false;
                self.reload_mihomo();
                self.refresh_now();
                match result {
                    Ok(Some(toast)) => self.view.push_toast(toast.text, toast.kind),
                    Ok(None) => {}
                    Err(error) => {
                        self.view.mihomo.error = Some(error.clone());
                        screens::backend_error(&mut self.view, error);
                    }
                }
            }
            Msg::UpdateChecked(result) => {
                self.view.updates.checking = false;
                match result {
                    Ok(info) => self.view.updates.info = Some(info),
                    Err(error) => {
                        self.view.updates.error = Some(error);
                    }
                }
            }
            Msg::UpdateProgress(progress) => {
                self.view.updates.download_stage = Some(progress.stage);
                self.view.updates.download_bytes = progress.downloaded;
                self.view.updates.download_total = progress.total;
                self.view.updates.download_speed_bps = progress.speed_bps;
            }
            Msg::UpdateDownloaded(result) => {
                self.view.updates.downloading = false;
                self.update_cancel = None;
                match result {
                    Ok(path) => {
                        let path = path.display().to_string();
                        self.view.updates.download_stage =
                            Some(nimbo_desktop_core::updater::DownloadStage::Ready);
                        if self.view.updates.download_total > 0 {
                            self.view.updates.download_bytes = self.view.updates.download_total;
                        }
                        self.view.updates.download_speed_bps = 0;
                        self.view.updates.downloaded_path = Some(path.clone());
                        if let Err(error) = crate::platform::open_path(&path) {
                            self.view.updates.error = Some(error);
                        }
                    }
                    Err(error) => {
                        self.view.updates.download_stage = None;
                        self.view.updates.download_speed_bps = 0;
                        if error != nimbo_desktop_core::updater::DOWNLOAD_CANCELLED_ERR {
                            self.view.updates.error = Some(error);
                        }
                    }
                }
            }
            Msg::NetworkCheck(result) => {
                self.view.network_check.running = false;
                self.view.network_check.ran = true;
                match result {
                    Ok(report) => {
                        self.view.network_check.via_proxy = report.via_proxy;
                        self.view.network_check.items = report
                            .items
                            .into_iter()
                            .map(|item| model::NetworkCheckItemRow {
                                id: item.id,
                                group: item.group,
                                available: item.available,
                                elapsed_ms: item.elapsed_ms,
                                detail: item.detail,
                            })
                            .collect();
                    }
                    Err(error) => {
                        let message = self
                            .view
                            .lang
                            .tr(
                                "Проверка не удалась. Попробуйте ещё раз.",
                                "The check failed. Try again.",
                            )
                            .to_owned();
                        screens::backend_error(&mut self.view, error);
                        self.view.network_check.error = Some(message);
                    }
                }
            }
            Msg::GameLive(epoch, result) => {
                let game = &mut self.view.gaming;
                if game.live_generation == epoch {
                    let now = Instant::now();
                    game.live
                        .retain(|(at, _)| now.duration_since(*at) < Duration::from_secs(60));
                    game.live_error = result.is_err();
                    if let Ok(value) = result {
                        game.live.push((now, value))
                    }
                }
            }
            Msg::GameBaseline(run, report) => {
                let game = &mut self.view.gaming;
                if game.run == run && game.cancel.is_some() {
                    game.baseline = Some(report);
                }
            }
            Msg::GameSample(run, id, sample) => {
                let game = &mut self.view.gaming;
                if game.run == run && game.cancel.is_some() {
                    game.samples.insert(id, sample);
                }
            }
            Msg::GameEnd(run, result) => {
                let game = &mut self.view.gaming;
                if game.run == run {
                    game.cancel = None;
                    if let Err(e) = result {
                        game.error = Some(e);
                        game.samples.clear();
                    } else {
                        game.checked_at = Some(std::time::Instant::now());
                    }
                }
            }
            Msg::NetPing(result) => {
                self.view.extras.net_ping.running = false;
                match result {
                    Ok(report) => {
                        self.view.extras.net_ping.host = report.host;
                        self.view.extras.net_ping.via_proxy = report.via_proxy;
                        self.view.extras.net_ping.samples = report.samples;
                        self.view.extras.net_ping.error = None;
                    }
                    Err(error) => {
                        self.view.extras.net_ping.samples.clear();
                        self.view.extras.net_ping.error = Some(error);
                    }
                }
            }
            Msg::NetSpeedStage(run_id, stage, result) => {
                if run_id != self.view.extras.speed_run_id {
                    return;
                }
                match result {
                    Ok(value) => match stage {
                        "latency" => {
                            self.view.extras.net_speed.latency_ms = Some(value);
                            self.view.extras.net_speed.stage = "download".into();
                        }
                        "download" => {
                            self.view.extras.net_speed.download_mbps = Some(value);
                            self.view.extras.net_speed.stage = "upload".into();
                        }
                        "upload" => {
                            self.view.extras.net_speed.upload_mbps = Some(value);
                            self.view.extras.net_speed.stage = "done".into();
                            self.view.extras.net_speed.running = false;
                        }
                        _ => {}
                    },
                    Err(error) => {
                        self.view.extras.net_speed.running = false;
                        self.view.extras.net_speed.stage.clear();
                        self.view.extras.net_speed.error = Some(error);
                    }
                }
            }
            Msg::OnDemand(result) => {
                self.view.extras.on_demand.saving = false;
                match result {
                    Ok(status) => {
                        self.view.extras.on_demand.supported = status.supported;
                        self.view.extras.on_demand.phase = status.phase;
                        self.view.extras.on_demand.paused = status.paused;
                        self.view.extras.on_demand.target_name = status.target_name;
                        self.view.extras.on_demand.ssids = status.settings.trusted_ssids.join("\n");
                        self.view.extras.on_demand.draft = status.settings;
                        self.view.extras.on_demand.dirty = false;
                        self.view.extras.on_demand.saved = true;
                        self.view.extras.on_demand.error = None;
                    }
                    Err(error) => {
                        self.view.extras.on_demand.error = Some(error);
                    }
                }
            }
            Msg::KillSwitchReset(result) => {
                self.view.extras.kill_switch_busy = false;
                match result {
                    Ok(()) => self.view.push_toast(
                        self.view
                            .lang
                            .tr("Kill Switch сброшен", "Kill Switch reset"),
                        ToastKind::Success,
                    ),
                    Err(error) => screens::backend_error(&mut self.view, error),
                }
            }
            Msg::BackupImported(result) => {
                self.view.extras.backup_busy = false;
                match result {
                    Ok(state) => {
                        self.apply_preferences(state.preferences, ctx);
                        self.reload_routing();
                        self.reload_modules();
                        self.reload_app_rules();
                        self.reload_mihomo();
                        self.refresh_now();
                        self.view.push_toast(
                            self.view
                                .lang
                                .tr("Резервная копия восстановлена", "Backup restored"),
                            ToastKind::Success,
                        );
                    }
                    Err(error) => screens::backend_error(&mut self.view, error),
                }
            }
            Msg::MihomoInspect(result) => {
                self.view.mihomo.busy = false;
                self.reload_mihomo();
                match result {
                    Ok(summary) => {
                        let issues = summary
                            .inspection
                            .as_ref()
                            .map(|i| i.issues.len())
                            .unwrap_or(0);
                        let msg = if self.view.lang.is_ru() {
                            format!("Профиль «{}» проверен: {issues} замечаний", summary.name)
                        } else {
                            format!("Profile \"{}\" inspected: {issues} issues", summary.name)
                        };
                        self.view.extras.mihomo_message = Some(msg);
                    }
                    Err(error) => screens::backend_error(&mut self.view, error),
                }
            }
            Msg::MihomoSnapshot(profile_id, result) => {
                self.view.mihomo.busy = false;
                if let Ok(snap) = result {
                    let mut live_groups = Vec::new();
                    for (gname, val) in &snap.groups {
                        if val.get("hidden").and_then(|v| v.as_bool()) == Some(true) {
                            continue;
                        }
                        let gtype = val
                            .get("type")
                            .and_then(|v| v.as_str())
                            .unwrap_or("select")
                            .to_owned();
                        let current = val.get("now").and_then(|v| v.as_str()).map(str::to_owned);
                        let choices: Vec<String> = val
                            .get("all")
                            .and_then(|v| v.as_array())
                            .map(|arr| {
                                arr.iter()
                                    .filter_map(|x| x.as_str().map(str::to_owned))
                                    .collect()
                            })
                            .unwrap_or_default();
                        live_groups.push(model::MihomoGroupRow {
                            profile_id: profile_id.clone(),
                            group: gname.clone(),
                            kind: gtype,
                            current,
                            choices,
                        });
                    }
                    if !live_groups.is_empty() {
                        self.view.mihomo.groups = live_groups;
                        if self.view.mihomo.active_group_index >= self.view.mihomo.groups.len() {
                            self.view.mihomo.active_group_index = 0;
                        }
                    }
                }
            }
            Msg::CheckedServices(report) => {
                self.view.checking_services = false;
                self.view.checks = Some(report);
            }
            Msg::BypassDone(result) => {
                if let Some(report) = self.handle.state().runtime(|r| r.checks_report.take()) {
                    self.view.checks = Some(report);
                }
                self.view.bypass.busy = false;
                self.prefs = commands::get_preferences(self.handle.state());
                self.view.settings.prefs = self.prefs.clone();
                match result {
                    Ok(status) => {
                        self.view.bypass = model::BypassView {
                            active: status.active,
                            running_standalone: status.running_standalone,
                            zapret_installed: status.zapret_installed,
                            zapret2_installed: status.zapret2_installed,
                            zapret2_strategy: status.zapret2_strategy,
                            telegram_running: status.telegram_running,
                            strategy_id: status.strategy_id,
                            busy: false,
                        };
                        let text = if status.telegram_running {
                            self.view.lang.tr(
                                "Zapret 2 и прокси Telegram включены",
                                "Zapret 2 and Telegram proxy enabled",
                            )
                        } else if status.active {
                            self.view.lang.tr(
                                "Обход Discord · YouTube включён",
                                "Discord · YouTube bypass enabled",
                            )
                        } else {
                            self.view.lang.tr(
                                "Обход Discord · YouTube выключен",
                                "Discord · YouTube bypass disabled",
                            )
                        };
                        self.view.push_toast(text, ToastKind::Info);
                    }
                    Err(error) => {
                        self.refresh_now();
                        if let Some(message) = match error.as_str() {
                            "ZAPRET2_NOT_INSTALLED" => Some(self.view.lang.tr(
                                "Сначала установите Zapret 2", "Install Zapret 2 first")),
                            "ZAPRET2_ADMIN_REQUIRED" => Some(self.view.lang.tr(
                                "Для запуска Zapret 2 откройте Nimbo от имени администратора",
                                "Run Nimbo as administrator to start Zapret 2")),
                            "ZAPRET2_DISCONNECT_VPN" => Some(self.view.lang.tr(
                                "Отключите VPN перед запуском Zapret 2",
                                "Disconnect the VPN before starting Zapret 2")),
                            "TELEGRAM_BIND_FAILED" => Some(self.view.lang.tr(
                                "Не удалось открыть порт 20818 для Telegram. Проверьте, свободен ли он.",
                                "Could not open Telegram port 20818. Check if it is in use.")),
                            "ZAPRET2_TELEGRAM_NO_MATCH" => Some(self.view.lang.tr(
                                "Не все проверки прошли. Попробуйте выбрать Split или Disorder вручную.",
                                "Some checks failed. Try selecting Split or Disorder manually.")),
                            "ZAPRET2_AUTO_NO_MATCH" => Some(self.view.lang.tr(
                                "Ни одна стратегия не прошла выбранные проверки. Подробнее в отчёте.",
                                "No strategy passed all selected checks. See report.")),
                            _ => None,
                        } {
                            self.view.screen = Screen::Zapret;
                            self.view.push_toast(message, ToastKind::Error);
                        } else if error == "ZAPRET_NOT_INSTALLED" {
                            self.view.screen = Screen::Zapret;
                            self.view.push_toast(
                                self.view.lang.tr(
                                    "Zapret не найден: нажмите «Установить Zapret» или выберите встроенную стратегию",
                                    "Zapret not found: click Install Zapret or pick a built-in strategy",
                                ),
                                ToastKind::Error,
                            );
                        } else {
                            screens::backend_error(&mut self.view, error);
                        }
                    }
                }
            }
            Msg::ZapretInstalled(result) => {
                self.view.bypass.busy = false;
                self.refresh_now();
                match result {
                    Ok(_) => self.view.push_toast(
                        self.view.lang.tr(
                            "Zapret установлен и готов к работе",
                            "Zapret installed and ready",
                        ),
                        ToastKind::Success,
                    ),
                    Err(error) => screens::backend_error(&mut self.view, error),
                }
            }
            Msg::Connections(generation, result) => {
                if generation != self.connections_generation {
                    return;
                }
                self.connections_pending = false;
                if self.view.status.state != ConnState::Connected {
                    return;
                }
                match result {
                    Ok(connections) => {
                        let rows = connections
                            .into_iter()
                            .map(|row| ConnectionRow {
                                id: row.id,
                                protocol: row.protocol,
                                state: row.state,
                                source: row.source,
                                destination: row.destination,
                                remote_address: row.remote_address,
                                remote_port: row.remote_port,
                                route: match row.route {
                                    commands::ActiveConnectionRoute::Proxy => "proxy".into(),
                                    commands::ActiveConnectionRoute::Direct => "direct".into(),
                                    commands::ActiveConnectionRoute::Block => "block".into(),
                                    commands::ActiveConnectionRoute::Unknown => "unknown".into(),
                                },
                                rule: row.rule,
                                process: row.process,
                                process_path: row.process_path,
                                server_name: row.server_name,
                                server_protocol: row.server_protocol,
                                ..ConnectionRow::default()
                            })
                            .collect();
                        self.view
                            .stats
                            .observe_connections(rows, news::now_epoch_millis());
                        record_app_traffic(&mut self.view.stats);
                    }
                    Err(_) => self.view.stats.connections_failed = true,
                }
            }
            Msg::Apps(apps) => {
                self.view.installed_apps = apps
                    .into_iter()
                    .map(|app| model::InstalledAppRow {
                        name: app.name,
                        path: app.executable_path,
                    })
                    .collect();
            }
            Msg::PickedApp(result) => match result {
                Ok(Some(path)) => {
                    self.add_app_rule(&path);
                }
                Ok(None) => {}
                Err(error) => screens::backend_error(&mut self.view, error),
            },
            Msg::ImportedAppRules(result) => match result {
                Ok(Some(imported)) => {
                    let mut rules = self.handle.state().snapshot().app_proxy_rules;
                    let mut added = 0usize;
                    for mut rule in imported {
                        if let Some(existing) = rules.iter_mut().find(|current| {
                            current
                                .executable_path
                                .eq_ignore_ascii_case(&rule.executable_path)
                        }) {
                            existing.mode = rule.mode;
                            existing.enabled = true;
                            if !rule.name.trim().is_empty() {
                                existing.name = rule.name;
                            }
                            continue;
                        }
                        if rule.id.trim().is_empty() {
                            rule.id = format!("app-{}-{}", news::now_epoch_millis(), added);
                        }
                        rules.push(rule);
                        added += 1;
                    }
                    match commands::set_app_proxy_rules(self.handle.state(), rules) {
                        Ok(_) => {
                            self.reload_app_rules();
                            self.view.push_toast(
                                format!(
                                    "{}: {added}",
                                    self.view.lang.tr("Правил импортировано", "Rules imported")
                                ),
                                ToastKind::Success,
                            );
                        }
                        Err(error) => screens::backend_error(&mut self.view, error),
                    }
                }
                Ok(None) => {}
                Err(error) => screens::backend_error(&mut self.view, error),
            },
            Msg::SubDone(result) => {
                self.view.busy = None;
                self.refresh_now();
                let run_ping = self.pending_ping_after_sub && result.is_ok();
                self.pending_ping_after_sub = false;
                match result {
                    Ok(Some(toast)) => self.view.push_toast(toast.text, toast.kind),
                    Ok(None) => {}
                    Err(error) => {
                        self.view.sub_error = Some(if self.view.lang.is_ru() {
                            friendly_subscription_error(&error)
                        } else {
                            error.clone()
                        });
                    }
                }
                if run_ping && !self.view.servers.is_empty() {
                    let ids: Vec<String> =
                        self.view.servers.iter().map(|row| row.id.clone()).collect();
                    self.ping(ids, ctx);
                }
            }
            Msg::SilentSubDone(url, result) => {
                self.auto_refresh_in_flight.remove(&url);
                if result.is_ok() {
                    self.refresh_now();
                    if self.prefs.subscriptions_ping_after_update && self.view.busy.is_none() {
                        let unpinged: Vec<String> = self
                            .view
                            .servers
                            .iter()
                            .filter(|row| row.subscription_url == url && row.ping_ms.is_none())
                            .map(|row| row.id.clone())
                            .collect();
                        self.ping(unpinged, ctx);
                    }
                }
            }
            Msg::Prefs(result) => {
                self.view.busy = None;
                match result {
                    Ok(prefs) => self.apply_preferences(*prefs, ctx),
                    Err(error) => screens::backend_error(&mut self.view, error),
                }
            }
            Msg::PingProgress(ping) => {
                if let Some(row) = self
                    .view
                    .servers
                    .iter_mut()
                    .find(|row| row.id == ping.server_id)
                {
                    row.ping_ms = ping.latency_ms;
                    self.view.library.record(&row.id, ping.latency_ms);
                }
                if let Some((done, total)) = self.view.ping_progress.as_mut() {
                    *done = (*done + 1).min(*total);
                }
            }
            Msg::Pings(result) => {
                self.view.busy = None;
                self.view.ping_progress = None;
                match result {
                    Ok(pings) => {
                        for ping in pings {
                            if let Some(row) = self
                                .view
                                .servers
                                .iter_mut()
                                .find(|row| row.id == ping.server_id)
                            {
                                row.ping_ms = ping.latency_ms;
                            }
                        }
                        self.refresh_now();
                    }
                    Err(error) => screens::backend_error(&mut self.view, error),
                }
            }
            Msg::News(snapshot) => {
                self.news_inflight = false;
                self.view.busy = None;
                self.view.about.loading = false;
                self.view.about.news = snapshot.items.iter().map(model::NewsRow::from).collect();
                self.view.about.origin = snapshot.origin;
                self.view.about.fetched_at_ms = snapshot.fetched_at_epoch_millis;
                self.view.about.error =
                    if snapshot.items.is_empty() && matches!(snapshot.origin, NewsOrigin::None) {
                        Some(
                            self.view
                                .lang
                                .tr(
                                    "Не удалось загрузить новости проекта.",
                                    "Could not load project news.",
                                )
                                .to_owned(),
                        )
                    } else {
                        None
                    };
            }
            Msg::Tun(result) => match result {
                Ok(status) => {
                    self.view.settings.tun_ready = status.installed;
                    self.view.settings.tun_message = status.message.clone();
                    self.view.push_toast(
                        if status.installed {
                            self.view.lang.tr("TUN готов", "TUN is ready")
                        } else {
                            &status.message
                        },
                        if status.installed {
                            ToastKind::Success
                        } else {
                            ToastKind::Error
                        },
                    );
                }
                Err(error) => screens::backend_error(&mut self.view, error),
            },
        }
    }

    fn process_actions(&mut self, ctx: &egui::Context) {
        let actions = std::mem::take(&mut self.actions);
        for action in actions {
            self.handle_action(action, ctx);
        }
    }

    fn measure_next_server(&self, ctx: &egui::Context) {
        let lib = &self.view.library;
        let Some(id) = lib.speed_pending.first().cloned() else {
            return;
        };
        let run = lib.speed_run;
        let handle = self.handle.clone();
        self.spawn(ctx, async move {
            use nimbo_desktop_core::network_check::{inspect_server_speed, ServerInspectReport};
            let report = inspect_server_speed(handle.clone(), handle.state(), id.clone())
                .await
                .unwrap_or_else(|_| ServerInspectReport {
                    server_id: id,
                    error: Some("Замер недоступен".into()),
                    ..Default::default()
                });
            Msg::ComparisonMeasured(run, report)
        });
    }

    fn handle_action(&mut self, action: Action, ctx: &egui::Context) {
        match action {
            Action::Navigate(screen) => {
                if self.view.screen == Screen::Profiles && screen != Screen::Profiles {
                    self.view.library.speed_pending.truncate(1);
                }
                if self.view.screen == Screen::Sync && screen != Screen::Sync {
                    // React cancels a QR that is still waiting when the page unmounts.
                    let session = cross_sync::cross_sync_cancel(self.handle.state(), &self.sync);
                    self.apply_sync_session(session);
                    self.view.sync_pairing = None;
                }
                if screen == Screen::Settings {
                    self.view.settings_page = None;
                }
                self.view.screen = screen;
                match screen {
                    Screen::Routing => self.reload_routing(),
                    Screen::Mihomo => self.reload_mihomo(),
                    Screen::Modules => self.reload_modules(),
                    Screen::Applications => {
                        self.reload_app_rules();
                        if self.view.installed_apps.is_empty() {
                            self.load_installed_apps(ctx);
                        }
                    }
                    Screen::Statistics => {
                        self.refresh_stats(ctx);
                        self.refresh_connections(ctx);
                    }
                    Screen::Sync => self.reload_sync_devices(),
                    _ => {}
                }
                if screen == Screen::Notifications {
                    // Opening the centre acknowledges every entry.
                    if let Some(latest) = self.view.notifications.iter().map(|n| n.seq).max() {
                        self.view.notifications_seen_seq =
                            self.view.notifications_seen_seq.max(latest);
                    }
                }
            }
            Action::ActivateRouting(id) => {
                match commands::set_active_routing_profile(self.handle.state(), id) {
                    Ok(_) => {
                        self.reload_routing();
                        self.view.notify(
                            NotificationKind::Ready,
                            self.view
                                .lang
                                .tr("Профиль маршрутизации применён", "Routing profile applied")
                                .to_owned(),
                            news::now_epoch_millis(),
                        );
                    }
                    Err(error) => screens::backend_error(&mut self.view, error),
                }
                if self.handle.state().snapshot().connected {
                    let handle = self.handle.clone();
                    self.spawn(ctx, async move {
                        match commands::reapply_runtime_config(handle.clone(), handle.state()).await
                        {
                            Ok(_) => Msg::Done(Ok(None)),
                            Err(error) => Msg::Done(Err(error)),
                        }
                    });
                }
            }
            Action::DeleteRouting(id) => {
                match commands::delete_routing_profile(self.handle.state(), id) {
                    Ok(_) => {
                        self.reload_routing();
                        self.view.push_toast(
                            self.view.lang.tr("Профиль удалён", "Profile deleted"),
                            ToastKind::Success,
                        );
                    }
                    Err(error) => screens::backend_error(&mut self.view, error),
                }
                if self.handle.state().snapshot().connected {
                    let handle = self.handle.clone();
                    self.spawn(ctx, async move {
                        match commands::reapply_runtime_config(handle.clone(), handle.state()).await
                        {
                            Ok(_) => Msg::Done(Ok(None)),
                            Err(error) => Msg::Done(Err(error)),
                        }
                    });
                }
            }
            Action::RefreshRouting => self.reload_routing(),
            Action::RefreshMihomo => self.reload_mihomo(),
            Action::ImportMihomoFile => {
                self.view.mihomo.busy = true;
                self.view.mihomo.error = None;
                let handle = self.handle.clone();
                let lang = self.view.lang;
                self.spawn(ctx, async move {
                    let picked =
                        tokio::task::spawn_blocking(commands::pick_mihomo_profile_file).await;
                    let result = match picked {
                        Ok(Ok(Some((name, source)))) => {
                            nimbo_desktop_core::mihomo_runtime::import_mihomo_profile(
                                handle.clone(),
                                handle.state(),
                                name,
                                source,
                            )
                            .await
                            .map(|_| {
                                Some(Toast::success(lang.tr(
                                    "Профиль Mihomo импортирован",
                                    "Mihomo profile imported",
                                )))
                            })
                        }
                        Ok(Ok(None)) => Ok(None),
                        Ok(Err(error)) => Err(error),
                        Err(error) => Err(error.to_string()),
                    };
                    Msg::Mihomo(result)
                });
            }
            Action::ImportMihomoUrl(url) => {
                self.view.mihomo.busy = true;
                self.view.mihomo.error = None;
                let handle = self.handle.clone();
                let lang = self.view.lang;
                let name = match self.view.mihomo_name.trim() {
                    "" => "Mihomo".to_owned(),
                    name => name.to_owned(),
                };
                self.spawn(ctx, async move {
                    let result = nimbo_desktop_core::mihomo_runtime::import_mihomo_profile_url(
                        handle.clone(),
                        handle.state(),
                        name,
                        url,
                    )
                    .await
                    .map(|_| {
                        Some(Toast::success(lang.tr(
                            "Профиль Mihomo импортирован",
                            "Mihomo profile imported",
                        )))
                    });
                    Msg::Mihomo(result)
                });
            }
            Action::ConnectMihomo(id) => {
                self.view.mihomo.busy = true;
                self.view.mihomo.error = None;
                let handle = self.handle.clone();
                let lang = self.view.lang;
                self.spawn(ctx, async move {
                    let result = nimbo_desktop_core::mihomo_runtime::connect_mihomo_profile(
                        handle.clone(),
                        handle.state(),
                        id,
                    )
                    .await
                    .map(|_| {
                        Some(Toast::success(
                            lang.tr("Mihomo подключён", "Mihomo connected"),
                        ))
                    });
                    Msg::Mihomo(result)
                });
            }
            Action::RemoveMihomo(id) => {
                let handle = self.handle.clone();
                let lang = self.view.lang;
                self.spawn(ctx, async move {
                    let result =
                        nimbo_desktop_core::mihomo_runtime::remove_core_profile(handle.state(), id)
                            .await
                            .map(|_| {
                                Some(Toast::success(
                                    lang.tr("Профиль Mihomo удалён", "Mihomo profile removed"),
                                ))
                            });
                    Msg::Mihomo(result)
                });
            }
            Action::PrepareMihomoTun => {
                self.view.mihomo.busy = true;
                self.view.mihomo.error = None;
                let handle = self.handle.clone();
                let lang = self.view.lang;
                self.spawn(ctx, async move {
                    let result = nimbo_desktop_core::mihomo_runtime::prepare_mihomo_tun(
                        handle.clone(),
                        handle.state(),
                    )
                    .await
                    .map(|_| {
                        Some(Toast::success(
                            lang.tr("Mihomo TUN готов", "Mihomo TUN is ready"),
                        ))
                    });
                    Msg::Mihomo(result)
                });
            }
            Action::ToggleAdBlocking(enabled) => {
                self.handle_action(
                    Action::PatchPreferences(PrefsPatch::AdBlocking(enabled)),
                    ctx,
                );
            }
            Action::ToggleModule(id) => {
                match commands::toggle_routing_module(self.handle.state(), id) {
                    Ok(_) => {
                        self.reload_modules();
                        self.view.notify(
                            NotificationKind::Ready,
                            self.view
                                .lang
                                .tr("Модуль обновлён", "Module updated")
                                .to_owned(),
                            news::now_epoch_millis(),
                        );
                    }
                    Err(error) => screens::backend_error(&mut self.view, error),
                }
                if self.handle.state().snapshot().connected {
                    let handle = self.handle.clone();
                    self.spawn(ctx, async move {
                        match commands::reapply_runtime_config(handle.clone(), handle.state()).await
                        {
                            Ok(_) => Msg::Done(Ok(None)),
                            Err(error) => Msg::Done(Err(error)),
                        }
                    });
                }
            }
            Action::InstallRulePack(text)=>{
                match commands::install_rule_pack(self.handle.state(),text){
                    Ok(())=>{
                        self.reload_modules();
                        ctx.data_mut(|d|d.remove::<String>(egui::Id::unique("rule-pack")));
                        self.view.push_toast(self.view.lang.tr("Модуль установлен и выключен","Module installed and disabled"),ToastKind::Success);
                    }
                    Err(e)=>self.view.push_toast(e,ToastKind::Error),
                }
            }
            Action::SaveModule(draft) => {
                let id = if draft.id.trim().is_empty() {
                    format!("module-{}", news::now_epoch_millis())
                } else {
                    draft.id.clone()
                };
                match commands::save_routing_module(
                    self.handle.state(),
                    id,
                    draft.name.clone(),
                    draft.text,
                ) {
                    Ok(_) => {
                        self.view.module_draft = None;
                        self.reload_modules();
                        self.view.push_toast(
                            self.view.lang.tr("Модуль сохранён", "Module saved"),
                            ToastKind::Success,
                        );
                    }
                    Err(error) => self.view.push_toast(error, ToastKind::Error),
                }
            }
            Action::NewModule => {
                self.view.module_draft = Some(ModuleDraft {
                    id: String::new(),
                    name: String::new(),
                    text: String::new(),
                });
            }
            Action::EditModule(id) => {
                if let Some(module) = self.view.modules.iter().find(|row| row.id == id) {
                    self.view.module_draft = Some(ModuleDraft {
                        id: module.id.clone(),
                        name: module.name.clone(),
                        text: module.text.clone(),
                    });
                }
            }
            Action::CloseModuleEditor => self.view.module_draft = None,
            Action::DeleteModule(id) => {
                match commands::delete_routing_module(self.handle.state(), id) {
                    Ok(_) => self.reload_modules(),
                    Err(error) => screens::backend_error(&mut self.view, error),
                }
            }
            Action::RemoveAppRule(id) => {
                let mut rules = self.handle.state().snapshot().app_proxy_rules;
                rules.retain(|rule| rule.id != id);
                match commands::set_app_proxy_rules(self.handle.state(), rules) {
                    Ok(_) => self.reload_app_rules(),
                    Err(error) => screens::backend_error(&mut self.view, error),
                }
            }
            Action::ToggleAppRule(id) => {
                let mut rules = self.handle.state().snapshot().app_proxy_rules;
                if let Some(rule) = rules.iter_mut().find(|rule| rule.id == id) {
                    rule.enabled = !rule.enabled;
                }
                match commands::set_app_proxy_rules(self.handle.state(), rules) {
                    Ok(_) => self.reload_app_rules(),
                    Err(error) => screens::backend_error(&mut self.view, error),
                }
            }
            Action::SetAppsMode(bypass) => {
                self.view.apps_bypass = bypass;
                let mut prefs = self.prefs.clone();
                prefs.app_routing_mode = if bypass { "direct" } else { "proxy" }.into();
                self.prefs = prefs.clone();
                let handle = self.handle.clone();
                self.spawn(ctx, async move {
                    let result = commands::set_preferences(handle.clone(), handle.state(), prefs)
                        .await
                        .map(Box::new);
                    Msg::Prefs(result)
                });
            }
            Action::PickApp => {
                self.spawn(ctx, async move {
                    let picked = tokio::task::spawn_blocking(commands::pick_app_executable).await;
                    match picked {
                        Ok(result) => Msg::PickedApp(result),
                        Err(error) => Msg::PickedApp(Err(error.to_string())),
                    }
                });
            }
            Action::AddAppFromList(path) => self.add_app_rule(&path),
            Action::ImportAppRules => {
                self.spawn(ctx, async move {
                    let picked =
                        tokio::task::spawn_blocking(commands::import_app_proxy_rules_file).await;
                    match picked {
                        Ok(result) => Msg::ImportedAppRules(result),
                        Err(error) => Msg::ImportedAppRules(Err(error.to_string())),
                    }
                });
            }
            Action::ExportAppRules => {
                let rules = self.handle.state().snapshot().app_proxy_rules;
                match serde_json::to_string_pretty(&rules) {
                    Ok(contents) => {
                        match commands::export_app_proxy_rules_file(
                            contents,
                            "nimbo-app-rules.json".into(),
                        ) {
                            Ok(Some(path)) => self.view.push_toast(
                                format!("{}: {path}", self.view.lang.tr("Сохранено", "Saved")),
                                ToastKind::Success,
                            ),
                            Ok(None) => {}
                            Err(error) => screens::backend_error(&mut self.view, error),
                        }
                    }
                    Err(error) => screens::backend_error(&mut self.view, error.to_string()),
                }
            }
            Action::SetRunThroughMenu(enabled) => {
                match commands::set_run_through_nimbo_context_menu(enabled) {
                    Ok(value) => self.view.settings.run_through_menu = value,
                    Err(error) => screens::backend_error(&mut self.view, error),
                }
            }
            Action::ClearNotifications => self.view.notifications.clear(),
            Action::DismissNotification(seq) => {
                self.view.notifications.retain(|row| row.seq != seq);
            }
            Action::RefreshStats => {
                self.refresh_stats(ctx);
                if self.view.stats_tab == model::StatsTab::Connections {
                    self.reload_stats_rules();
                    if self.view.status.state == ConnState::Connected {
                        self.refresh_connections(ctx);
                    }
                }
            }
            Action::OpenLogsFolder => {
                if let Err(error) = commands::open_logs_folder() {
                    screens::backend_error(&mut self.view, error);
                }
            }
            Action::ClearLogs => match commands::clear_tunnel_logs() {
                Ok(()) => {
                    self.refresh_logs();
                    self.view.push_toast(
                        self.view.lang.tr("Логи очищены", "Logs cleared"),
                        ToastKind::Info,
                    );
                }
                Err(error) => screens::backend_error(&mut self.view, error),
            },
            Action::RouteTarget(target, action) => self.route_target(&target, action, ctx),
            Action::RouteProcess(path, name, proxy) => self.route_process(&path, &name, proxy, ctx),
            Action::RefreshLogs => self.refresh_logs(),
            Action::ResetTraffic => match commands::reset_traffic_totals(self.handle.state()) {
                Ok(_) => {
                    self.refresh_stats(ctx);
                    self.view.push_toast(
                        self.view.lang.tr("Статистика сброшена", "Traffic reset"),
                        ToastKind::Success,
                    );
                }
                Err(error) => screens::backend_error(&mut self.view, error),
            },
            Action::RemoteAccess(id) => {
                self.sync.set_remote(id);
                self.view.remote = self.sync.remote_active();
                if self.view.remote.is_some() {
                    let manager = self.sync.clone();
                    let handle = self.handle.clone();
                    self.spawn(ctx, async move {
                        let outcome = manager.ensure_server().await;
                        if outcome.is_err() {
                            manager.set_remote(None);
                        }
                        Msg::SyncSession(
                            outcome
                                .map(|_| cross_sync::cross_sync_status(handle.state(), &manager)),
                        )
                    });
                }
            }
            Action::SyncStart => {
                self.view.sync_session.busy = true;
                self.view.sync_session.error = None;
                let handle = self.handle.clone();
                let manager = self.sync.clone();
                self.spawn(ctx, async move {
                    Msg::SyncSession(cross_sync::cross_sync_start(handle.state(), &manager).await)
                });
            }
            Action::SyncCancel => {
                self.view.sync_session.error = None;
                let session = cross_sync::cross_sync_cancel(self.handle.state(), &self.sync);
                self.apply_sync_session(session);
            }
            Action::SyncApprove => {
                let categories = sync_categories(self.view.sync_categories);
                let direction = if self.view.sync_session.phone_to_pc {
                    cross_sync::SyncDirection::AndroidToDesktop
                } else {
                    cross_sync::SyncDirection::DesktopToAndroid
                };
                let result = cross_sync::cross_sync_approve(&self.sync, categories, direction);
                self.apply_message(Msg::SyncSession(result), ctx);
            }
            Action::SyncReject => {
                let result = cross_sync::cross_sync_reject(&self.sync);
                self.apply_message(Msg::SyncSession(result), ctx);
            }
            Action::SyncAcceptImport => {
                let result = cross_sync::cross_sync_accept_import(self.handle.state(), &self.sync);
                self.apply_message(Msg::SyncSession(result), ctx);
            }
            Action::SyncRemoveDevice(id) => {
                self.sync.set_remote(None);
                self.view.remote = None;
                match cross_sync::cross_sync_remove_device(self.handle.state(), id) {
                    Ok(devices) => {
                        self.view.sync_devices = devices.into_iter().map(sync_device_row).collect();
                    }
                    Err(error) => screens::backend_error(&mut self.view, error),
                }
            }
            Action::SetSyncAuto(id, enabled) => {
                match cross_sync::cross_sync_set_auto_sync(self.handle.state(), id, enabled) {
                    Ok(devices) => {
                        self.view.sync_devices = devices.into_iter().map(sync_device_row).collect();
                    }
                    Err(error) => screens::backend_error(&mut self.view, error),
                }
            }
            Action::SetSyncDeviceCategories(id, categories) => {
                let categories = sync_categories(categories);
                match cross_sync::cross_sync_set_device_categories(
                    self.handle.state(),
                    id,
                    categories,
                ) {
                    Ok(devices) => {
                        self.view.sync_devices = devices.into_iter().map(sync_device_row).collect();
                    }
                    Err(error) => screens::backend_error(&mut self.view, error),
                }
            }
            Action::InspectServer(id) => {
                if let Some(meta) = commands::server_summary_for_inspector(self.handle.state(), &id)
                {
                    self.view.extras.server_inspector = Some(model::ServerInspectorState {
                        meta,
                        report: None,
                        testing: false,
                        show_qr: false,
                        error: None,
                    });
                }
            }
            Action::StopComparison => {
                self.view.library.speed_pending.truncate(1);
            }
            Action::CompareSpeed(ids) => {
                let lib = &mut self.view.library;
                if !lib.speed_pending.is_empty() || ids.is_empty() {
                    return;
                }
                lib.speed_run = lib.speed_run.wrapping_add(1);
                lib.measurements.clear();
                lib.speed_total = ids.len();
                lib.speed_pending = ids;
                self.measure_next_server(ctx);
            }
            Action::CreateWarp => {
                use nimbo_desktop_core::{mihomo_runtime, warp};
                let lib = &mut self.view.library;
                if !lib.warp_consent || lib.warp_busy {
                    return;
                }
                let transport = if lib.warp_masque {
                    warp::Transport::Masque
                } else {
                    warp::Transport::AmneziaWg
                };
                let consent = std::mem::take(&mut lib.warp_consent);
                lib.warp_busy = true;
                let handle = self.handle.clone();
                self.spawn(ctx, async move {
                    let result = async {
                        let source = warp::create(transport, consent).await?;
                        mihomo_runtime::import_warp_profile(
                            handle.clone(),
                            handle.state(),
                            transport.name(),
                            source,
                        )
                        .await
                    }
                    .await;
                    Msg::WarpDone(result)
                });
            }
            Action::RunServerSpeedTest(id) => {
                if let Some(inspector) = &mut self.view.extras.server_inspector {
                    if inspector.meta.id == id {
                        inspector.testing = true;
                        inspector.error = None;
                    }
                }
                let handle = self.handle.clone();
                let sid = id.clone();
                self.spawn(ctx, async move {
                    let res = nimbo_desktop_core::network_check::inspect_server_speed(
                        handle.clone(),
                        handle.state(),
                        sid.clone(),
                    )
                    .await;
                    Msg::ServerInspected(sid, res)
                });
            }
            Action::CloseServerInspector => {
                self.view.extras.server_inspector = None;
            }
            Action::Quit => {
                self.handle.exit(0);
            }
            Action::ToggleConnection => self.toggle_connection(ctx),
            Action::ConnectServer(id) => self.connect(id, ctx),
            Action::ConnectGaming(id) => self.connect_with_gaming(id, ctx, true),
            Action::GamingTest(ids) => {
                if self.view.gaming.cancel.is_some()
                    || self.view.busy.is_some()
                    || matches!(
                        self.view.status.state,
                        ConnState::Connected | ConnState::Connecting
                    )
                {
                    return;
                }
                let g = &mut self.view.gaming;
                g.run += 1;
                g.error = None;
                g.samples.clear();
                g.baseline = None;
                g.checked_at = None;
                g.pending = ids.len();
                let token = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
                g.cancel = Some(token.clone());
                let run = g.run;
                let tx = self.tx.clone();
                let repaint = ctx.clone();
                let handle = self.handle.clone();
                self.spawn(ctx, async move {
                    let baseline_tx = tx.clone();
                    let res = commands::gaming_check(
                        handle,
                        ids,
                        token,
                        move |report| {
                            let _ = baseline_tx.send(Msg::GameBaseline(run, report));
                        },
                        move |id, report| {
                            let _ = tx.send(Msg::GameSample(run, id, report));
                            repaint.request_repaint();
                        },
                    )
                    .await;
                    Msg::GameEnd(run, res)
                });
            }
            Action::GamingCancel => {
                let g = &mut self.view.gaming;
                if let Some(token) = g.cancel.take() {
                    token.store(true, std::sync::atomic::Ordering::Relaxed);
                }
                g.run += 1;
                g.samples.clear();
                g.baseline = None;
                g.checked_at = None;
            }
            Action::PingAll => {
                let ids: Vec<String> = self.view.servers.iter().map(|row| row.id.clone()).collect();
                self.ping(ids, ctx);
            }
            Action::PingSubscription(url) => {
                let ids: Vec<String> = self
                    .view
                    .servers
                    .iter()
                    .filter(|row| row.subscription_url == url)
                    .map(|row| row.id.clone())
                    .collect();
                self.ping(ids, ctx);
            }
            Action::PingServer(id) => {
                self.ping(vec![id], ctx);
            }
            Action::CancelPing => {
                commands::cancel_pings();
                self.view.busy = None;
                self.view.ping_progress = None;
            }
            Action::RefreshSub(url) => {
                self.view.busy = Some(Busy::Subscription);
                self.view.sub_error = None;
                let lang = self.view.lang;
                let handle = self.handle.clone();
                self.spawn(ctx, async move {
                    let result = commands::refresh_subscription(handle.state(), url).await;
                    match result {
                        Ok(_) => Msg::SubDone(Ok(Some(Toast::success(
                            lang.tr("Подписка обновлена", "Subscription refreshed"),
                        )))),
                        Err(error) => Msg::SubDone(Err(error)),
                    }
                });
            }
            Action::AskRemoveSub(url) => self.view.confirm_remove = Some(url),
            Action::CancelRemove => self.view.confirm_remove = None,
            Action::RemoveSub(url) => {
                self.view.confirm_remove = None;
                match commands::remove_subscription(self.handle.state(), url) {
                    Ok(_) => {
                        self.refresh_now();
                        self.view.push_toast(
                            self.view
                                .lang
                                .tr("Подписка удалена", "Subscription removed"),
                            ToastKind::Info,
                        );
                    }
                    Err(error) => screens::backend_error(&mut self.view, error),
                }
            }
            Action::AddSub(url) => {
                self.view.busy = Some(Busy::Subscription);
                self.view.sub_error = None;
                let lang = self.view.lang;
                let handle = self.handle.clone();
                self.spawn(ctx, async move {
                    let result = commands::add_subscription(handle.state(), url, None).await;
                    match result {
                        Ok(_) => Msg::SubDone(Ok(Some(Toast::success(
                            lang.tr("Подписка добавлена", "Subscription added"),
                        )))),
                        Err(error) => Msg::SubDone(Err(error)),
                    }
                });
            }
            Action::SetSubHome(url, enabled) => {
                let patch = SubscriptionSettingsPatch {
                    name: None,
                    show_on_home: Some(enabled),
                    update_interval_minutes: None,
                };
                if let Err(error) =
                    commands::update_subscription_settings(self.handle.state(), url, patch)
                {
                    screens::backend_error(&mut self.view, error);
                } else {
                    self.refresh_now();
                }
            }
            Action::PatchPreferences(patch) => {
                if let PrefsPatch::ConnectionMode(mode) = patch {
                    self.set_connection_mode(mode, ctx);
                    return;
                }
                let mut prefs = self.prefs.clone();
                model::apply_patch(&mut prefs, &patch);
                self.prefs = prefs.clone();
                self.view.busy = Some(Busy::Preferences);
                let handle = self.handle.clone();
                self.spawn(ctx, async move {
                    let result = commands::set_preferences(handle.clone(), handle.state(), prefs)
                        .await
                        .map(Box::new);
                    Msg::Prefs(result)
                });
            }
            Action::SetCore(core) => {
                let preference = match core {
                    CorePref::Auto => CorePreference::Auto,
                    CorePref::Xray => CorePreference::Xray,
                    CorePref::Awg => CorePreference::Awg,
                    CorePref::Mihomo => CorePreference::Mihomo,
                };
                self.view.settings.core = core;
                let handle = self.handle.clone();
                self.spawn(ctx, async move {
                    match nimbo_desktop_core::mihomo_runtime::set_core_preference(
                        handle.state(),
                        Some(preference),
                    )
                    .await
                    {
                        Ok(()) => Msg::Done(Ok(None)),
                        Err(error) => Msg::Done(Err(error)),
                    }
                });
            }
            Action::RunNetworkCheck => {
                if !self.view.network_check.running {
                    self.view.network_check.running = true;
                    self.view.network_check.error = None;
                    let handle = self.handle.clone();
                    self.spawn(ctx, async move {
                        let result = commands::run_network_check(handle.state()).await;
                        Msg::NetworkCheck(result)
                    });
                }
            }
            Action::CheckUpdates => {
                if !self.view.updates.checking {
                    self.view.updates.checking = true;
                    self.view.updates.error = None;
                    if !self.view.updates.downloading {
                        self.view.updates.downloaded_path = None;
                        self.view.updates.download_stage = None;
                        self.view.updates.download_bytes = 0;
                        self.view.updates.download_total = 0;
                        self.view.updates.download_speed_bps = 0;
                    }
                    let channel = self.view.settings.channel;
                    self.spawn(ctx, async move {
                        let result = nimbo_desktop_core::updater::check_with_build(
                            env!("CARGO_PKG_VERSION"),
                            option_env!("NIMBO_GIT_SHA"),
                            option_env!("NIMBO_BUILD_TIME_UTC").and_then(|s| s.parse().ok()),
                            channel,
                        )
                        .await;
                        Msg::UpdateChecked(result)
                    });
                }
            }
            Action::DownloadUpdate => {
                if !self.view.updates.downloading {
                    if let Some(asset) = self
                        .view
                        .updates
                        .info
                        .as_ref()
                        .and_then(|info| info.asset.clone())
                    {
                        let cancel = Arc::new(std::sync::atomic::AtomicBool::new(false));
                        self.update_cancel = Some(cancel.clone());
                        self.view.updates.downloading = true;
                        self.view.updates.error = None;
                        self.view.updates.downloaded_path = None;
                        self.view.updates.download_stage =
                            Some(nimbo_desktop_core::updater::DownloadStage::Connecting);
                        self.view.updates.download_bytes = 0;
                        self.view.updates.download_total = asset.size;
                        self.view.updates.download_speed_bps = 0;
                        let tx = self.tx.clone();
                        let repaint_ctx = ctx.clone();
                        self.spawn(ctx, async move {
                            let res = nimbo_desktop_core::updater::download_with_progress(
                                &asset,
                                cancel,
                                move |progress| {
                                    let _ = tx.send(Msg::UpdateProgress(progress));
                                    repaint_ctx.request_repaint();
                                },
                            )
                            .await;
                            Msg::UpdateDownloaded(res)
                        });
                    }
                }
            }
            Action::CancelUpdateDownload => {
                if let Some(cancel) = &self.update_cancel {
                    cancel.store(true, std::sync::atomic::Ordering::Relaxed);
                }
            }
            Action::OpenDownloadedUpdate => {
                if let Some(path) = self.view.updates.downloaded_path.clone() {
                    if let Err(error) = crate::platform::open_path(&path) {
                        self.view.updates.error = Some(error);
                    }
                }
            }
            Action::ExportBackup => match commands::export_app_backup(self.handle.state()) {
                Ok(json) => match commands::write_clipboard_text(json) {
                    Ok(()) => self.view.push_toast(
                        self.view.lang.tr(
                            "Резервная копия скопирована в буфер обмена",
                            "Backup copied to the clipboard",
                        ),
                        ToastKind::Success,
                    ),
                    Err(error) => screens::backend_error(&mut self.view, error),
                },
                Err(error) => screens::backend_error(&mut self.view, error),
            },
            Action::RefreshNews => self.refresh_news(ctx, true),
            Action::OpenUrl(url) => {
                if url.starts_with("nimbo://") {
                    match url.trim_start_matches("nimbo://") {
                        "logs" => {
                            if let Err(error) = nimbo_desktop_core::commands::open_logs_folder() {
                                screens::backend_error(&mut self.view, error);
                            }
                        }
                        route => {
                            if let Some(screen) = Screen::from_route(route) {
                                self.view.screen = screen;
                            }
                        }
                    }
                } else if let Err(error) = crate::platform::open_external(&url) {
                    screens::backend_error(&mut self.view, error);
                }
            }
            Action::Copy(text) => {
                if let Err(error) = commands::write_clipboard_text(text) {
                    screens::backend_error(&mut self.view, error);
                } else {
                    self.view.push_toast(
                        self.view.lang.tr("Скопировано", "Copied"),
                        ToastKind::Success,
                    );
                }
            }
            Action::DismissHint => {
                self.hint_dismissed = true;
                self.view.new_year_hint = false;
            }
            Action::ToggleTheme => {
                let next = match self.prefs.theme_mode {
                    ThemeMode::System => ThemeMode::Dark,
                    ThemeMode::Dark => ThemeMode::Light,
                    ThemeMode::Light => ThemeMode::Black,
                    ThemeMode::Black => ThemeMode::System,
                };
                self.handle_action(Action::PatchPreferences(PrefsPatch::ThemeMode(next)), ctx);
            }
            Action::InstallTun => {
                let handle = self.handle.clone();
                self.spawn(ctx, async move {
                    Msg::Tun(commands::install_tun(handle.clone()).await)
                });
            }
            Action::SetProxySettings(patch) => {
                let cmd_patch = match patch {
                    ProxyPatch::Username(u) => commands::ProxySettingsPatch {
                        socks_username: Some(u),
                        socks_password: None,
                        require_socks_auth: None,
                        block_socks_udp: None,
                    },
                    ProxyPatch::Password(p) => commands::ProxySettingsPatch {
                        socks_username: None,
                        socks_password: Some(p),
                        require_socks_auth: None,
                        block_socks_udp: None,
                    },
                    ProxyPatch::RequireAuth(v) => commands::ProxySettingsPatch {
                        socks_username: None,
                        socks_password: None,
                        require_socks_auth: Some(v),
                        block_socks_udp: None,
                    },
                    ProxyPatch::BlockUdp(v) => commands::ProxySettingsPatch {
                        socks_username: None,
                        socks_password: None,
                        require_socks_auth: None,
                        block_socks_udp: Some(v),
                    },
                };
                match commands::set_proxy_settings(self.handle.state(), cmd_patch) {
                    Ok(_) => {
                        self.refresh_now();
                        self.view.push_toast(
                            self.view
                                .lang
                                .tr("Настройки прокси сохранены", "Proxy settings saved"),
                            ToastKind::Success,
                        );
                    }
                    Err(error) => screens::backend_error(&mut self.view, error),
                }
            }
            Action::ResetKillSwitch => {
                if !self.view.extras.kill_switch_busy {
                    self.view.extras.kill_switch_busy = true;
                    let handle = self.handle.clone();
                    self.spawn(ctx, async move {
                        Msg::KillSwitchReset(commands::reset_kill_switch(handle.state()).await)
                    });
                }
            }
            Action::SaveOnDemand(settings) => {
                self.view.extras.on_demand.saving = true;
                self.view.extras.on_demand.saved = false;
                self.view.extras.on_demand.error = None;
                let handle = self.handle.clone();
                self.spawn(ctx, async move {
                    Msg::OnDemand(
                        nimbo_desktop_core::on_demand::set_on_demand(
                            handle.clone(),
                            handle.state(),
                            settings,
                        )
                        .await,
                    )
                });
            }
            Action::ImportBackup(payload) => {
                if !self.view.extras.backup_busy {
                    let source = if payload.trim().is_empty() {
                        commands::read_clipboard_text().unwrap_or_default()
                    } else {
                        payload
                    };
                    if source.trim().is_empty() {
                        self.view.push_toast(
                            self.view.lang.tr(
                                "Вставьте JSON резервной копии или скопируйте его в буфер обмена",
                                "Paste backup JSON or copy it to the clipboard",
                            ),
                            ToastKind::Error,
                        );
                    } else {
                        self.view.extras.backup_busy = true;
                        let handle = self.handle.clone();
                        self.spawn(ctx, async move {
                            Msg::BackupImported(
                                commands::import_app_backup(handle.state(), source)
                                    .await
                                    .map(Box::new),
                            )
                        });
                    }
                }
            }
            Action::NetworkPing(host) => {
                if !self.view.extras.net_ping.running {
                    self.view.extras.net_ping.running = true;
                    self.view.extras.net_ping.host = host.clone();
                    self.view.extras.net_ping.error = None;
                    let handle = self.handle.clone();
                    self.spawn(ctx, async move {
                        Msg::NetPing(
                            nimbo_desktop_core::network_check::network_ping(handle.state(), host)
                                .await,
                        )
                    });
                }
            }
            Action::NetworkSpeed => {
                if !self.view.extras.net_speed.running {
                    self.view.extras.speed_run_id += 1;
                    let run_id = self.view.extras.speed_run_id;
                    self.view.extras.net_speed.running = true;
                    self.view.extras.net_speed.stage = "latency".into();
                    self.view.extras.net_speed.latency_ms = None;
                    self.view.extras.net_speed.download_mbps = None;
                    self.view.extras.net_speed.upload_mbps = None;
                    self.view.extras.net_speed.error = None;
                    let handle = self.handle.clone();
                    let tx = self.tx.clone();
                    let ctx = ctx.clone();
                    self.runtime.spawn(async move {
                        for stage in ["latency", "download", "upload"] {
                            let res = nimbo_desktop_core::network_check::network_speed(
                                handle.state(),
                                stage.to_owned(),
                            )
                            .await;
                            let failed = res.is_err();
                            let _ = tx.send(Msg::NetSpeedStage(run_id, stage, res));
                            ctx.request_repaint();
                            if failed {
                                break;
                            }
                        }
                    });
                }
            }
            Action::NetworkSpeedStop => {
                self.view.extras.speed_run_id += 1;
                self.view.extras.net_speed.running = false;
                self.view.extras.net_speed.stage.clear();
            }
            Action::SetUserAgent(ua) => {
                match commands::set_user_agent_override(self.handle.state(), ua) {
                    Ok(state) => {
                        self.view.extras.ua_override = state.user_agent_override;
                        self.view.push_toast(
                            self.view
                                .lang
                                .tr("User-Agent обновлён", "User-Agent updated"),
                            ToastKind::Success,
                        );
                    }
                    Err(error) => screens::backend_error(&mut self.view, error),
                }
            }
            Action::RefreshAllSubs => {
                let urls: Vec<String> = self
                    .view
                    .subscriptions
                    .iter()
                    .map(|s| s.url.clone())
                    .collect();
                if !urls.is_empty() {
                    self.view.busy = Some(Busy::Subscription);
                    self.view.sub_error = None;
                    let lang = self.view.lang;
                    let handle = self.handle.clone();
                    self.spawn(ctx, async move {
                        for url in urls {
                            if let Err(error) =
                                commands::refresh_subscription(handle.state(), url).await
                            {
                                return Msg::SubDone(Err(error));
                            }
                        }
                        Msg::SubDone(Ok(Some(Toast::success(
                            lang.tr("Подписки обновлены", "Subscriptions refreshed"),
                        ))))
                    });
                }
            }
            Action::PasteSubscription => match commands::read_clipboard_text() {
                Ok(text) => {
                    let trimmed = text.trim().to_owned();
                    if trimmed.is_empty() {
                        self.view.push_toast(
                            self.view.lang.tr("Буфер обмена пуст", "Clipboard is empty"),
                            ToastKind::Info,
                        );
                    } else {
                        self.view.sub_url = trimmed;
                    }
                }
                Err(error) => screens::backend_error(&mut self.view, error),
            },
            Action::ConnectAuto(url) => {
                let sub_name = self
                    .view
                    .subscriptions
                    .iter()
                    .find(|s| s.url == url)
                    .map(|s| s.name.as_str())
                    .unwrap_or("");
                let candidate = self
                    .view
                    .servers
                    .iter()
                    .filter(|s| s.subscription == sub_name)
                    .min_by_key(|s| s.ping_ms.unwrap_or(u64::MAX))
                    .map(|s| s.id.clone());
                if let Some(id) = candidate {
                    self.view.extras.auto_searching = None;
                    self.connect(id, ctx);
                }
            }
            Action::MoveSub(url, delta) => {
                let mut urls: Vec<String> = self
                    .view
                    .subscriptions
                    .iter()
                    .map(|s| s.url.clone())
                    .collect();
                if let Some(pos) = urls.iter().position(|u| u == &url) {
                    let target = if delta < 0 {
                        pos.saturating_sub(1)
                    } else {
                        (pos + 1).min(urls.len().saturating_sub(1))
                    };
                    if target != pos {
                        urls.swap(pos, target);
                        match commands::reorder_subscriptions(self.handle.state(), urls) {
                            Ok(_) => self.refresh_now(),
                            Err(error) => screens::backend_error(&mut self.view, error),
                        }
                    }
                }
            }
            Action::ReorderSubs(urls) => {
                match commands::reorder_subscriptions(self.handle.state(), urls) {
                    Ok(_) => self.refresh_now(),
                    Err(error) => screens::backend_error(&mut self.view, error),
                }
            }
            Action::SaveSubSettings(draft) => {
                let patch = SubscriptionSettingsPatch {
                    name: Some(draft.name),
                    show_on_home: Some(draft.show_on_home),
                    update_interval_minutes: Some(draft.interval_minutes),
                };
                match commands::update_subscription_settings(self.handle.state(), draft.url, patch)
                {
                    Ok(_) => {
                        self.refresh_now();
                        self.view.push_toast(
                            self.view.lang.tr(
                                "Настройки подписки сохранены",
                                "Subscription settings saved",
                            ),
                            ToastKind::Success,
                        );
                    }
                    Err(error) => screens::backend_error(&mut self.view, error),
                }
            }
            Action::ImportMihomoText(source) => {
                self.view.mihomo.busy = true;
                self.view.mihomo.error = None;
                let handle = self.handle.clone();
                let lang = self.view.lang;
                let name = match self.view.mihomo_name.trim() {
                    "" => "Mihomo".to_owned(),
                    name => name.to_owned(),
                };
                self.spawn(ctx, async move {
                    let result = nimbo_desktop_core::mihomo_runtime::import_mihomo_profile(
                        handle.clone(),
                        handle.state(),
                        name,
                        source,
                    )
                    .await
                    .map(|_| {
                        Some(Toast::success(lang.tr(
                            "Профиль Mihomo импортирован",
                            "Mihomo profile imported",
                        )))
                    });
                    Msg::Mihomo(result)
                });
            }
            Action::InspectMihomo(id) => {
                self.view.mihomo.busy = true;
                self.view.mihomo.error = None;
                let handle = self.handle.clone();
                self.spawn(ctx, async move {
                    Msg::MihomoInspect(
                        nimbo_desktop_core::mihomo_runtime::inspect_core_profile(
                            handle.clone(),
                            handle.state(),
                            id,
                        )
                        .await,
                    )
                });
            }
            Action::CopyMihomoYaml(id) => {
                match nimbo_desktop_core::mihomo_runtime::export_core_profile(
                    self.handle.state(),
                    id,
                ) {
                    Ok(yaml) => match commands::write_clipboard_text(yaml) {
                        Ok(()) => self.view.push_toast(
                            self.view.lang.tr("YAML скопирован", "YAML copied"),
                            ToastKind::Success,
                        ),
                        Err(error) => screens::backend_error(&mut self.view, error),
                    },
                    Err(error) => screens::backend_error(&mut self.view, error),
                }
            }
            Action::SelectServer(id) => {
                match commands::set_active_server(self.handle.state(), Some(id)) {
                    Ok(_) => {
                        self.refresh_now();
                        self.view.push_toast(
                            self.view.lang.tr("Сервер выбран", "Server selected"),
                            ToastKind::Info,
                        );
                    }
                    Err(error) => screens::backend_error(&mut self.view, error),
                }
            }
            Action::PasteRouting => match commands::read_clipboard_text() {
                Ok(text) => match commands::import_routing_profile(self.handle.state(), text) {
                    Ok(_) => {
                        self.reload_routing();
                        self.view.push_toast(
                            self.view.lang.tr(
                                "Профиль маршрутизации импортирован",
                                "Routing profile imported",
                            ),
                            ToastKind::Success,
                        );
                    }
                    Err(error) => screens::backend_error(&mut self.view, error),
                },
                Err(error) => screens::backend_error(&mut self.view, error),
            },
            Action::CopyRouting(id) => {
                match commands::export_routing_profile(self.handle.state(), id) {
                    Ok(json) => match commands::write_clipboard_text(json) {
                        Ok(()) => self.view.push_toast(
                            self.view
                                .lang
                                .tr("Профиль маршрутизации скопирован", "Routing profile copied"),
                            ToastKind::Success,
                        ),
                        Err(error) => screens::backend_error(&mut self.view, error),
                    },
                    Err(error) => screens::backend_error(&mut self.view, error),
                }
            }
            Action::OpenRoutingFolder => {
                if let Err(error) = commands::open_routing_folder() {
                    screens::backend_error(&mut self.view, error);
                }
            }
            Action::OpenTelegramProxy => {
                if !self.view.bypass.busy
                    && nimbo_desktop_core::dpi_bypass::standalone_status(self.handle.state()).2
                {
                    let link = nimbo_desktop_core::dpi_bypass::telegram_proxy_link();
                    if platform::open_path(&link).is_err() {
                        self.view.push_toast(self.view.lang.tr(
                            "Не удалось открыть Telegram. Скопируйте ссылку или введите адрес вручную.",
                            "Could not open Telegram. Copy the link or enter the address manually.",
                        ), ToastKind::Error);
                    }
                }
            }
            Action::CheckServices => {
                if self.view.checking_services
                    || self.view.bypass.busy
                    || self.view.busy.is_some()
                    || self.view.status.state != ConnState::Disconnected
                {
                    return;
                }
                self.view.checking_services = true;
                let spec = self.prefs.service_checks.active();
                let handle = self.handle.clone();
                self.spawn(ctx, async move {
                    use nimbo_desktop_core::service_checks::{check_current, Report};
                    let row = check_current(&spec, handle.state()).await;
                    Msg::CheckedServices(Report {
                        plugin: spec.name,
                        rows: vec![row],
                        ..Report::default()
                    })
                });
            }
            Action::ToggleYtDiscordBypass => {
                if self.view.bypass.busy || self.view.checking_services {
                    return;
                }
                self.view.bypass.busy = true;
                let enable = !self.view.bypass.active;
                let handle = self.handle.clone();
                self.spawn(ctx, async move {
                    Msg::BypassDone(
                        nimbo_desktop_core::dpi_bypass::apply_bypass_state(
                            &handle,
                            handle.state(),
                            enable,
                        )
                        .await,
                    )
                });
            }
            Action::SelectBypassStrategy(strategy_id) => {
                if self.view.bypass.busy || self.view.checking_services {
                    return;
                }
                if self.view.bypass.active {
                    self.view.bypass.busy = true;
                    let handle = self.handle.clone();
                    self.spawn(ctx, async move {
                        let state = handle.state();
                        let previous =
                            state.read(|snapshot| snapshot.preferences.bypass_strategy.clone());
                        let saved = state.transaction(|snapshot| {
                            model::select_bypass_strategy(&mut snapshot.preferences, &strategy_id);
                            Ok(())
                        });
                        if let Err(error) = saved {
                            return Msg::BypassDone(Err(error));
                        }
                        let result = nimbo_desktop_core::dpi_bypass::apply_bypass_state(
                            &handle, state, true,
                        )
                        .await;
                        if result.is_err()
                            && state.read(|snapshot| snapshot.preferences.bypass_yt_discord)
                        {
                            let _ = state.transaction(|snapshot| {
                                model::select_bypass_strategy(&mut snapshot.preferences, &previous);
                                Ok(())
                            });
                        }
                        Msg::BypassDone(result)
                    });
                } else {
                    self.handle_action(
                        Action::PatchPreferences(PrefsPatch::Pref(PrefField::BypassStrategy(
                            strategy_id,
                        ))),
                        ctx,
                    );
                }
            }
            Action::DownloadZapret | Action::DownloadZapret2 => {
                if self.view.bypass.busy || self.view.checking_services {
                    return;
                }
                let version_two = matches!(action, Action::DownloadZapret2);
                self.view.bypass.busy = true;
                let handle = self.handle.clone();
                self.spawn(ctx, async move {
                    let result = if version_two {
                        nimbo_desktop_core::dpi_bypass::download_zapret2().await
                    } else {
                        nimbo_desktop_core::dpi_bypass::download_official_zapret(handle.state())
                            .await
                    };
                    Msg::ZapretInstalled(result)
                });
            }
            Action::OpenGemini(ai_studio) => {
                if !self.prefs.gemini_routing_enabled {
                    self.handle_action(
                        Action::PatchPreferences(PrefsPatch::Pref(
                            PrefField::GeminiRoutingEnabled(true),
                        )),
                        ctx,
                    );
                }
                let url = if ai_studio {
                    "https://aistudio.google.com/"
                } else {
                    "https://gemini.google.com/"
                };
                if let Err(error) = platform::open_external(url) {
                    screens::backend_error(&mut self.view, error);
                }
            }
            Action::SelectMihomoGroupNode {
                profile_id,
                group,
                name,
            } => {
                self.view.mihomo.busy = true;
                let handle = self.handle.clone();
                let pid = profile_id.clone();
                let lang = self.view.lang;
                self.spawn(ctx, async move {
                    match nimbo_desktop_core::mihomo_runtime::select_profile_group_node(
                        handle.state(),
                        pid.clone(),
                        group,
                        name,
                    )
                    .await
                    {
                        Ok(Some(snap)) => Msg::MihomoSnapshot(pid, Ok(snap)),
                        Ok(None) => Msg::Mihomo(Ok(Some(Toast::info(
                            lang.tr("Узел группы сохранён", "Group node saved"),
                        )))),
                        Err(e) => Msg::Mihomo(Err(e)),
                    }
                });
            }
            Action::SwitchHomeMihomoGroup(delta) => {
                let len = self.view.mihomo.groups.len();
                if len > 0 {
                    let cur = self.view.mihomo.active_group_index as isize;
                    let next = (cur + delta as isize).rem_euclid(len as isize) as usize;
                    self.view.mihomo.active_group_index = next;
                }
            }
        }
    }

    fn set_connection_mode(&mut self, mode: ConnectionMode, ctx: &egui::Context) {
        if mode == self.view.settings.connection_mode {
            return;
        }
        self.view.settings.connection_mode = mode;
        let handle = self.handle.clone();
        self.spawn(ctx, async move {
            match commands::set_connection_mode(handle.clone(), handle.state(), mode).await {
                Ok(_) => Msg::Done(Ok(None)),
                Err(error) => Msg::Done(Err(error)),
            }
        });
    }

    fn nav(view: &mut AppView, ui: &mut egui::Ui, actions: &mut Vec<Action>, rail: bool) {
        let theme = view.theme.clone();
        let p = theme.palette;
        let lang = view.lang;
        let rect = ui.max_rect();
        let compact = rect.height() < 680.;
        let glass = crate::appearance::get(ui.ctx()).style == crate::appearance::Style::Glass;
        let padding = if rail {
            10.
        } else if glass {
            16.
        } else {
            14.
        };
        let inner = rect.shrink2(Vec2::new(
            padding,
            if compact && glass {
                14.
            } else if compact {
                10.
            } else {
                18.
            },
        ));
        if glass {
            // One translucent pane for the whole sidebar.
            let pane = rect.shrink2(Vec2::new(if rail { 4. } else { 6. }, 6.));
            crate::glass::sidebar(ui, pane, view);
        } else {
            ui.painter()
                .rect_filled(rect, CornerRadius::ZERO, p.surface);
            ui.painter().vline(
                rect.right() - 0.5,
                rect.y_range(),
                Stroke::new(1., p.border),
            );
        }
        let mut menu = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(inner)
                .layout(Layout::top_down(Align::Min)),
        );
        let ui = &mut menu;
        ui.spacing_mut().item_spacing = Vec2::ZERO;
        if rail {
            let (button, response) =
                ui.allocate_exact_size(Vec2::new(inner.width(), 48.), egui::Sense::click());
            let label = lang.tr("Развернуть панель", "Expand sidebar");
            let response = response
                .on_hover_cursor(egui::CursorIcon::PointingHand)
                .on_hover_text(label);
            response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label));
            if response.clicked() {
                view.sidebar_collapsed = Some(false);
            }
            sidebar_toggle(ui, button, &theme, response.hovered(), true);
        } else {
            sidebar_brand(ui, &theme, view);
        }
        let unread = view
            .notifications
            .iter()
            .filter(|row| {
                row.kind() == NotificationKind::Error && row.seq > view.notifications_seen_seq
            })
            .count();
        let gap = if compact { 2. } else { 4. };
        let header = if rail || compact { 12. } else { 34. };
        let mut prefs = crate::appearance::get(ui.ctx());
        let items = prefs.items(lang);
        let groups = items.iter().filter(|(_, title)| title.is_some()).count();
        let available = ui.available_height() - header * groups as f32 - 56.;
        let height = (available / items.len() as f32 - gap).clamp(20., 46.);
        for (screen, title) in items {
            if let Some(title) = title {
                let (area, _) =
                    ui.allocate_exact_size(Vec2::new(inner.width(), header), egui::Sense::hover());
                if rail || compact {
                    if screen != Screen::Home {
                        ui.painter().hline(
                            area.shrink(10.).x_range(),
                            area.center().y,
                            Stroke::new(1., p.border),
                        );
                    }
                } else {
                    ui.painter().text(
                        area.left_center() + Vec2::new(12., 1.),
                        Align2::LEFT_CENTER,
                        title,
                        theme::sans(11., 700),
                        p.text_secondary,
                    );
                }
            }
            let badge = (screen == Screen::Notifications && unread > 0).then_some(unread);
            let selected = view.screen.nav_parent() == screen;
            let response = nav_item(
                ui,
                &theme,
                selected,
                screen.label(lang),
                screen,
                badge,
                height,
            );
            response.context_menu(|ui| prefs.menu(ui, lang, screen));
            if response.clicked() {
                actions.push(Action::Navigate(screen));
            }
            ui.add_space(gap);
        }
        ui.with_layout(Layout::bottom_up(Align::Min), |ui| {
            if nav_status(ui, &theme, view, rail).clicked() {
                actions.push(Action::Navigate(Screen::Home));
            }
        });
    }

    fn central(view: &mut AppView, ui: &mut egui::Ui, actions: &mut Vec<Action>, mode: ShellMode) {
        let rect = ui.max_rect();
        let theme = view.theme.clone();
        if theme.seasonal {
            let time = ui.ctx().input(|input| input.time) as f32;
            let dark = theme.palette.background.r() < 128;
            widgets::paint_pine_trees(ui, rect, dark, time);
            widgets::paint_snow(ui, rect, theme.snow, time);
        }
        // Leave the seasonal garland above the navigation controls.
        let (side, top) = match mode {
            ShellMode::Wide if view.screen == Screen::Home => (32, 28),
            ShellMode::Wide => (32, if theme.seasonal { 24 } else { 16 }),
            ShellMode::Rail => (20, 20),
            ShellMode::Narrow if ui.max_rect().width() <= 480.0 => (12, 16),
            ShellMode::Narrow => (20, 16),
        };
        egui::Frame::new()
            .inner_margin(Margin {
                left: side,
                right: side,
                top,
                bottom: 0,
            })
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.spacing_mut().item_spacing.y = 0.0;
                Self::workspace_bar(view, ui, actions);
                ui.add_space(
                    if view.screen == Screen::Home && ui.available_width() >= 580. {
                        20.
                    } else {
                        14.
                    },
                );
                ui.spacing_mut().item_spacing = egui::vec2(10.0, 8.0);
                screens::show(ui, view, actions, news::now_epoch_millis());
            });
    }

    fn workspace_bar(view: &mut AppView, ui: &mut egui::Ui, actions: &mut Vec<Action>) {
        let lang = view.lang;
        let p = view.theme.palette;
        let width = ui.available_width();
        let wide = width >= 580.;
        let home = view.screen == Screen::Home;
        let (bar, _) = ui.allocate_exact_size(
            Vec2::new(width, if home && wide { 72. } else { 42. }),
            egui::Sense::hover(),
        );
        if home && wide {
            ui.painter()
                .hline(bar.x_range(), bar.bottom() - 0.5, Stroke::new(1., p.border));
        }
        let mut left = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(bar)
                .layout(Layout::left_to_right(Align::Center)),
        );
        left.spacing_mut().item_spacing.x = 3.;
        let id = egui::Id::unique("navigation-history");
        let mut history = ui
            .data(|d| d.get_temp::<ScreenHistory>(id))
            .unwrap_or_default();
        history.visit(view.screen);
        for forward in [false, true] {
            let enabled = if forward {
                history.index + 1 < history.pages.len()
            } else {
                history.index > 0
            };
            if home && !enabled {
                continue;
            }
            let title = if forward {
                lang.tr("Вперёд", "Forward")
            } else {
                lang.tr("Назад", "Back")
            };
            let response = left
                .add_enabled_ui(enabled, |ui| {
                    let (r, response) =
                        ui.allocate_exact_size(Vec2::splat(32.), egui::Sense::click());
                    response.widget_info(|| {
                        egui::WidgetInfo::labeled(egui::Role::Button, enabled, title)
                    });
                    if response.hovered() {
                        ui.painter().rect_filled(r, 10., p.control);
                    }
                    let s = if forward { 1. } else { -1. };
                    let c = r.center();
                    let stroke = Stroke::new(1.7, p.text);
                    for dy in [-5., 5.] {
                        ui.painter().line_segment(
                            [c + egui::vec2(-s, dy), c + egui::vec2(4. * s, 0.)],
                            stroke,
                        );
                    }
                    ui.painter().line_segment(
                        [c + egui::vec2(-6. * s, 0.), c + egui::vec2(4. * s, 0.)],
                        stroke,
                    );
                    response
                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                        .on_hover_text(title)
                })
                .inner;
            if response.clicked() && enabled {
                history.index = if forward {
                    history.index + 1
                } else {
                    history.index - 1
                };
                actions.push(Action::Navigate(history.pages[history.index]));
            }
        }
        ui.data_mut(|d| d.insert_temp(id, history));
        if ui.ctx().content_rect().width() >= 960. {
            let label = if view.workspace_expanded {
                lang.tr("Показать меню", "Show navigation")
            } else {
                lang.tr("Развернуть рабочую область", "Expand workspace")
            };
            if widgets::expand_button(&mut left, &view.theme, view.workspace_expanded, label)
                .clicked()
            {
                view.workspace_expanded = !view.workspace_expanded;
            }
        }
        let profile = view
            .status
            .subscription_name
            .as_deref()
            .or_else(|| view.active_server().map(|r| r.subscription.as_str()))
            .filter(|t| !t.is_empty());
        if home && width >= 340. {
            left.add_space(8.);
            left.label(
                RichText::new(view.screen.label(lang))
                    .font(theme::sans(if wide { 24. } else { 18. }, 700))
                    .color(p.text),
            );
        } else if wide {
            left.add_space(8.);
            if let Some(title) = profile {
                let max_width = (width - 465.).clamp(72., 360.);
                left.add_sized(
                    [max_width, 32.],
                    egui::Label::new(
                        RichText::new(title)
                            .font(theme::sans(14., 600))
                            .color(p.text),
                    )
                    .truncate(),
                )
                .on_hover_text(title);
            }
        }
        let mut right = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(bar)
                .layout(Layout::right_to_left(Align::Center)),
        );
        right.spacing_mut().item_spacing.x = 6.;
        if header_icon(
            &mut right,
            &view.theme,
            if view.theme.dark {
                THEME_ICON_DARK
            } else {
                THEME_ICON_LIGHT
            },
            lang.tr("Сменить тему", "Change theme"),
        )
        .clicked()
        {
            actions.push(Action::ToggleTheme);
        }
        if header_icon(
            &mut right,
            &view.theme,
            "d7dc632f",
            Screen::Notifications.label(lang),
        )
        .clicked()
        {
            actions.push(Action::Navigate(Screen::Notifications));
        }
        if home {
            if let Some(name) = profile.filter(|_| wide) {
                let mut area = right.available_rect_before_wrap();
                area.min.x = left.min_rect().right() + 16.;
                area.max.x -= 6.;
                if area.width() > 48. {
                    let mut label = ui.new_child(
                        egui::UiBuilder::new()
                            .max_rect(area)
                            .layout(Layout::right_to_left(Align::Center)),
                    );
                    label
                        .add(
                            egui::Label::new(
                                RichText::new(name)
                                    .font(theme::sans(12., 400))
                                    .color(p.text_secondary),
                            )
                            .truncate(),
                        )
                        .on_hover_text(name);
                }
            }
            return;
        }
        let title = lang.tr("Поиск сервера", "Find server");
        let search = if wide {
            let (r, res) = right.allocate_exact_size(
                egui::vec2((width * 0.32).clamp(212., 310.), 36.),
                egui::Sense::click(),
            );
            let paint = right.painter();
            paint.rect(
                r,
                12.,
                p.surface,
                Stroke::new(1., if res.hovered() { p.accent } else { p.border }),
                egui::StrokeKind::Inside,
            );
            icons::paint(
                &right,
                "bd3a8118",
                Rect::from_center_size(r.left_center() + egui::vec2(19., 0.), Vec2::splat(16.)),
                p.text_secondary,
            );
            paint.text(
                r.left_center() + egui::vec2(35., 0.),
                egui::Align2::LEFT_CENTER,
                title,
                theme::sans(12.5, 500),
                p.text_secondary,
            );
            let key = Rect::from_center_size(
                r.right_center() - egui::vec2(33., 0.),
                egui::vec2(50., 21.),
            );
            paint.rect_filled(key, 6., p.control);
            paint.text(
                key.center(),
                egui::Align2::CENTER_CENTER,
                if cfg!(target_os = "macos") {
                    "Cmd K"
                } else {
                    "Ctrl K"
                },
                theme::sans(11., 600),
                p.text_secondary,
            );
            res.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, title));
            res.on_hover_cursor(egui::CursorIcon::PointingHand)
                .on_hover_text(title)
        } else {
            header_icon(&mut right, &view.theme, "bd3a8118", title)
        };
        let mut space = bar;
        space.min.x = left.min_rect().right() + 8.;
        space.max.x = right.min_rect().left() - 8.;
        screens::motif::paint(ui, view, space);
        if search.clicked() {
            screens::home::open_server_picker(ui);
        }
    }

    fn overlays(&mut self, ctx: &egui::Context) {
        if let Some(url) = self.view.confirm_remove.clone() {
            let name = self
                .view
                .subscriptions
                .iter()
                .find(|row| row.url == url)
                .map(|row| row.name.clone())
                .unwrap_or_else(|| url.clone());
            let lang = self.view.lang;
            let theme = self.view.theme.clone();
            if widgets::universal_dialog(
                ctx,
                "confirm-remove",
                &theme,
                lang.tr("Удалить подписку?", "Remove subscription?"),
                380.0,
                |ui, close| {
                    ui.label(RichText::new(&name).size(14.0).color(theme.palette.text));
                    ui.add_space(4.0);
                    widgets::muted(
                        ui,
                        &theme,
                        lang.tr(
                            "Серверы этой подписки исчезнут из списка.",
                            "Servers from this subscription will disappear.",
                        ),
                    );
                    ui.add_space(16.0);
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if widgets::primary_button(ui, &theme, lang.tr("Удалить", "Remove"), true)
                            .clicked()
                        {
                            self.actions.push(Action::RemoveSub(url.clone()));
                            *close = true;
                        }
                        ui.add_space(8.0);
                        if widgets::secondary_button(ui, &theme, lang.tr("Отмена", "Cancel"))
                            .clicked()
                        {
                            self.actions.push(Action::CancelRemove);
                            *close = true;
                        }
                    });
                },
            ) {
                self.actions.push(Action::CancelRemove);
            }
        }

        if self.view.toasts.is_empty() {
            return;
        }
        let theme = self.view.theme.clone();
        let mut dismiss_id: Option<u64> = None;
        egui::Area::new(Id::unique("nimbo-toasts"))
            .anchor(Align2::RIGHT_TOP, Vec2::new(-16.0, 16.0))
            .order(egui::Order::Foreground)
            .show(ctx, |ui| {
                ui.set_max_width(360.0);
                for toast in &self.view.toasts {
                    let age = toast.created.elapsed().as_secs_f32();
                    let opacity = if age > 3.6 {
                        (1.0 - (age - 3.6) / 0.26).clamp(0.0, 1.0)
                    } else {
                        1.0
                    };
                    if opacity <= 0.01 {
                        continue;
                    }
                    let color = widgets::toast_color(&theme, toast.kind);
                    let frame_resp = egui::Frame::new()
                        .fill(theme.palette.surface_strong.gamma_multiply(opacity))
                        .stroke(Stroke::new(
                            1.0,
                            theme::border_strong(&theme).gamma_multiply(opacity),
                        ))
                        .corner_radius(CornerRadius::same(14))
                        .inner_margin(Margin {
                            left: 14,
                            right: 10,
                            top: 10,
                            bottom: 10,
                        })
                        .shadow(egui::epaint::Shadow {
                            offset: [0, 8],
                            blur: 24,
                            spread: 0,
                            color: Color32::from_black_alpha((72.0 * opacity) as u8),
                        })
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 10.0;
                                let bar = ui
                                    .allocate_exact_size(
                                        Vec2::new(3.0, 20.0),
                                        eframe::egui::Sense::hover(),
                                    )
                                    .0;
                                ui.painter().rect_filled(
                                    bar,
                                    CornerRadius::same(2),
                                    color.gamma_multiply(opacity),
                                );
                                let icon_rect = ui
                                    .allocate_exact_size(
                                        Vec2::splat(16.0),
                                        eframe::egui::Sense::hover(),
                                    )
                                    .0;
                                icons::paint(
                                    ui,
                                    widgets::toast_icon_id(toast.kind),
                                    icon_rect,
                                    color.gamma_multiply(opacity),
                                );
                                ui.label(
                                    RichText::new(&toast.text)
                                        .font(theme::sans(13.0, 500))
                                        .color(theme.palette.text.gamma_multiply(opacity)),
                                );
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    let (close_rect, close_resp) = ui.allocate_exact_size(
                                        Vec2::splat(22.0),
                                        eframe::egui::Sense::click(),
                                    );
                                    if close_resp.hovered() {
                                        ui.painter().rect_filled(
                                            close_rect,
                                            CornerRadius::same(6),
                                            theme.palette.soft.gamma_multiply(opacity),
                                        );
                                    }
                                    ui.painter().text(
                                        close_rect.center(),
                                        Align2::CENTER_CENTER,
                                        "×",
                                        FontId::new(15.0, theme::golos(600)),
                                        theme.palette.text_secondary.gamma_multiply(opacity),
                                    );
                                    if close_resp.clicked() {
                                        dismiss_id = Some(toast.id);
                                    }
                                });
                            });
                        });
                    let _ = frame_resp;
                    ui.add_space(8.0);
                }
            });
        if let Some(id) = dismiss_id {
            self.view.dismiss_toast(id);
        }
        // Drive toast fade/slide at full native monitor refresh rate (120/144/240+ Hz)
        ctx.request_repaint();
    }

    fn shortcuts(&mut self, ctx: &egui::Context) {
        let mut navigate = None;
        let mut quit = false;
        let mut refresh = false;
        let mut toggle_theme = false;
        let mut focus_search = false;
        let mut ping_shortcut = false;
        let mut toggle_connection = false;
        ctx.input_mut(|input| {
            for (key, screen) in [
                (egui::Key::Num1, Screen::Home),
                (egui::Key::Num2, Screen::Profiles),
                (egui::Key::Num3, Screen::Statistics),
                (egui::Key::Num4, Screen::Routing),
                (egui::Key::Num5, Screen::Modules),
                (egui::Key::Num6, Screen::Applications),
                (egui::Key::Num7, Screen::Notifications),
                (egui::Key::Num8, Screen::Sync),
                (egui::Key::Num9, Screen::Settings),
                (egui::Key::Num0, Screen::Zapret),
            ] {
                if input.consume_key(egui::Modifiers::COMMAND, key) {
                    navigate = Some(screen);
                }
            }
            if input.consume_key(egui::Modifiers::COMMAND, egui::Key::Q) {
                quit = true;
            }
            if input.consume_key(egui::Modifiers::COMMAND, egui::Key::R) {
                refresh = true;
            }
            if input.consume_key(egui::Modifiers::COMMAND, egui::Key::T) {
                toggle_theme = true;
            }
            if input.consume_key(egui::Modifiers::COMMAND, egui::Key::F) {
                focus_search = true;
            }
            if input.consume_key(egui::Modifiers::COMMAND, egui::Key::P) {
                ping_shortcut = true;
            }
            if input.consume_key(
                egui::Modifiers::COMMAND | egui::Modifiers::SHIFT,
                egui::Key::C,
            ) {
                toggle_connection = true;
            }
        });
        if let Some(screen) = navigate {
            self.actions.push(Action::Navigate(screen));
        }
        if focus_search {
            if !matches!(self.view.screen, Screen::Profiles | Screen::Servers) {
                self.actions.push(Action::Navigate(Screen::Profiles));
            }
            self.view.focus_search = true;
        }
        if ping_shortcut {
            let opened = screens::profiles::opened_servers(ctx);
            if let Some(action) = shortcut_ping_action(&self.view, opened.as_deref()) {
                self.actions.push(action);
            }
        }
        if toggle_connection {
            self.actions.push(Action::ToggleConnection);
        }
        if quit {
            self.actions.push(Action::Quit);
        }
        if refresh {
            self.actions.push(Action::RefreshNews);
        }
        if toggle_theme {
            self.actions.push(Action::ToggleTheme);
        }
    }
}

pub(crate) fn shortcut_ping_action(view: &AppView, opened_sub: Option<&str>) -> Option<Action> {
    if view.busy == Some(Busy::Ping) {
        return Some(Action::CancelPing);
    }
    if view.screen == Screen::Servers {
        if let Some(url) = opened_sub
            .map(ToOwned::to_owned)
            .or_else(|| view.active_subscription().map(|s| s.url.clone()))
        {
            return Some(Action::PingSubscription(url));
        }
    }
    if !view.servers.is_empty() {
        return Some(Action::PingAll);
    }
    None
}

impl eframe::App for NimboApp {
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.pump(ctx);
        self.process_actions(ctx);
        if self.platform.quit_requested() {
            self.handle.exit(0);
        }
        let tray_snap = self.tray_snapshot(ctx);
        if let Some(tray) = &mut self.tray {
            tray.update(tray_snap);
        }
        if self.platform.window_in_tray() {
            ctx.request_repaint_after(Duration::from_millis(500));
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.shortcuts(&ctx);
        self.apply_ui_events();

        if self.platform.take_tray_dirty() {
            let tray_snap = self.tray_snapshot(&ctx);
            if let Some(tray) = &mut self.tray {
                tray.update(tray_snap);
            }
        }

        // Handle "minimize to tray" when the user clicks the window close button.
        if self.view.settings.minimize_to_tray
            && self.tray.is_some()
            && !self.platform.quit_requested()
            && ctx.input(|i| i.viewport().close_requested())
        {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.platform.hide_in_tray(&ctx);
        }

        // Skip painting and high-Hz VSync repaints when the window is minimized or 0x0 on Windows;
        // otherwise layout math (e.g. map/globe aspect ratios) runs on degenerate 0x0 rects.
        let minimized = self.platform.window_in_tray()
            || ctx.input(|i| {
                i.viewport().minimized == Some(true) || i.viewport().visible() == Some(false)
            })
            || ui.available_width() < 2.0
            || ui.available_height() < 2.0;
        if minimized {
            self.process_actions(&ctx);
            ctx.request_repaint_after(Duration::from_millis(500));
            return;
        }

        let launch = self.launch_start.get_or_insert_with(Instant::now).elapsed();
        let entering =
            self.view.settings.prefs.nav_icon_motion && launch < Duration::from_millis(880);
        if entering && launch < Duration::from_millis(600) {
            ui.disable();
        }
        shell_ui(ui, &mut self.view, &mut self.actions);
        if entering {
            launch_motion(ui, &self.view.theme, launch.as_secs_f32());
        }
        self.overlays(&ctx);
        self.process_actions(&ctx);

        // Native high-refresh-rate pacing when focused and animated; calm idle polling when unfocused.
        let focused = ctx.input(|i| i.focused);
        let animating = focused
            && (self.view.theme.seasonal
                || matches!(self.view.status.state, ConnState::Connecting)
                || self.view.busy == Some(Busy::Ping)
                || !self.view.toasts.is_empty());
        if animating {
            ctx.request_repaint();
        } else if self.view.about.loading {
            ctx.request_repaint_after(Duration::from_millis(120));
        } else {
            ctx.request_repaint_after(Duration::from_millis(500));
        }
    }

    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        let persisted = PersistedUi {
            screen: self.view.screen.route().to_owned(),
            hint_dismissed: self.hint_dismissed,
            notifications: self.view.notifications.clone(),
            sessions: self.view.stats.sessions.clone(),
        };
        eframe::set_value(storage, UI_STATE_KEY, &persisted);
    }

    fn on_exit(&mut self) {
        nimbo_desktop_core::commands::cleanup_runtime_for_exit(&self.handle);
    }
}

// ---------------------------------------------------------------- helpers

/// Window chrome plus the current page. Shared by the live app and the
/// snapshot tests so the sidebar, breadcrumb bar and content never diverge.
pub(crate) fn shell_ui(ui: &mut egui::Ui, view: &mut AppView, actions: &mut Vec<Action>) {
    let base = view.theme.clone();
    let appearance = crate::appearance::get(ui.ctx());
    let style = appearance.style;
    crate::glass::begin(ui.ctx(), style);
    crate::appearance::remember_source(ui.ctx(), &base);
    style.apply(&mut view.theme);
    let theme = view.theme.clone();
    let rect = ui.max_rect();
    if theme.seasonal {
        widgets::paint_gradient_3(ui, rect, theme.gradient);
        widgets::paint_top_glow(ui, rect, theme.palette.accent);
    } else {
        ui.painter()
            .rect_filled(rect, CornerRadius::ZERO, theme.palette.background);
    }
    style.backdrop(ui, rect, &theme);
    let body = ui.available_rect_before_wrap();
    let mode = match (ShellMode::for_width(body.width()), view.sidebar_collapsed) {
        (ShellMode::Narrow, _) => ShellMode::Narrow,
        (_, Some(true)) => ShellMode::Rail,
        (_, Some(false)) => ShellMode::Wide,
        (default, None) => default,
    };
    let central_rect = if view.workspace_expanded && mode != ShellMode::Narrow {
        body
    } else {
        match mode {
            ShellMode::Narrow => {
                let bar = Rect::from_min_max(
                    egui::pos2(body.left(), body.bottom() - 68.0),
                    body.right_bottom(),
                );
                bottom_nav(ui, view, actions, bar);
                Rect::from_min_max(body.min, egui::pos2(body.right(), bar.top()))
            }
            ShellMode::Rail | ShellMode::Wide => {
                let nav_width = if mode == ShellMode::Rail { 76.0 } else { 220.0 };
                let nav_rect = Rect::from_min_size(body.min, Vec2::new(nav_width, body.height()));
                let mut nav_ui = ui.new_child(
                    egui::UiBuilder::new()
                        .max_rect(nav_rect)
                        .layout(Layout::top_down(Align::Min)),
                );
                NimboApp::nav(view, &mut nav_ui, actions, mode == ShellMode::Rail);
                Rect::from_min_max(
                    egui::pos2(nav_rect.right(), body.top()),
                    body.right_bottom(),
                )
            }
        }
    };

    let mut central_ui = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(central_rect)
            .layout(Layout::top_down(Align::Min)),
    );
    NimboApp::central(view, &mut central_ui, actions, mode);

    if theme.seasonal {
        ui.ctx().request_repaint();
        let strip = Rect::from_min_max(
            egui::pos2(body.left(), body.top()),
            egui::pos2(body.right(), body.top() + 24.0),
        );
        let time = ui.ctx().input(|input| input.time) as f32;
        widgets::paint_garland(ui, strip, theme.garland, theme.garland_ice, time);
    }
    view.theme = base;
}

/// One reveal per process. No timer holds up startup or the VPN worker.
pub(crate) fn launch_motion(ui: &egui::Ui, theme: &Theme, seconds: f32) {
    let t = (seconds / 0.88).clamp(0., 1.);
    if t >= 1. {
        return;
    }
    let smooth = |x: f32| {
        let v = x.clamp(0., 1.);
        v * v * (3. - 2. * v)
    };
    let p = theme.palette;
    let bounds = ui.max_rect();
    let center = bounds.center();
    let painter = ui.painter();
    let fade = 1. - smooth((t - 0.64) / 0.36);
    let arrive = 1. - (1. - (t / 0.53).min(1.)).powi(3);
    let reveal = smooth((t - 0.14) / 0.4);
    painter.rect_filled(bounds, 0, p.background.gamma_multiply(fade));
    let offset = egui::vec2(-102. * reveal, 16. * (1. - arrive) - 14. * (1. - fade));
    let mark = center + offset;
    for ring in 0..3 {
        let phase = ((t - ring as f32 * 0.075) / 0.8).clamp(0., 1.);
        if phase <= 0. || phase >= 1. {
            continue;
        }
        for dot in 0..72 {
            let a = (dot as f32 / 72. + phase * 0.068) * std::f32::consts::TAU;
            let unit = Vec2::angled(a);
            let radius = 28. + phase * (185. + 18. * (3. * a + phase * 6.).sin());
            let alpha = (1. - phase) * 0.46 * fade;
            painter.circle_filled(
                center + unit * radius,
                1.8 - phase,
                p.accent.gamma_multiply(alpha),
            );
        }
    }
    let size = 66. * (0.42 + arrive * 0.58 + 0.07 * (t * 10.).sin());
    icons::paint(
        ui,
        "c7486d6a",
        Rect::from_center_size(mark, Vec2::splat(size)),
        p.text.gamma_multiply(fade),
    );
    if reveal > 0. {
        let mut words = painter.with_clip_rect(Rect::from_min_max(
            center + egui::vec2(-62., -75.),
            center + egui::vec2(-62. + 220. * reveal, 80.),
        ));
        words.set_opacity(fade * reveal);
        words.text(
            center + egui::vec2(34., offset.y),
            Align2::CENTER_CENTER,
            "nimbo",
            theme::display(52., 700),
            p.text,
        );
    }
    ui.ctx().request_repaint();
}

fn resolve_theme(prefs: &AppPreferences, system: Option<egui::Theme>) -> Theme {
    theme::resolve(ThemeOptions {
        mode: prefs.theme_mode,
        seasonal: prefs.seasonal_theme == "new_year",
        // Same rule as React `visualTheme.ts`: an untouched preset accent shows
        // the Signal accent of the theme; any chosen colour wins.
        accent: if prefs.accent_mode == nimbo_desktop_core::state::AccentMode::Preset
            && prefs
                .accent_color
                .eq_ignore_ascii_case(theme::DEFAULT_ACCENT_HEX)
        {
            None
        } else {
            theme::parse_hex(&prefs.accent_color)
        },
        system_dark: matches!(system, Some(egui::Theme::Dark)),
    })
}

fn core_pref(snapshot: &PersistedState) -> CorePref {
    match CorePreference::from(snapshot.core_profiles.preferred_core) {
        CorePreference::Auto => CorePref::Auto,
        CorePreference::Xray => CorePref::Xray,
        CorePreference::Awg => CorePref::Awg,
        CorePreference::Mihomo => CorePref::Mihomo,
    }
}

/// Core paired device -> sync page row.
fn sync_device_row(device: cross_sync::PairedDeviceView) -> SyncDeviceRow {
    let categories = device.categories;
    SyncDeviceRow {
        id: device.device_id,
        name: device.name,
        platform: device.platform,
        os_name: device.os_name,
        last_seen_ms: device.last_seen_ms,
        auto_sync: device.auto_sync,
        subscriptions: device.last_subscription_count,
        subscription_names: device.last_subscription_names,
        app_version: device.app_version.unwrap_or_default(),
        created_at_ms: device.created_at_ms,
        categories: [
            categories.subscriptions,
            categories.appearance,
            categories.connection,
            categories.automation,
            categories.routing,
        ],
    }
}

/// Sync page category toggles (subscriptions, appearance, connection, automation, routing).
fn sync_categories(
    [subscriptions, appearance, connection, automation, routing]: [bool; 5],
) -> cross_sync::SyncCategories {
    cross_sync::SyncCategories {
        subscriptions,
        appearance,
        connection,
        automation,
        routing,
    }
}

fn status_view(status: &AppStatus, snapshot: &PersistedState, lang: Lang) -> StatusView {
    let state = match status.state {
        ConnectionState::Disconnected => ConnState::Disconnected,
        ConnectionState::Connecting => ConnState::Connecting,
        ConnectionState::Connected => ConnState::Connected,
        ConnectionState::ServiceUnavailable => ConnState::Error,
    };
    let server_id = status.active_server_id.clone();
    let (server_name, protocol, subscription_name, ping_ms) = find_server(snapshot, &server_id);
    let uptime_secs = status
        .connected_at
        .map(|started| now_secs().saturating_sub(started))
        .filter(|seconds| *seconds > 0);
    let error = if matches!(state, ConnState::Error) {
        Some(
            lang.tr(
                "Служба подключения недоступна. Проверьте ядро в настройках.",
                "The connection service is unavailable. Check the core in Settings.",
            )
            .to_owned(),
        )
    } else {
        None
    };
    StatusView {
        state,
        server_id,
        server_name,
        protocol,
        subscription_name,
        ping_ms,
        uptime_secs,
        error,
        mode: status.connection_mode,
        socks_port: status.socks_port,
    }
}

fn find_server(
    snapshot: &PersistedState,
    id: &Option<String>,
) -> (Option<String>, Option<String>, Option<String>, Option<u64>) {
    let Some(id) = id else {
        return (None, None, None, None);
    };
    for subscription in &snapshot.subscriptions {
        if let Some(server) = subscription.servers.iter().find(|server| &server.id == id) {
            return (
                Some(server.name.clone()),
                Some(protocol_label(&server.protocol)),
                Some(subscription_name(subscription)),
                snapshot.server_pings.get(id).copied(),
            );
        }
    }
    (None, None, None, None)
}

fn server_rows(snapshot: &PersistedState) -> Vec<model::ServerRow> {
    let mut rows = Vec::new();
    for subscription in &snapshot.subscriptions {
        for server in &subscription.servers {
            rows.push(model::ServerRow {
                id: server.id.clone(),
                name: server.name.clone(),
                protocol: protocol_label(&server.protocol),
                subscription: subscription_name(subscription),
                subscription_url: subscription.url.clone(),
                ping_ms: snapshot.server_pings.get(&server.id).copied(),
                active: snapshot.active_server_id.as_deref() == Some(server.id.as_str()),
            });
        }
    }
    rows
}

fn subscription_rows(snapshot: &PersistedState) -> Vec<model::SubscriptionRow> {
    snapshot
        .subscriptions
        .iter()
        .map(|subscription| {
            let sub_name = subscription_name(subscription);
            let used = subscription.info.as_ref().and_then(|info| info.used());
            let total = subscription.info.as_ref().and_then(|info| info.total);
            let expire = subscription
                .info
                .as_ref()
                .and_then(|info| info.expire)
                .filter(|value| *value != -1);
            let mihomo_profile_id = snapshot
                .core_profiles
                .profiles
                .iter()
                .find(|profile| {
                    matches!(profile.kind, nimbo_mihomo::ProfileKind::MihomoYaml)
                        && profile.name.eq_ignore_ascii_case(&sub_name)
                })
                .map(|profile| profile.id.clone());
            model::SubscriptionRow {
                url: subscription.url.clone(),
                name: sub_name,
                servers: subscription.servers.len(),
                fetched_at_ms: subscription.fetched_at,
                interval_minutes: subscription.meta.update_interval_minutes,
                show_on_home: subscription.meta.show_on_home.unwrap_or(true),
                used_bytes: used,
                total_bytes: total,
                expire,
                mihomo_profile_id,
            }
        })
        .collect()
}

fn subscription_name(subscription: &Subscription) -> String {
    subscription
        .name
        .clone()
        .filter(|name| !name.trim().is_empty())
        .unwrap_or_else(|| format::compact_url(&subscription.url))
}

fn protocol_label(protocol: &Protocol) -> String {
    match protocol {
        Protocol::Vless(_) => "VLESS",
        Protocol::Vmess(_) => "VMess",
        Protocol::Trojan(_) => "Trojan",
        Protocol::Shadowsocks(_) => "Shadowsocks",
        Protocol::Hysteria2(_) => "Hysteria2",
        Protocol::Naive(_) => "NaiveProxy",
        Protocol::Awg(_) => "AmneziaWG",
        Protocol::TrustTunnel(_) => "TrustTunnel",
    }
    .into()
}

fn stats_view(stats: &TrafficStats, previous: StatsView) -> StatsView {
    let route = stats.route_traffic.as_ref();
    StatsView {
        connected: stats.session_available,
        session_up: stats.session_upload,
        session_down: stats.session_download,
        month_up: stats.monthly_upload,
        month_down: stats.monthly_download,
        all_up: stats.all_time_upload,
        all_down: stats.all_time_download,
        proxy_up: route.map(|row| row.proxy_upload).unwrap_or(0),
        proxy_down: route.map(|row| row.proxy_download).unwrap_or(0),
        direct_up: route.map(|row| row.direct_upload).unwrap_or(0),
        direct_down: route.map(|row| row.direct_download).unwrap_or(0),
        tcp: stats.tcp_connections.unwrap_or(0),
        udp: stats.udp_connections.unwrap_or(0),
        up_bps: stats.upload_speed,
        down_bps: stats.download_speed,
        month_period: stats.monthly_period.clone(),
        ..previous
    }
}

/// Flattens the six target lists of a routing profile in React's order.
fn stats_rules(profile: &nimbo_desktop_core::state::RoutingProfile) -> Vec<model::RuleRow> {
    use model::RuleAction::{Block, Direct, Proxy};
    [
        (&profile.block_domains, Block, false),
        (&profile.block_ips, Block, true),
        (&profile.proxy_domains, Proxy, false),
        (&profile.proxy_ips, Proxy, true),
        (&profile.direct_domains, Direct, false),
        (&profile.direct_ips, Direct, true),
    ]
    .into_iter()
    .flat_map(|(items, action, ip)| {
        items
            .iter()
            .map(|item| item.trim())
            .filter(|item| !item.is_empty())
            .map(move |item| model::RuleRow {
                target: item.to_owned(),
                action,
                ip,
            })
    })
    .collect()
}

/// `recordAppTraffic` of the React store: spreads the session byte delta since
/// the last sample over processes with proxied connections, by connection count.
pub(crate) fn record_app_traffic(stats: &mut StatsView) {
    let Some((down, up)) = stats.session_last else {
        return;
    };
    let (mark_down, mark_up) = stats.app_traffic_mark;
    let delta_down = down.saturating_sub(mark_down) as f64;
    let delta_up = up.saturating_sub(mark_up) as f64;
    stats.app_traffic_mark = (down, up);
    if delta_down + delta_up == 0.0 {
        return;
    }
    let mut weights = std::collections::BTreeMap::<String, f64>::new();
    for row in &stats.connections {
        let name = row.process.trim();
        if row.route == "proxy" && !name.is_empty() {
            *weights.entry(name.to_owned()).or_default() += 1.0;
        }
    }
    let total: f64 = weights.values().sum();
    if total == 0.0 {
        return;
    }
    for (name, count) in weights {
        let share = count / total;
        let entry = stats.app_traffic.entry(name).or_default();
        entry.0 += delta_down * share;
        entry.1 += delta_up * share;
    }
}

/// `closeSession` of the React store: records the finished session (newest
/// first) unless it carried no traffic and lasted under five seconds.
pub(crate) fn close_session(stats: &mut StatsView, started_ms: u64, ended_ms: u64) {
    let Some((download, upload)) = stats.session_last else {
        return;
    };
    if download + upload == 0 && ended_ms.saturating_sub(started_ms) < 5_000 {
        return;
    }
    let (server_id, server_name, ping) = stats.session_server.clone().unwrap_or_default();
    let mut apps: Vec<model::SessionApp> = stats
        .app_traffic
        .iter()
        .map(|(name, (down, up))| model::SessionApp {
            name: name.clone(),
            bytes: (down + up).round() as u64,
        })
        .filter(|app| app.bytes > 0)
        .collect();
    apps.sort_by_key(|a| std::cmp::Reverse(a.bytes));
    apps.truncate(8);
    let record = model::SessionRecord {
        id: started_ms.to_string(),
        started_at_ms: started_ms,
        ended_at_ms: ended_ms,
        server_id,
        server_name: server_name.trim().to_owned(),
        download,
        upload,
        ping,
        apps,
    };
    stats.sessions.retain(|row| row.id != record.id);
    stats.sessions.insert(0, record);
    stats.sessions.truncate(model::SESSION_HISTORY_LIMIT);
}

fn notif_kind(kind: ToastKind) -> NotificationKind {
    match kind {
        ToastKind::Success => NotificationKind::Ready,
        ToastKind::Error => NotificationKind::Error,
        ToastKind::Info => NotificationKind::Activity,
    }
}

fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .unwrap_or_default()
}

fn friendly_subscription_error(code: &str) -> String {
    if code.contains("MIHOMO_FULL_PROFILE_REQUIRED") {
        return "Это полный профиль Mihomo: импортируйте его как профиль ядра.".into();
    }
    if code.contains("HTTP") || code.contains("status") {
        return format!("Подписка вернула ошибку: {code}");
    }
    format!("Не удалось загрузить подписку: {code}")
}

fn nav_item(
    ui: &mut egui::Ui,
    theme: &Theme,
    selected: bool,
    label: &str,
    screen: Screen,
    badge: Option<usize>,
    height: f32,
) -> egui::Response {
    let p = theme.palette;
    let width = ui.available_width();
    let rail = width < 100.;
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, height), egui::Sense::click());
    let response = response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(label);
    use crate::appearance::Style;
    let style = crate::appearance::get(ui.ctx()).style;
    if style == Style::Glass {
        let radius = (height / 2.).min(21.) as u8;
        let face = rect.shrink2(Vec2::new(if rail { 3. } else { 0. }, 1.));
        if selected {
            ui.painter().rect_filled(
                face,
                radius,
                p.accent
                    .gamma_multiply(if theme.dark { 0.14 } else { 0.10 }),
            );
        } else if response.hovered() {
            ui.painter().rect_filled(face, radius, p.text.gamma_multiply(0.055));
        }
    } else if selected || response.hovered() {
        let fill = if selected {
            p.accent
                .gamma_multiply(if style == Style::Material { 0.20 } else { 0.14 })
        } else {
            p.surface_strong
        };
        let round = if style == Style::Material { 24 } else { 12 };
        ui.painter().rect_filled(rect, round, fill);
    }
    if selected && style != Style::Material && style != Style::Glass {
        let indicator = Rect::from_center_size(
            rect.left_center() + Vec2::new(2., 0.),
            Vec2::new(4., height * 0.5),
        );
        ui.painter()
            .rect_filled(indicator, CornerRadius::same(2), p.accent);
    }
    let ink = if selected || response.hovered() {
        p.text
    } else {
        p.text_secondary
    };
    let center = if rail {
        rect.center()
    } else {
        rect.left_center() + Vec2::new(24., 0.)
    };
    let icon = Rect::from_center_size(center, Vec2::splat(20.));
    icons::paint(
        ui,
        nav_icon(screen),
        icon,
        if selected { p.accent } else { ink },
    );
    if !rail {
        ui.painter().text(
            icon.right_center() + Vec2::new(11., 0.),
            Align2::LEFT_CENTER,
            label,
            theme::sans(13., if selected { 700 } else { 500 }),
            ink,
        );
    }
    if let Some(count) = badge {
        if rail {
            ui.painter()
                .circle_filled(icon.right_top() + Vec2::new(3., 1.), 4., p.amber);
        } else {
            let count = if count > 99 {
                "99+".to_owned()
            } else {
                count.to_string()
            };
            let pill = Rect::from_center_size(
                rect.right_center() - Vec2::new(22., 0.),
                Vec2::new(30., 20.),
            );
            ui.painter()
                .rect_filled(pill, CornerRadius::same(10), p.accent);
            ui.painter().text(
                pill.center(),
                Align2::CENTER_CENTER,
                count,
                theme::sans(11., 700),
                p.on_accent(),
            );
        }
    }
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::accesskit::Role::Button, true, selected, label)
    });
    response
}

/// Sidebar icon ids from `assets/icons/index.json` (`.signal-nav-icon`).
fn nav_icon(screen: Screen) -> &'static str {
    match screen {
        Screen::Home => "fde303d9",
        Screen::Widgets => "4fdd22d8",
        Screen::Profiles | Screen::Servers | Screen::Mihomo => "b79d9af9",
        Screen::Statistics => "eb56aae6",
        Screen::Gaming => "gaming",
        Screen::Zapret => "settings-zap",
        Screen::Routing => "f851eac4",
        Screen::Modules => "4fdd22d8",
        Screen::Applications => "b35d4553",
        Screen::Notifications => "efe1c72a",
        Screen::Sync => "45b38899",
        Screen::Settings | Screen::About => "63ce2271",
    }
}

fn sidebar_toggle(ui: &egui::Ui, rect: Rect, theme: &Theme, hovered: bool, expand: bool) {
    let p = theme.palette;
    let outline = Rect::from_center_size(rect.center(), Vec2::new(20., 16.));
    let ink = if hovered { p.text } else { p.text_secondary };
    if hovered {
        ui.painter()
            .rect_filled(rect, CornerRadius::same(9), p.surface_strong);
    }
    let stroke = Stroke::new(1.6, ink);
    ui.painter().rect_stroke(
        outline,
        CornerRadius::same(4),
        stroke,
        egui::StrokeKind::Inside,
    );
    ui.painter().vline(
        outline.left() + if expand { 5. } else { 8. },
        outline.y_range(),
        stroke,
    );
}

fn sidebar_brand(ui: &mut egui::Ui, theme: &Theme, view: &mut AppView) {
    // React `.signal-rail-brand`: padding 0 10 28; 30 px mark (radius 9, card
    // fill, strong border) + "nimbo" Manrope 25/700 and the version at 10 px.
    let width = ui.available_width();
    let top_extra = if theme.seasonal { 6.0 } else { 0.0 };
    let (rect, _) =
        ui.allocate_exact_size(Vec2::new(width, 58.0 + top_extra), egui::Sense::hover());
    let base_top = rect.top() + top_extra;
    let mark = Rect::from_min_size(
        egui::pos2(rect.left() + 10.0, base_top + 11.0),
        Vec2::splat(30.0),
    );
    ui.painter().rect(
        mark,
        CornerRadius::same(9),
        theme.palette.surface_strong,
        Stroke::new(1.0, theme::border_strong(theme)),
        egui::StrokeKind::Inside,
    );
    // The cloud of `.connection-state-morph` (26 px, filled).
    icons::paint(
        ui,
        "c7486d6a",
        Rect::from_center_size(mark.center(), Vec2::splat(26.0)),
        theme.palette.text,
    );
    if theme.seasonal {
        widgets::paint_santa_hat(ui, mark);
    }
    let name = egui::text::LayoutJob::single_section(
        "nimbo".to_owned(),
        egui::TextFormat {
            font_id: theme::display(25.0, 700),
            color: theme.palette.text,
            extra_letter_spacing: -1.0,
            line_height: Some(36.25),
            ..Default::default()
        },
    );
    let galley = ui.painter().layout_job(name);
    ui.painter().galley(
        egui::pos2(mark.right() + 10.0, base_top),
        galley,
        theme.palette.text,
    );
    ui.painter().text(
        egui::pos2(mark.right() + 10.0, base_top + 39.0),
        Align2::LEFT_TOP,
        version_label(env!("CARGO_PKG_VERSION")),
        theme::sans(10.0, 400),
        theme.palette.text_secondary,
    );
    let collapse = Rect::from_center_size(
        egui::pos2(rect.right() - 18., base_top + 26.),
        Vec2::splat(36.),
    );
    let collapse_resp = ui
        .interact(
            collapse,
            egui::Id::NULL.with("sidebar-collapse"),
            egui::Sense::click(),
        )
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(view.lang.tr("Свернуть панель", "Collapse sidebar"));
    collapse_resp.widget_info(|| {
        egui::WidgetInfo::labeled(
            egui::Role::Button,
            true,
            view.lang.tr("Свернуть панель", "Collapse sidebar"),
        )
    });
    if collapse_resp.clicked() {
        view.sidebar_collapsed = Some(true);
    }
    sidebar_toggle(ui, collapse, theme, collapse_resp.hovered(), false);
}

fn version_label(version: &str) -> String {
    if let Some((base, beta)) = version.split_once("-beta.") {
        format!("v{base} β{beta}")
    } else {
        format!("v{version}")
    }
}

#[derive(Clone, Default)]
struct ScreenHistory {
    observed: Option<Screen>,
    pages: Vec<Screen>,
    index: usize,
}

impl ScreenHistory {
    fn visit(&mut self, screen: Screen) {
        // Navigation is dispatched after drawing. Ignore redraws of the old page
        // until the new selection is reflected in the view.
        if self.observed == Some(screen) {
            return;
        }
        self.observed = Some(screen);
        if self.pages.get(self.index) == Some(&screen) {
            return;
        }
        if self.pages.is_empty() && screen != Screen::Home {
            self.pages.push(Screen::Home);
        }
        self.pages.truncate(self.index + 1);
        if self.pages.len() >= 32 {
            self.pages.remove(0);
        }
        self.pages.push(screen);
        self.index = self.pages.len() - 1;
    }
}

fn header_icon(ui: &mut egui::Ui, theme: &Theme, icon: &str, label: &str) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(36.), egui::Sense::click());
    let p = theme.palette;
    ui.painter().rect(
        rect,
        12.,
        if response.hovered() {
            p.control
        } else {
            p.surface
        },
        Stroke::new(1., p.border),
        egui::StrokeKind::Inside,
    );
    icons::paint(
        ui,
        icon,
        Rect::from_center_size(rect.center(), Vec2::splat(18.)),
        p.text,
    );
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label));
    response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(label)
}

fn nav_status(ui: &mut egui::Ui, theme: &Theme, view: &AppView, rail: bool) -> egui::Response {
    let p = theme.palette;
    let (label, color) = match view.status.state {
        ConnState::Connected => (view.lang.tr("Подключено", "Connected"), p.green),
        ConnState::Connecting => (view.lang.tr("Подключение", "Connecting"), p.amber),
        ConnState::Error => (view.lang.tr("Ошибка VPN", "VPN error"), p.red),
        ConnState::Disconnected => (
            view.lang.tr("Не подключено", "Disconnected"),
            p.text_secondary,
        ),
    };
    let (rect, response) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), 44.), egui::Sense::click());
    let response = response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(format!(
            "VPN · {} · {}",
            label,
            Screen::Home.label(view.lang)
        ));
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label));
    ui.painter().rect_filled(
        rect,
        CornerRadius::same(12),
        if response.hovered() {
            p.surface_strong
        } else {
            p.background
        },
    );
    let dot = if rail {
        rect.center()
    } else {
        rect.left_center() + Vec2::new(21., 0.)
    };
    ui.painter()
        .circle_filled(dot, 9., color.gamma_multiply(0.16));
    ui.painter().circle_filled(dot, 4., color);
    if !rail {
        ui.painter().text(
            dot + Vec2::new(17., 0.),
            Align2::LEFT_CENTER,
            label,
            theme::sans(12., 600),
            p.text,
        );
        icons::paint(
            ui,
            "82257366",
            Rect::from_center_size(rect.right_center() - Vec2::new(18., 0.), Vec2::splat(16.)),
            p.text_secondary,
        );
    }
    response
}

impl NimboApp {
    fn apply_ui_events(&mut self) {
        use nimbo_desktop_core::platform::{LogLevel, UiEvent};
        for event in self.platform.take_events() {
            match event {
                UiEvent::Notification { title, body } => {
                    self.view.push_toast(
                        if body.trim().is_empty() {
                            title
                        } else {
                            format!("{title}: {body}")
                        },
                        ToastKind::Info,
                    );
                }
                UiEvent::Navigate { route } => {
                    if let Some(screen) = Screen::from_route(route.trim_start_matches('/')) {
                        self.view.screen = screen;
                    }
                }
                UiEvent::Log {
                    level: LogLevel::Warn | LogLevel::Error,
                    message,
                } => {
                    self.view.push_toast(message, ToastKind::Error);
                }
                _ => {}
            }
        }
    }
}

/// Theme toggle icons (`assets/icons`): moon in the dark theme, sun in the light one.
const THEME_ICON_DARK: &str = "60c40d6e";
const THEME_ICON_LIGHT: &str = "theme-sun";

/// Shell layout by window width, as in React `desktop-shell.css`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum ShellMode {
    Wide,
    Rail,
    Narrow,
}

impl ShellMode {
    pub(crate) fn for_width(width: f32) -> Self {
        if width >= 1080.0 {
            Self::Wide
        } else if width >= 960.0 {
            Self::Rail
        } else {
            Self::Narrow
        }
    }
}

/// React `.app-bottom-nav` (< 960 px): four primary destinations, 68 px bar,
/// surface fill with a top border; items 56 px, 22 px icon, 11 px label,
/// active = card fill. Detail and utility pages light up their owner.
fn bottom_nav(ui: &mut egui::Ui, view: &AppView, actions: &mut Vec<Action>, bar: Rect) {
    let theme = &view.theme;
    let painter = ui.painter().clone();
    painter.rect_filled(bar, CornerRadius::ZERO, theme.palette.surface);
    painter.rect_filled(
        Rect::from_min_max(bar.min, egui::pos2(bar.right(), bar.top() + 1.0)),
        CornerRadius::ZERO,
        theme.palette.border,
    );
    let owner = match view.screen {
        Screen::Home => Screen::Home,
        Screen::Profiles | Screen::Servers | Screen::Mihomo => Screen::Profiles,
        Screen::Statistics => Screen::Statistics,
        Screen::Gaming => Screen::Gaming,
        Screen::Zapret => Screen::Zapret,
        _ => Screen::Settings,
    };
    let items = [
        Screen::Home,
        Screen::Profiles,
        Screen::Statistics,
        Screen::Gaming,
        Screen::Zapret,
        Screen::Settings,
    ];
    let inner = Rect::from_min_max(
        egui::pos2(bar.left() + 8.0, bar.top() + 6.0),
        egui::pos2(bar.right() - 8.0, bar.bottom() - 6.0),
    );
    let width = inner.width() / items.len() as f32;
    for (index, screen) in items.into_iter().enumerate() {
        let item = Rect::from_min_size(
            egui::pos2(inner.left() + width * index as f32, inner.top()),
            Vec2::new(width, inner.height()),
        );
        let response = ui
            .interact(
                item,
                egui::Id::NULL.with(("bottom-nav", screen as u8)),
                egui::Sense::click(),
            )
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .on_hover_text(screen.label(view.lang));
        let selected = owner == screen;
        if selected {
            painter.rect_filled(item, CornerRadius::same(12), theme.palette.surface_strong);
        }
        let color = if selected {
            theme.palette.text
        } else {
            theme.palette.text_secondary
        };
        let icon = Rect::from_center_size(
            egui::pos2(item.center().x, item.top() + 4.0 + 11.0),
            Vec2::splat(22.0),
        );
        icons::paint(ui, nav_icon(screen), icon, color);
        painter.text(
            egui::pos2(item.center().x, icon.bottom() + 4.0),
            Align2::CENTER_TOP,
            screen.label(view.lang),
            theme::sans(if width < 73.0 { 9.0 } else { 11.0 }, 400),
            color,
        );
        response.widget_info(|| {
            egui::WidgetInfo::selected(
                egui::accesskit::Role::Button,
                true,
                selected,
                screen.label(view.lang),
            )
        });
        if response.clicked() {
            actions.push(Action::Navigate(screen));
        }
    }
}

fn format_os_label(os: &str, os_version: &str) -> String {
    let os = os.trim();
    let ver = os_version.trim();
    if ver.is_empty() {
        return os.to_owned();
    }
    if os.eq_ignore_ascii_case("windows") {
        // Parse `Microsoft Windows [Version 10.0.26340.10147]` cleanly without duplicating "Windows".
        let num = ver
            .split('[')
            .nth(1)
            .and_then(|s| s.strip_suffix(']'))
            .map(|s| s.trim().trim_start_matches("Version").trim())
            .unwrap_or_else(|| {
                ver.trim_start_matches("Microsoft Windows")
                    .trim_start_matches("Windows")
                    .trim()
            });
        let build_num: u32 = num
            .split('.')
            .nth(2)
            .and_then(|s| s.parse().ok())
            .unwrap_or(0);
        let edition = if build_num >= 22000 {
            "Windows 11"
        } else if num.starts_with("10.") {
            "Windows 10"
        } else {
            "Windows"
        };
        return if num.is_empty() {
            edition.to_owned()
        } else {
            format!("{edition} ({num})")
        };
    }
    if os.is_empty()
        || ver
            .to_ascii_lowercase()
            .starts_with(&os.to_ascii_lowercase())
    {
        ver.to_owned()
    } else {
        format!("{os} {ver}")
    }
}
