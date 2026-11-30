//! Application state machine: polls the core, renders screens, runs actions.

use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use eframe::egui::{
    self, Align, Align2, Color32, CornerRadius, FontId, Id, Layout, Margin, Rect, RichText, Stroke,
    Vec2,
};
use nimbo_desktop_core::commands::{
    self, AppStatus, ConnectionState, ServerPing, SubscriptionSettingsPatch, TrafficStats,
    TunInstallStatus,
};
use nimbo_desktop_core::news::{self, NewsOrigin, NewsSnapshot};
use nimbo_desktop_core::platform::{AppHandle, Platform as _};
use nimbo_desktop_core::state::{
    AppPreferences, ConnectionMode, PersistedState, ThemeMode,
};
use nimbo_mihomo::selection::CorePreference;
use nimbo_subscription::{Protocol, Subscription};

use crate::format;
use crate::i18n::Lang;
use crate::model::{
    self, Action, AppView, Busy, ConnState, CorePref, PrefsPatch, Screen, StatusView, ToastKind,
    TrafficView,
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
    Traffic(Option<TrafficStats>),
    Pings(Result<Vec<ServerPing>, String>),
    News(NewsSnapshot),
    Tun(Result<TunInstallStatus, String>),
}

#[derive(Debug, Default, serde::Serialize, serde::Deserialize)]
struct PersistedUi {
    #[serde(default)]
    screen: String,
    #[serde(default)]
    hint_dismissed: bool,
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
    hint_dismissed: bool,
    last_status: Instant,
    last_traffic: Instant,
    traffic_inflight: bool,
    news_inflight: bool,
}

impl NimboApp {
    pub fn new(
        platform: Arc<DesktopPlatform>,
        handle: AppHandle,
        cc: &eframe::CreationContext<'_>,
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
            last_status: Instant::now() - Duration::from_secs(5),
            last_traffic: Instant::now() - Duration::from_secs(5),
            traffic_inflight: false,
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
        self.view.servers = server_rows(&snapshot);
        self.view.subscriptions = subscription_rows(&snapshot);
        self.view.about.build = option_env!("NIMBO_GIT_SHA").unwrap_or("dev").to_owned();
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
                        self.view.screen = Screen::Subscriptions;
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
        if now.duration_since(self.last_traffic) >= Duration::from_secs(2)
            && !self.traffic_inflight
        {
            self.last_traffic = now;
            self.traffic_inflight = true;
            let handle = self.handle.clone();
            self.spawn(ctx, async move {
                match commands::get_traffic_stats(handle.clone(), handle.state()).await {
                    Ok(stats) => Msg::Traffic(Some(stats)),
                    Err(_) => Msg::Traffic(None),
                }
            });
        }
        self.view.prune_toasts(Duration::from_secs(5));
    }

    fn apply_message(&mut self, message: Msg, ctx: &egui::Context) {
        match message {
            Msg::Done(result) => {
                self.view.busy = None;
                self.refresh_now();
                match result {
                    Ok(Some(toast)) => self.view.push_toast(toast.text, toast.kind),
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
            Msg::Traffic(stats) => {
                self.traffic_inflight = false;
                if let Some(stats) = stats {
                    self.view.traffic = traffic_view(&stats);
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
            Action::SetSubInterval(url, minutes) => {
                let patch = SubscriptionSettingsPatch {
                    name: None,
                    show_on_home: None,
                    update_interval_minutes: minutes,
                };
                if let Err(error) =
                    commands::update_subscription_settings(self.handle.state(), url, patch)
                {
                    screens::backend_error(&mut self.view, error);
                } else {
                    self.refresh_now();
                }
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
            Action::CheckUpdates => {
                self.view.screen = Screen::About;
                self.refresh_news(ctx, true);
                self.view.push_toast(
                    self.view
                        .lang
                        .tr("Проверяем обновления…", "Checking for updates…"),
                    ToastKind::Info,
                );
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
            Action::Quit => {
                self.handle.exit(0);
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

    fn nav(&mut self, ui: &mut egui::Ui, actions: &mut Vec<Action>) {
        let theme = self.view.theme.clone();
        let lang = self.view.lang;
        let rect = ui.max_rect();
        widgets::paint_gradient(
            ui,
            rect,
            theme.palette.surface,
            theme.palette.background_deep,
        );
        egui::Frame::new()
            .inner_margin(Margin::symmetric(14, 16))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    logo_mark(ui, &theme);
                    ui.add_space(8.0);
                    ui.vertical(|ui| {
                        ui.label(
                            RichText::new("Nimbo")
                                .size(19.0)
                                .color(theme.palette.text)
                                .family(theme::display_family()),
                        );
                        ui.label(
                            RichText::new("Rust · egui")
                                .size(9.5)
                                .color(theme.palette.text_secondary),
                        );
                    });
                });
                ui.add_space(22.0);

                for screen in Screen::ALL {
                    let selected = self.view.screen == screen;
                    let response = nav_item(ui, &theme, selected, screen.label(lang), screen);
                    if response.clicked() {
                        actions.push(Action::Navigate(screen));
                    }
                }

                ui.add_space(10.0);
                widgets::divider(ui, &theme);

                ui.with_layout(Layout::bottom_up(Align::Min), |ui| {
                    ui.label(
                        RichText::new(format!("v{}  ·  beta", self.view.about.version))
                            .size(10.0)
                            .color(theme.palette.text_secondary),
                    );
                    ui.add_space(6.0);
                    nav_status(ui, &theme, &self.view);
                    ui.add_space(10.0);
                });
            });
    }

    fn central(&mut self, ui: &mut egui::Ui, actions: &mut Vec<Action>) {
        let rect = ui.max_rect();
        let theme = self.view.theme.clone();
        widgets::paint_gradient(ui, rect, theme.palette.background, theme.gradient[2]);
        if theme.seasonal {
            widgets::paint_snow(
                ui,
                rect,
                theme.snow,
                ui.ctx().input(|input| input.time) as f32,
            );
            widgets::paint_garland(
                ui,
                Rect::from_min_max(
                    egui::pos2(rect.left() + 20.0, rect.top()),
                    egui::pos2(rect.right() - 20.0, rect.top() + 24.0),
                ),
                theme.garland,
                ui.ctx().input(|input| input.time) as f32,
            );
        }
        egui::Frame::new()
            .inner_margin(Margin::symmetric(22, 14))
            .show(ui, |ui| {
                screens::show(
                    ui,
                    &mut self.view,
                    actions,
                    news::now_epoch_millis(),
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
                (egui::Key::Num2, Screen::Servers),
                (egui::Key::Num3, Screen::Subscriptions),
                (egui::Key::Num4, Screen::Settings),
                (egui::Key::Num5, Screen::About),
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

        let rect = ui.max_rect();
        let theme = self.view.theme.clone();
        widgets::paint_gradient(
            ui,
            rect,
            theme.palette.background,
            theme.palette.background_deep,
        );

        ui.horizontal(|ui| {
            let height = rect.height();
            let mut actions = std::mem::take(&mut self.actions);
            ui.allocate_ui_with_layout(
                Vec2::new(218.0, height),
                Layout::top_down(Align::Min),
                |ui| self.nav(ui, &mut actions),
            );
            ui.allocate_ui_with_layout(
                Vec2::new(ui.available_width(), height),
                Layout::top_down(Align::Min),
                |ui| self.central(ui, &mut actions),
            );
            self.actions = actions;
        });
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
        };
        eframe::set_value(storage, UI_STATE_KEY, &persisted);
    }

    fn on_exit(&mut self) {
        nimbo_desktop_core::commands::cleanup_runtime_for_exit(&self.handle);
    }
}

// ---------------------------------------------------------------- helpers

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

fn traffic_view(stats: &TrafficStats) -> TrafficView {
    TrafficView {
        available: stats.session_available || stats.speed_available,
        up_bps: stats.upload_speed,
        down_bps: stats.download_speed,
        session_up: stats.session_upload,
        session_down: stats.session_download,
        all_time_up: stats.all_time_upload,
        all_time_down: stats.all_time_download,
        monthly_up: stats.monthly_upload,
        monthly_down: stats.monthly_download,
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
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, 40.0), egui::Sense::click());
    let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
    if selected {
        ui.painter().rect_filled(
            rect,
            CornerRadius::same(10),
            theme.palette.accent.gamma_multiply(if theme.dark { 0.22 } else { 0.14 }),
        );
        ui.painter().rect_filled(
            Rect::from_min_size(
                egui::pos2(rect.left(), rect.top() + 10.0),
                Vec2::new(3.0, 20.0),
            ),
            CornerRadius::same(2),
            theme.palette.accent,
        );
    } else if response.hovered() {
        ui.painter().rect_filled(
            rect,
            CornerRadius::same(10),
            theme.palette.control.gamma_multiply(0.7),
        );
    }
    let color = if selected {
        theme.palette.text
    } else {
        theme.palette.text_secondary
    };
    paint_nav_icon(
        ui.painter(),
        egui::pos2(rect.left() + 18.0, rect.center().y),
        screen,
        if selected {
            theme.palette.accent
        } else {
            color
        },
    );
    ui.painter().text(
        egui::pos2(rect.left() + 38.0, rect.center().y),
        Align2::LEFT_CENTER,
        label,
        FontId::new(13.5, egui::FontFamily::Proportional),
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
        Screen::Subscriptions => {
            painter.circle_stroke(center, 6.5, stroke);
            painter.add(egui::Shape::convex_polygon(
                vec![
                    egui::pos2(center.x + 3.0, center.y - 7.5),
                    egui::pos2(center.x + 8.0, center.y - 4.0),
                    egui::pos2(center.x + 3.0, center.y - 1.0),
                ],
                color,
                Stroke::NONE,
            ));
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

fn logo_mark(ui: &mut egui::Ui, theme: &Theme) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(34.0), egui::Sense::hover());
    let painter = ui.painter();
    painter.circle_filled(
        rect.center(),
        16.0,
        theme.palette.accent.gamma_multiply(0.2),
    );
    for (angle, color) in [
        (0.9, theme.palette.accent),
        (3.0, theme.palette.accent_ice),
        (5.1, theme.palette.green),
    ] {
        painter.circle_filled(
            rect.center() + Vec2::angled(angle) * 7.0,
            4.6,
            color,
        );
    }
    painter.circle_filled(rect.center(), 3.6, theme.palette.surface_strong);
}

fn nav_status(ui: &mut egui::Ui, theme: &Theme, view: &AppView) {
    egui::Frame::new()
        .fill(theme.palette.control)
        .stroke(Stroke::new(1.0, theme.palette.border))
        .corner_radius(CornerRadius::same(12))
        .inner_margin(Margin::same(10))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                let color = match view.status.state {
                    ConnState::Connected => theme.palette.green,
                    ConnState::Connecting => theme.palette.amber,
                    ConnState::Error => theme.palette.red,
                    ConnState::Disconnected => theme.palette.text_secondary,
                };
                widgets::dot(ui, color);
                ui.label(
                    RichText::new(view.status.state_label(view.lang))
                        .size(11.5)
                        .color(theme.palette.text),
                );
            });
            ui.add_space(2.0);
            widgets::muted(
                ui,
                theme,
                &view
                    .status
                    .server_name
                    .clone()
                    .unwrap_or_else(|| view.lang.tr("Нет сервера", "No server").to_owned()),
            );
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
