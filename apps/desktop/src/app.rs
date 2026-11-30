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

use crate::model::{
    self, Action, AppRuleRow, AppView, Busy, ConnState, ConnectionRow, CorePref, LogRow,
    ModuleDraft, ModuleRow, NotificationKind, NotificationRow, PrefsPatch, RoutingRow, Screen,
    StatsView, StatusView, SyncDeviceRow, ToastKind,
};
use crate::platform::DesktopPlatform;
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
    Prefs(Result<Box<AppPreferences>, String>),
    Pings(Result<Vec<ServerPing>, String>),
    News(NewsSnapshot),
    Tun(Result<TunInstallStatus, String>),
    Stats(Result<TrafficStats, String>),
    Connections(Result<Vec<ActiveConnection>, String>),
    NetworkCheck(
        Result<nimbo_desktop_core::network_check::NetworkCheckReport, String>,
    ),
    UpdateChecked(Result<nimbo_desktop_core::updater::UpdateInfo, String>),
    UpdateDownloaded(Result<std::path::PathBuf, String>),
    Mihomo(Result<Option<Toast>, String>),
    Apps(Vec<nimbo_desktop_core::commands::InstalledApp>),
    PickedApp(Result<Option<String>, String>),
    ImportedAppRules(
        Result<Option<Vec<nimbo_desktop_core::state::AppProxyRule>>, String>,
    ),
}

#[derive(Debug, Default, serde::Serialize, serde::Deserialize)]
struct PersistedUi {
    #[serde(default)]
    screen: String,
    #[serde(default)]
    hint_dismissed: bool,
    #[serde(default)]
    notifications: Vec<NotificationRow>,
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
    news_inflight: bool,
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
        view.screen = Screen::from_route(&persisted.screen).unwrap_or(Screen::Home);
        if let Some(route) = initial_route
            .as_deref()
            .and_then(Screen::from_route)
        {
            view.screen = route;
        }
        view.notifications = persisted.notifications.clone();
        view.notifications.truncate(60);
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
            news_inflight: false,
        };

        let device = commands::get_device_info();
        app.view.about.device_id = device.hwid.clone();
        app.view.about.hostname = device.hostname.clone();
        app.view.about.os = format!("{} {}", device.os, device.os_version);
        app.view.about.user_agent = device.user_agent.clone();
        app.view.new_year_hint = theme::seasonal_hint_visible(
            news::now_epoch_millis(),
            app.prefs.seasonal_theme == "new_year",
            app.hint_dismissed,
        );
        app.reload_routing();
        app.reload_modules();
        app.reload_app_rules();
        app.reload_sync_devices();
        app.reload_mihomo();
        app.view.settings.run_through_menu =
            commands::get_run_through_nimbo_context_menu_enabled().unwrap_or(false);
        app.refresh_now();
        app.tray = Tray::new(
            &app.view.theme,
            app.view.lang,
            app.view.status.state == ConnState::Connected,
        );
        app.refresh_news(&cc.egui_ctx, false);

        if app.prefs.ping_on_launch && !app.view.servers.is_empty() {
            let ids: Vec<String> = app.view.servers.iter().map(|row| row.id.clone()).collect();
            let toast = app.ping(ids, &cc.egui_ctx);
            if toast {
                app.view.busy = Some(Busy::Ping);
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
        let status = commands::get_status(state);
        let snapshot = state.snapshot();
        self.view.status = status_view(&status, &snapshot, self.view.lang);
        self.view.settings.connection_mode = snapshot.connection_mode;
        self.view.settings.ad_blocking = snapshot.preferences.ad_blocking_enabled;
        self.view.servers = server_rows(&snapshot);
        self.view.subscriptions = subscription_rows(&snapshot);
        self.view.routing_active = snapshot.active_routing_profile.clone();
        self.view.about.build = option_env!("NIMBO_GIT_SHA").unwrap_or("dev").to_owned();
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
        self.view.mihomo.profiles = value
            .get("profiles")
            .and_then(|value| value.as_array())
            .map(|profiles| {
                profiles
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
                    .collect()
            })
            .unwrap_or_default();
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
                rules: module.text.lines().filter(|line| !line.trim().is_empty()).count(),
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
            .map(|device| SyncDeviceRow {
                id: device.device_id,
                name: device.name,
                platform: device.platform,
                os_name: device.os_name,
                last_seen_ms: device.last_seen_ms,
                auto_sync: device.auto_sync,
                subscriptions: device.last_subscription_count,
            })
            .collect();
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

    fn refresh_connections(&self, ctx: &egui::Context) {
        let handle = self.handle.clone();
        self.spawn(ctx, async move {
            Msg::Connections(commands::list_active_connections(handle.state()).await)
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
                self.view
                    .push_toast(self.view.lang.tr("Приложение добавлено", "App added"), ToastKind::Success);
            }
            Err(error) => screens::backend_error(&mut self.view, error),
        }
    }

    fn apply_preferences(&mut self, prefs: AppPreferences, ctx: &egui::Context) {
        self.prefs = prefs;
        let snapshot = self.handle.state().snapshot();
        let theme = resolve_theme(&self.prefs, ctx.system_theme());
        let lang = Lang::resolve(self.prefs.language);
        let helper_installed = self.view.settings.helper_installed;
        let helper_running = self.view.settings.helper_running;
        let tun_ready = self.view.settings.tun_ready;
        let tun_message = self.view.settings.tun_message.clone();
        self.view.settings = model::settings_from(
            &self.prefs,
            core_pref(&snapshot),
            snapshot.connection_mode,
        );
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
        let handle = self.handle.clone();
        self.spawn(ctx, async move {
            let result = commands::ping_servers(handle.clone(), handle.state(), ids).await;
            Msg::Pings(result)
        });
        true
    }

    fn connect(&mut self, id: String, ctx: &egui::Context) {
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
            let result = commands::connect_server(handle.clone(), handle.state(), id).await;
            match result {
                Ok(_) => Msg::Done(Ok(Some(Toast::success(
                    lang.tr("Подключено", "Connected"),
                )))),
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
                Ok(_) => Msg::Done(Ok(Some(Toast::info(
                    lang.tr("Отключено", "Disconnected"),
                )))),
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

    fn pump(&mut self, ctx: &egui::Context) {
        for event in tray::poll_events() {
            match event {
                TrayEvent::Show => self.platform.show_main_window(),
                TrayEvent::Toggle => self.actions.push(Action::ToggleConnection),
                TrayEvent::Quit => {
                    self.handle.exit(0);
                }
            }
        }

        while let Ok(message) = self.rx.try_recv() {
            self.apply_message(message, ctx);
        }

        let now = Instant::now();
        if now.duration_since(self.last_status) >= Duration::from_secs(1) {
            self.last_status = now;
            self.refresh_now();
        }
        if self.view.screen == Screen::Statistics
            && now.duration_since(self.last_stats) >= Duration::from_secs(2)
        {
            self.last_stats = now;
            let handle = self.handle.clone();
            self.spawn(ctx, async move {
                Msg::Stats(commands::get_traffic_stats(handle.clone(), handle.state()).await)
            });
            match self.view.stats_tab {
                model::StatsTab::Connections => {
                    let handle = self.handle.clone();
                    self.spawn(ctx, async move {
                        Msg::Connections(commands::list_active_connections(handle.state()).await)
                    });
                }
                model::StatsTab::Logs => self.refresh_logs(),
                model::StatsTab::Traffic => {}
            }
        }
        self.view.prune_toasts(Duration::from_secs(5));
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
            Msg::Stats(result) => match result {
                Ok(stats) => self.view.stats = stats_view(&stats, self.view.stats.clone()),
                Err(error) => screens::backend_error(&mut self.view, error),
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
            Msg::UpdateDownloaded(result) => {
                self.view.updates.downloading = false;
                match result {
                    Ok(path) => {
                        let path = path.display().to_string();
                        self.view.updates.downloaded_path = Some(path.clone());
                        if let Err(error) = crate::platform::open_path(&path) {
                            self.view.updates.error = Some(error);
                        }
                    }
                    Err(error) => {
                        self.view.updates.error = Some(error);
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
            Msg::Connections(result) => match result {
                Ok(connections) => {
                    self.view.stats.connections = connections
                        .into_iter()
                        .map(|row| ConnectionRow {
                            protocol: row.protocol,
                            source: row.source,
                            destination: row.destination,
                            route: match row.route {
                                commands::ActiveConnectionRoute::Proxy => "proxy".into(),
                                commands::ActiveConnectionRoute::Direct => "direct".into(),
                                commands::ActiveConnectionRoute::Block => "block".into(),
                                commands::ActiveConnectionRoute::Unknown => "unknown".into(),
                            },
                            process: row.process,
                        })
                        .collect();
                }
                Err(_) => self.view.stats.connections.clear(),
            },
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
                                    self.view
                                        .lang
                                        .tr("Правил импортировано", "Rules imported")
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
            }
            Msg::Prefs(result) => {
                self.view.busy = None;
                match result {
                    Ok(prefs) => self.apply_preferences(*prefs, ctx),
                    Err(error) => screens::backend_error(&mut self.view, error),
                }
            }
            Msg::Pings(result) => {
                self.view.busy = None;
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
                self.view.about.error = if snapshot.items.is_empty()
                    && matches!(snapshot.origin, NewsOrigin::None)
                {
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

    fn handle_action(&mut self, action: Action, ctx: &egui::Context) {
        match action {
            Action::Navigate(screen) => {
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
                        match commands::reapply_runtime_config(handle.clone(), handle.state()).await {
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
                        match commands::reapply_runtime_config(handle.clone(), handle.state()).await {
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
                    let picked = tokio::task::spawn_blocking(commands::pick_mihomo_profile_file).await;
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
                self.spawn(ctx, async move {
                    let result = nimbo_desktop_core::mihomo_runtime::import_mihomo_profile_url(
                        handle.clone(),
                        handle.state(),
                        "Mihomo".to_owned(),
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
                    let result = nimbo_desktop_core::mihomo_runtime::remove_core_profile(
                        handle.state(),
                        id,
                    )
                    .await
                    .map(|_| {
                        Some(Toast::success(lang.tr(
                            "Профиль Mihomo удалён",
                            "Mihomo profile removed",
                        )))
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
                        Some(Toast::success(lang.tr(
                            "Mihomo TUN готов",
                            "Mihomo TUN is ready",
                        )))
                    });
                    Msg::Mihomo(result)
                });
            }
            Action::ToggleAdBlocking(enabled) => {
                self.handle_action(Action::PatchPreferences(PrefsPatch::AdBlocking(enabled)), ctx);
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
                        match commands::reapply_runtime_config(handle.clone(), handle.state()).await {
                            Ok(_) => Msg::Done(Ok(None)),
                            Err(error) => Msg::Done(Err(error)),
                        }
                    });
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
                    self.refresh_connections(ctx);
                }
            }
            Action::RefreshLogs => self.refresh_logs(),
            Action::ResetTraffic => {
                match commands::reset_traffic_totals(self.handle.state()) {
                    Ok(_) => {
                        self.refresh_stats(ctx);
                        self.view.push_toast(
                            self.view.lang.tr("Статистика сброшена", "Traffic reset"),
                            ToastKind::Success,
                        );
                    }
                    Err(error) => screens::backend_error(&mut self.view, error),
                }
            }
            Action::SyncStart => {
                let handle = self.handle.clone();
                let manager = self.sync.clone();
                self.spawn(ctx, async move {
                    match cross_sync::cross_sync_start(handle.state(), &manager).await {
                        Ok(_) => Msg::Done(Ok(Some(Toast::success(
                            "Откройте Nimbo на телефоне и отсканируйте код",
                        )))),
                        Err(error) => Msg::Done(Err(error)),
                    }
                });
            }
            Action::SyncRemoveDevice(id) => {
                match cross_sync::cross_sync_remove_device(self.handle.state(), id) {
                    Ok(devices) => {
                        self.view.sync_devices = devices
                            .into_iter()
                            .map(|device| SyncDeviceRow {
                                id: device.device_id,
                                name: device.name,
                                platform: device.platform,
                                os_name: device.os_name,
                                last_seen_ms: device.last_seen_ms,
                                auto_sync: device.auto_sync,
                                subscriptions: device.last_subscription_count,
                            })
                            .collect();
                    }
                    Err(error) => screens::backend_error(&mut self.view, error),
                }
            }
            Action::SetSyncAuto(id, enabled) => {
                match cross_sync::cross_sync_set_auto_sync(self.handle.state(), id, enabled) {
                    Ok(devices) => {
                        self.view.sync_devices = devices
                            .into_iter()
                            .map(|device| SyncDeviceRow {
                                id: device.device_id,
                                name: device.name,
                                platform: device.platform,
                                os_name: device.os_name,
                                last_seen_ms: device.last_seen_ms,
                                auto_sync: device.auto_sync,
                                subscriptions: device.last_subscription_count,
                            })
                            .collect();
                    }
                    Err(error) => screens::backend_error(&mut self.view, error),
                }
            }
            Action::Quit => {
                self.handle.exit(0);
            }
            Action::ToggleConnection => self.toggle_connection(ctx),
            Action::ConnectServer(id) => self.connect(id, ctx),
            Action::PingAll => {
                let ids: Vec<String> = self.view.servers.iter().map(|row| row.id.clone()).collect();
                if self.ping(ids, ctx) {
                    self.view.busy = Some(Busy::Ping);
                }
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
                        Ok(_) => {
                            Msg::SubDone(Ok(Some(Toast::success(
                                lang.tr("Подписка добавлена", "Subscription added"),
                            ))))
                        }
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
                    self.view.updates.downloaded_path = None;
                    let channel = self.view.settings.channel;
                    self.spawn(ctx, async move {
                        let result = nimbo_desktop_core::updater::check(
                            env!("CARGO_PKG_VERSION"),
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
                        self.view.updates.downloading = true;
                        self.view.updates.error = None;
                        self.spawn(ctx, async move {
                            Msg::UpdateDownloaded(
                                nimbo_desktop_core::updater::download(&asset).await,
                            )
                        });
                    }
                }
            }
            Action::ExportBackup => {
                match commands::export_app_backup(self.handle.state()) {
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
                }
            }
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

    fn title_bar(ui: &mut egui::Ui, theme: &Theme) {
        let width = ui.available_width();
        let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 32.0), egui::Sense::hover());
        let painter = ui.painter();
        painter.rect_filled(rect, CornerRadius::ZERO, theme.palette.background_deep);
        painter.rect_filled(
            Rect::from_min_max(
                egui::pos2(rect.left(), rect.bottom() - 1.0),
                rect.right_bottom(),
            ),
            CornerRadius::ZERO,
            theme.palette.border,
        );

        let drag_rect = Rect::from_min_max(
            rect.left_top(),
            egui::pos2(rect.right() - 102.0, rect.bottom()),
        );
        let drag = ui.interact(
            drag_rect,
            Id::unique("title-drag"),
            egui::Sense::click_and_drag(),
        );
        if drag.drag_started() {
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::StartDrag);
        }
        if drag.double_clicked() {
            let maximized = ui.ctx().input(|input| input.viewport().maximized.unwrap_or(false));
            ui.ctx()
                .send_viewport_cmd(egui::ViewportCommand::Maximized(!maximized));
        }
        let icon_rect = Rect::from_min_size(
            egui::pos2(rect.left() + 12.0, rect.top() + 8.0),
            Vec2::splat(16.0),
        );
        paint_cloud(painter, icon_rect.center(), theme.palette.text_secondary);
        painter.text(
            egui::pos2(icon_rect.right() + 8.0, rect.center().y),
            Align2::LEFT_CENTER,
            "Nimbo",
            FontId::new(12.0, egui::FontFamily::Proportional),
            theme.palette.text_secondary,
        );

        let buttons = [
            ("min", rect.right() - 102.0),
            ("max", rect.right() - 68.0),
            ("close", rect.right() - 34.0),
        ];
        for (kind, left) in buttons {
            let button_rect = Rect::from_min_size(
                egui::pos2(left, rect.top()),
                Vec2::new(34.0, 32.0),
            );
            let response = ui.interact(
                button_rect,
                Id::unique(("window-button", kind)),
                egui::Sense::click(),
            );
            let hovered = response.hovered();
            if hovered {
                let fill = if kind == "close" {
                    Color32::from_rgb(196, 43, 28)
                } else {
                    theme.palette.control
                };
                ui.painter().rect_filled(button_rect, CornerRadius::ZERO, fill);
            }
            let color = if hovered && kind == "close" {
                Color32::WHITE
            } else {
                theme.palette.text_secondary
            };
            let center = button_rect.center();
            let stroke = Stroke::new(1.1, color);
            match kind {
                "min" => {
                    ui.painter().line_segment(
                        [
                            egui::pos2(center.x - 5.0, center.y + 3.0),
                            egui::pos2(center.x + 5.0, center.y + 3.0),
                        ],
                        stroke,
                    );
                }
                "max" => {
                    ui.painter().rect_stroke(
                        Rect::from_center_size(center, Vec2::splat(9.0)),
                        CornerRadius::same(1),
                        stroke,
                        egui::StrokeKind::Inside,
                    );
                }
                _ => {
                    ui.painter().line_segment(
                        [
                            egui::pos2(center.x - 4.0, center.y - 4.0),
                            egui::pos2(center.x + 4.0, center.y + 4.0),
                        ],
                        stroke,
                    );
                    ui.painter().line_segment(
                        [
                            egui::pos2(center.x + 4.0, center.y - 4.0),
                            egui::pos2(center.x - 4.0, center.y + 4.0),
                        ],
                        stroke,
                    );
                }
            }
            if response.clicked() {
                match kind {
                    "min" => ui
                        .ctx()
                        .send_viewport_cmd(egui::ViewportCommand::Minimized(true)),
                    "max" => {
                        let maximized =
                            ui.ctx().input(|input| input.viewport().maximized.unwrap_or(false));
                        ui.ctx()
                            .send_viewport_cmd(egui::ViewportCommand::Maximized(!maximized));
                    }
                    _ => ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close),
                }
            }
        }
    }

    fn nav(view: &mut AppView, ui: &mut egui::Ui, actions: &mut Vec<Action>) {
        let theme = view.theme.clone();
        let lang = view.lang;
        let rect = ui.max_rect();
        ui.painter().rect_filled(rect, CornerRadius::ZERO, theme.palette.background);
        egui::Frame::new()
            .inner_margin(Margin::symmetric(14, 12))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    sidebar_logo(ui, &theme);
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let (rect, _) = ui.allocate_exact_size(Vec2::splat(22.0), egui::Sense::hover());
                        paint_chevron_left(ui.painter(), rect.center(), theme.palette.text_secondary);
                    });
                });
                ui.add_space(16.0);

                for screen in Screen::NAV {
                    if screen.has_sidebar_divider_before() {
                        ui.add_space(6.0);
                        egui::Frame::new()
                            .inner_margin(Margin::symmetric(10, 0))
                            .show(ui, |ui| widgets::divider(ui, &theme));
                        ui.add_space(8.0);
                    }
                    let selected = view.screen.nav_parent() == screen;
                    let response = nav_item(ui, &theme, selected, screen.label(lang), screen);
                    if response.clicked() {
                        actions.push(Action::Navigate(screen));
                    }
                }

                ui.with_layout(Layout::bottom_up(Align::Min), |ui| {
                    nav_status(ui, &theme, view);
                    ui.add_space(14.0);
                });
            });
        let border = Rect::from_min_max(
            egui::pos2(rect.right() - 1.0, rect.top()),
            egui::pos2(rect.right(), rect.bottom()),
        );
        ui.painter().rect_filled(border, CornerRadius::ZERO, theme.palette.border);
    }

    fn central(view: &mut AppView, ui: &mut egui::Ui, actions: &mut Vec<Action>) {
        let rect = ui.max_rect();
        let theme = view.theme.clone();
        if theme.seasonal {
            widgets::paint_gradient(ui, rect, theme.gradient[0], theme.gradient[2]);
        } else {
            ui.painter()
                .rect_filled(rect, CornerRadius::ZERO, theme.palette.background);
        }
        if theme.seasonal {
            widgets::paint_snow(
                ui,
                rect,
                theme.snow,
                ui.ctx().input(|input| input.time) as f32,
            );
        }

        Self::workspace_bar(view, ui, actions);
        widgets::divider(ui, &theme);
        egui::Frame::new()
            .inner_margin(Margin {
                left: 26,
                right: 26,
                top: 8,
                bottom: 36,
            })
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                screens::show(ui, view, actions, news::now_epoch_millis());
            });
    }

    fn workspace_bar(view: &mut AppView, ui: &mut egui::Ui, actions: &mut Vec<Action>) {
        let theme = view.theme.clone();
        let lang = view.lang;
        let screen = view.screen;
        let hostname = if view.about.hostname.trim().is_empty() {
            "NIMBO".to_owned()
        } else {
            view.about.hostname.to_uppercase()
        };
        let height = 61.0;
        let width = ui.available_width();
        let (rect, _) = ui.allocate_exact_size(Vec2::new(width, height), egui::Sense::hover());
        let mut child = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(rect.shrink2(Vec2::new(26.0, 0.0)))
                .layout(Layout::left_to_right(Align::Center)),
        );
        child.label(
            RichText::new(lang.tr("Рабочее пространство", "Workspace"))
                .size(13.0)
                .color(theme.palette.text_secondary),
        );
        child.add_space(10.0);
        child.label(
            RichText::new("/")
                .size(13.0)
                .color(theme.palette.text_secondary.gamma_multiply(0.6)),
        );
        child.add_space(10.0);
        child.label(
            RichText::new(screen.label(lang))
                .size(13.5)
                .color(theme.palette.text),
        );
        child.with_layout(Layout::right_to_left(Align::Center), |ui| {
            avatar_button(ui, &theme, actions);
            ui.add_space(10.0);
            if bell_button(ui, &theme, view.notification_count(NotificationKind::Error) > 0)
                .clicked()
            {
                actions.push(Action::Navigate(Screen::Notifications));
            }
            ui.add_space(12.0);
            ui.label(
                RichText::new(&hostname)
                    .size(13.0)
                    .color(theme.palette.text),
            );
        });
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
            egui::Window::new(lang.tr("Удалить подписку?", "Remove subscription?"))
                .id(Id::unique("confirm-remove"))
                .collapsible(false)
                .resizable(false)
                .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
                .show(ctx, |ui| {
                    ui.set_min_width(330.0);
                    ui.label(
                        RichText::new(&name)
                            .size(14.0)
                            .color(theme.palette.text),
                    );
                    widgets::muted(
                        ui,
                        &theme,
                        lang.tr(
                            "Серверы этой подписки исчезнут из списка.",
                            "Servers from this subscription will disappear.",
                        ),
                    );
                    ui.add_space(12.0);
                    ui.horizontal(|ui| {
                        if widgets::primary_button(ui, &theme, lang.tr("Удалить", "Remove"), true)
                            .clicked()
                        {
                            self.actions.push(Action::RemoveSub(url.clone()));
                        }
                        if widgets::secondary_button(ui, &theme, lang.tr("Отмена", "Cancel"))
                            .clicked()
                        {
                            self.actions.push(Action::CancelRemove);
                        }
                    });
                });
        }

        if self.view.toasts.is_empty() {
            return;
        }
        let theme = self.view.theme.clone();
        egui::Area::new(Id::unique("nimbo-toasts"))
            .anchor(Align2::RIGHT_BOTTOM, Vec2::new(-18.0, -18.0))
            .order(egui::Order::Foreground)
            .show(ctx, |ui| {
                ui.set_max_width(360.0);
                for toast in &self.view.toasts {
                    let color = widgets::toast_color(&theme, toast.kind);
                    egui::Frame::new()
                        .fill(theme.palette.surface_strong)
                        .stroke(Stroke::new(1.0, color.gamma_multiply(0.7)))
                        .corner_radius(CornerRadius::same(12))
                        .inner_margin(Margin::symmetric(14, 10))
                        .shadow(egui::epaint::Shadow {
                            offset: [0, 4],
                            blur: 14,
                            spread: 0,
                            color: Color32::from_black_alpha(60),
                        })
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                widgets::dot(ui, color);
                                ui.label(
                                    RichText::new(&toast.text)
                                        .size(12.5)
                                        .color(theme.palette.text),
                                );
                            });
                        });
                    ui.add_space(6.0);
                }
            });
        ctx.request_repaint_after(Duration::from_millis(250));
    }

    fn shortcuts(&mut self, ctx: &egui::Context) {
        let mut navigate = None;
        let mut quit = false;
        let mut refresh = false;
        let mut toggle_theme = false;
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
        });
        if let Some(screen) = navigate {
            self.actions.push(Action::Navigate(screen));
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

impl eframe::App for NimboApp {
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.pump(ctx);
        self.process_actions(ctx);
        if self.platform.quit_requested() {
            self.handle.exit(0);
        }
        if let Some(tray) = &mut self.tray {
            tray.update(
                self.view.lang,
                self.view.status.state == ConnState::Connected,
            );
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.pump(&ctx);
        self.shortcuts(&ctx);
        self.apply_ui_events();

        if let Some(tray) = &mut self.tray {
            tray.update(
                self.view.lang,
                self.view.status.state == ConnState::Connected,
            );
        }
        if self.platform.take_tray_dirty() {
            let _ = self.handle.refresh_tray();
        }

        shell_ui(ui, &mut self.view, &mut self.actions);
        self.overlays(&ctx);
        self.process_actions(&ctx);

        if self.view.theme.seasonal {
            ctx.request_repaint_after(Duration::from_millis(33));
        } else if self.view.about.loading {
            ctx.request_repaint_after(Duration::from_millis(200));
        } else {
            ctx.request_repaint_after(Duration::from_millis(500));
        }
    }

    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        let persisted = PersistedUi {
            screen: self.view.screen.route().to_owned(),
            hint_dismissed: self.hint_dismissed,
            notifications: self.view.notifications.clone(),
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
    let theme = view.theme.clone();
    let rect = ui.max_rect();
    if theme.seasonal {
        widgets::paint_gradient(
            ui,
            rect,
            theme.gradient[0],
            theme.gradient[2],
        );
    } else {
        ui.painter()
            .rect_filled(rect, CornerRadius::ZERO, theme.palette.background);
    }
    NimboApp::title_bar(ui, &theme);

    let body = ui.available_rect_before_wrap();
    let nav_rect = Rect::from_min_size(body.min, Vec2::new(225.0, body.height()));
    let central_rect =
        Rect::from_min_max(egui::pos2(nav_rect.right(), body.top()), body.right_bottom());

    let mut nav_ui = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(nav_rect)
            .layout(Layout::top_down(Align::Min)),
    );
    NimboApp::nav(view, &mut nav_ui, actions);

    let mut central_ui = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(central_rect)
            .layout(Layout::top_down(Align::Min)),
    );
    NimboApp::central(view, &mut central_ui, actions);

    if theme.seasonal {
        let strip = Rect::from_min_max(
            egui::pos2(body.left() + 18.0, body.top()),
            egui::pos2(body.right() - 18.0, body.top() + 26.0),
        );
        let time = ui.ctx().input(|input| input.time) as f32;
        widgets::paint_garland(ui, strip, theme.garland, time);
    }
}

fn resolve_theme(prefs: &AppPreferences, system: Option<egui::Theme>) -> Theme {
    theme::resolve(ThemeOptions {
        mode: prefs.theme_mode,
        seasonal: prefs.seasonal_theme == "new_year",
        accent: theme::parse_hex(&prefs.accent_color),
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
            let used = subscription.info.as_ref().and_then(|info| info.used());
            let total = subscription.info.as_ref().and_then(|info| info.total);
            let expire = subscription
                .info
                .as_ref()
                .and_then(|info| info.expire)
                .filter(|value| *value != -1);
            model::SubscriptionRow {
                url: subscription.url.clone(),
                name: subscription_name(subscription),
                servers: subscription.servers.len(),
                fetched_at_ms: subscription.fetched_at,
                interval_minutes: subscription.meta.update_interval_minutes,
                show_on_home: subscription.meta.show_on_home.unwrap_or(false),
                used_bytes: used,
                total_bytes: total,
                expire,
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
        connections: previous.connections,
        logs: previous.logs,
    }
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

fn nav_item(ui: &mut egui::Ui, theme: &Theme, selected: bool, label: &str, screen: Screen) -> egui::Response {
    let width = ui.available_width();
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, 44.0), egui::Sense::click());
    let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
    if selected {
        ui.painter().rect_filled(
            rect,
            CornerRadius::same(12),
            theme.palette.control,
        );
    } else if response.hovered() {
        ui.painter().rect_filled(
            rect,
            CornerRadius::same(12),
            theme.palette.control.gamma_multiply(0.55),
        );
    }
    let color = if selected {
        theme.palette.text
    } else {
        theme.palette.text_secondary
    };
    paint_nav_icon(
        ui.painter(),
        egui::pos2(rect.left() + 16.0, rect.center().y),
        screen,
        color,
    );
    ui.painter().text(
        egui::pos2(rect.left() + 40.0, rect.center().y),
        Align2::LEFT_CENTER,
        label,
        FontId::new(14.0, egui::FontFamily::Proportional),
        color,
    );
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::accesskit::Role::Button, true, selected, label)
    });
    response
}

fn paint_nav_icon(painter: &egui::Painter, center: egui::Pos2, screen: Screen, color: Color32) {
    let stroke = Stroke::new(1.6, color);
    match screen {
        Screen::Home => {
            painter.add(egui::Shape::convex_polygon(
                vec![
                    egui::pos2(center.x - 7.0, center.y - 1.0),
                    egui::pos2(center.x, center.y - 7.0),
                    egui::pos2(center.x + 7.0, center.y - 1.0),
                ],
                color,
                Stroke::NONE,
            ));
            painter.rect_stroke(
                Rect::from_min_max(
                    egui::pos2(center.x - 5.0, center.y - 1.0),
                    egui::pos2(center.x + 5.0, center.y + 6.0),
                ),
                CornerRadius::same(2),
                stroke,
                egui::StrokeKind::Inside,
            );
        }
        Screen::Servers => {
            for offset in [-5.0_f32, 0.0, 5.0] {
                painter.line_segment(
                    [
                        egui::pos2(center.x - 7.0, center.y + offset),
                        egui::pos2(center.x + 7.0, center.y + offset),
                    ],
                    stroke,
                );
                painter.circle_filled(
                    egui::pos2(center.x - 7.0, center.y + offset),
                    1.4,
                    color,
                );
            }
        }
        Screen::Profiles | Screen::Mihomo => {
            painter.circle_stroke(center, 7.0, stroke);
            painter.line_segment(
                [
                    egui::pos2(center.x - 7.0, center.y),
                    egui::pos2(center.x + 7.0, center.y),
                ],
                stroke,
            );
            painter.add(egui::Shape::line(
                vec![
                    egui::pos2(center.x - 4.6, center.y - 5.0),
                    egui::pos2(center.x - 2.2, center.y),
                    egui::pos2(center.x - 4.6, center.y + 5.0),
                ],
                stroke,
            ));
            painter.add(egui::Shape::line(
                vec![
                    egui::pos2(center.x + 4.6, center.y - 5.0),
                    egui::pos2(center.x + 2.2, center.y),
                    egui::pos2(center.x + 4.6, center.y + 5.0),
                ],
                stroke,
            ));
        }
        Screen::Statistics => {
            painter.line_segment(
                [
                    egui::pos2(center.x - 7.0, center.y + 6.0),
                    egui::pos2(center.x + 7.0, center.y + 6.0),
                ],
                stroke,
            );
            for (offset, height) in [(-4.5_f32, 6.0_f32), (0.0, 11.0), (4.5, 8.0)] {
                painter.rect_filled(
                    Rect::from_min_max(
                        egui::pos2(center.x + offset - 1.4, center.y + 6.0 - height),
                        egui::pos2(center.x + offset + 1.4, center.y + 6.0),
                    ),
                    CornerRadius::same(1),
                    color,
                );
            }
        }
        Screen::Routing => {
            painter.line_segment(
                [
                    egui::pos2(center.x - 6.0, center.y + 5.0),
                    egui::pos2(center.x - 3.0, center.y - 2.0),
                ],
                stroke,
            );
            painter.line_segment(
                [
                    egui::pos2(center.x - 3.0, center.y - 2.0),
                    egui::pos2(center.x + 4.0, center.y - 5.0),
                ],
                stroke,
            );
            painter.circle_filled(egui::pos2(center.x - 6.0, center.y + 5.0), 1.9, color);
            painter.circle_stroke(egui::pos2(center.x - 3.0, center.y - 2.0), 1.6, stroke);
            painter.circle_filled(egui::pos2(center.x + 4.5, center.y - 5.0), 1.9, color);
        }
        Screen::Modules => {
            for (dx, dy) in [(-4.5_f32, -4.5_f32), (2.0, -4.5), (-4.5, 2.0), (2.0, 2.0)] {
                painter.rect_stroke(
                    Rect::from_min_size(
                        egui::pos2(center.x + dx, center.y + dy),
                        Vec2::splat(5.0),
                    ),
                    CornerRadius::same(1),
                    stroke,
                    egui::StrokeKind::Inside,
                );
                painter.circle_filled(
                    egui::pos2(center.x + dx + 2.5, center.y + dy + 2.5),
                    0.8,
                    color,
                );
            }
        }
        Screen::Applications => {
            painter.rect_stroke(
                Rect::from_center_size(center, Vec2::new(11.0, 16.0)),
                CornerRadius::same(3),
                stroke,
                egui::StrokeKind::Inside,
            );
            painter.circle_filled(egui::pos2(center.x, center.y + 5.0), 1.0, color);
        }
        Screen::Notifications => {
            paint_bell(painter, center, color, 7.0);
        }
        Screen::Sync => {
            painter.rect_stroke(
                Rect::from_min_size(
                    egui::pos2(center.x - 7.0, center.y - 6.0),
                    Vec2::new(8.5, 8.5),
                ),
                CornerRadius::same(2),
                stroke,
                egui::StrokeKind::Inside,
            );
            painter.rect_stroke(
                Rect::from_min_size(
                    egui::pos2(center.x - 1.5, center.y - 1.5),
                    Vec2::new(8.5, 8.5),
                ),
                CornerRadius::same(2),
                stroke,
                egui::StrokeKind::Inside,
            );
        }
        Screen::Settings => {
            painter.circle_stroke(center, 5.0, stroke);
            painter.circle_filled(center, 1.8, color);
            for index in 0..6 {
                let angle = std::f32::consts::TAU * index as f32 / 6.0;
                let dot = center + Vec2::angled(angle) * 7.5;
                painter.circle_filled(dot, 1.3, color);
            }
        }
        Screen::About => {
            painter.circle_stroke(center, 6.5, stroke);
            painter.circle_filled(egui::pos2(center.x, center.y - 3.0), 1.2, color);
            painter.line_segment(
                [
                    egui::pos2(center.x, center.y - 0.5),
                    egui::pos2(center.x, center.y + 4.0),
                ],
                stroke,
            );
        }
    }
}

fn sidebar_logo(ui: &mut egui::Ui, theme: &Theme) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(40.0, 40.0), egui::Sense::hover());
    ui.painter().rect_filled(rect, CornerRadius::same(12), theme.palette.control);
    paint_cloud(ui.painter(), rect.center(), theme.palette.text);
    ui.add_space(8.0);
    ui.vertical(|ui| {
        ui.label(
            RichText::new("nimbo")
                .size(26.0)
                .strong()
                .color(theme.palette.text)
                .family(theme::display_family()),
        );
        ui.add_space(1.0);
        ui.label(
            RichText::new(version_label(env!("CARGO_PKG_VERSION")))
                .size(11.5)
                .color(theme.palette.text_secondary),
        );
    });
}

fn version_label(version: &str) -> String {
    if let Some((base, beta)) = version.split_once("-beta.") {
        format!("v{base} β{beta}")
    } else {
        format!("v{version}")
    }
}

fn bell_button(ui: &mut egui::Ui, theme: &Theme, alert: bool) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(36.0), egui::Sense::click());
    let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
    if response.hovered() {
        ui.painter()
            .rect_filled(rect, CornerRadius::same(10), theme.palette.control);
    }
    paint_bell(ui.painter(), rect.center(), theme.palette.text, 8.0);
    if alert {
        ui.painter()
            .circle_filled(rect.center() + Vec2::new(6.0, -6.0), 2.4, theme.palette.red);
    }
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::accesskit::Role::Button, true, "Уведомления")
    });
    response
}

fn avatar_button(ui: &mut egui::Ui, theme: &Theme, actions: &mut Vec<Action>) {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(38.0), egui::Sense::click());
    let response = response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text("О программе");
    let fill = theme.palette.accent.gamma_multiply(0.14);
    ui.painter().circle_filled(rect.center(), 19.0, fill);
    ui.painter().circle_stroke(
        rect.center(),
        18.5,
        Stroke::new(1.0, theme.palette.border),
    );
    let color = theme.palette.text;
    let center = rect.center();
    let radius = 6.5;
    let start = -std::f32::consts::FRAC_PI_2 - 0.5;
    let end = start + std::f32::consts::TAU * 0.82;
    let steps = 24;
    let mut points = Vec::with_capacity(steps + 1);
    for step in 0..=steps {
        let angle = start + (end - start) * step as f32 / steps as f32;
        points.push(center + Vec2::new(angle.cos(), angle.sin()) * radius);
    }
    ui.painter()
        .add(egui::Shape::line(points, Stroke::new(1.4, color)));
    let tip = center + Vec2::new(start.cos(), start.sin()) * radius;
    ui.painter().add(egui::Shape::convex_polygon(
        vec![
            tip + Vec2::new(-3.4, -0.6),
            tip + Vec2::new(-0.2, -2.2),
            tip + Vec2::new(-0.6, 2.6),
        ],
        color,
        Stroke::NONE,
    ));
    if response.clicked() {
        actions.push(Action::Navigate(Screen::About));
    }
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::accesskit::Role::Button, true, "О программе")
    });
}

fn paint_cloud(painter: &egui::Painter, center: egui::Pos2, color: Color32) {
    painter.circle_filled(center + Vec2::new(-4.0, 1.5), 5.0, color);
    painter.circle_filled(center + Vec2::new(2.5, -1.0), 6.0, color);
    painter.circle_filled(center + Vec2::new(7.0, 2.0), 4.2, color);
    painter.rect_filled(
        Rect::from_center_size(center + Vec2::new(1.0, 4.0), Vec2::new(17.0, 4.0)),
        CornerRadius::same(2),
        color,
    );
}

fn paint_bell(painter: &egui::Painter, center: egui::Pos2, color: Color32, size: f32) {
    let stroke = Stroke::new(1.5, color);
    let top = center.y - size;
    let bottom = center.y + size * 0.55;
    let mut points = Vec::new();
    let steps = 18;
    for step in 0..=steps {
        let t = step as f32 / steps as f32;
        let angle = std::f32::consts::PI * t;
        points.push(egui::pos2(
            center.x - size * angle.cos(),
            top + size * 0.9 * (1.0 - angle.sin()),
        ));
    }
    points.push(egui::pos2(center.x + size, bottom));
    points.push(egui::pos2(center.x - size, bottom));
    points.push(points[0]);
    painter.add(egui::Shape::line(points, stroke));
    painter.circle_filled(egui::pos2(center.x, bottom + 2.4), 1.5, color);
}

fn paint_chevron_left(painter: &egui::Painter, center: egui::Pos2, color: Color32) {
    painter.add(egui::Shape::line(
        vec![
            egui::pos2(center.x + 2.5, center.y - 4.5),
            egui::pos2(center.x - 2.0, center.y),
            egui::pos2(center.x + 2.5, center.y + 4.5),
        ],
        Stroke::new(1.4, color),
    ));
}

fn nav_status(ui: &mut egui::Ui, theme: &Theme, view: &AppView) {
    let color = match view.status.state {
        ConnState::Connected => theme.palette.green,
        ConnState::Connecting => theme.palette.amber,
        ConnState::Error => theme.palette.red,
        ConnState::Disconnected => theme.palette.text_secondary,
    };
    ui.horizontal(|ui| {
        ui.label(
            RichText::new(view.lang.tr("Соединение", "Connection").to_uppercase())
                .size(10.0)
                .color(theme.palette.text_secondary)
                .family(theme::display_family()),
        );
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let label = match view.status.state {
                ConnState::Connected => view.lang.tr("ПОДКЛЮЧЕНО", "CONNECTED"),
                ConnState::Connecting => view.lang.tr("ПОДКЛЮЧЕНИЕ", "CONNECTING"),
                ConnState::Error => view.lang.tr("ОШИБКА", "ERROR"),
                ConnState::Disconnected => view.lang.tr("ОЖИДАНИЕ", "IDLE"),
            };
            ui.label(
                RichText::new(label)
                    .size(10.0)
                    .color(color)
                    .family(theme::display_family()),
            );
            widgets::dot(ui, color);
        });
    });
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
