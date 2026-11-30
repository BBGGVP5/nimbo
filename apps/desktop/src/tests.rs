//! Snapshot and interaction tests for the egui shell.
//!
//! The snapshots render the real screen widgets with deterministic fixtures —
//! no core, no network, no user state — so they are stable on every machine.

use std::path::PathBuf;

use eframe::egui;
use egui_kittest::Harness;
use nimbo_desktop_core::news::{NewsItem, NewsOrigin};
use nimbo_desktop_core::state::{AppPreferences, ConnectionMode, Language, ThemeMode};

use crate::i18n::Lang;
use crate::model::{
    self, Action, AppView, ConnState, CorePref, NewsRow, Screen, ServerRow, StatusView,
    SubscriptionRow, TrafficView,
};
use crate::screens;
use crate::theme::{self, Theme, ThemeOptions};
use crate::widgets;

const NOW_MILLIS: u64 = 1_765_000_000_000;

struct Fixture {
    view: AppView,
    actions: Vec<Action>,
    theme: Theme,
}

fn theme(mode: ThemeMode, seasonal: bool) -> Theme {
    theme::resolve(ThemeOptions {
        mode,
        seasonal,
        accent: theme::parse_hex("#75A7FF"),
        system_dark: true,
    })
}

fn base_view(theme: Theme, lang: Lang) -> AppView {
    let prefs = AppPreferences::default();
    let settings = model::settings_from(&prefs, CorePref::Auto, ConnectionMode::Tun);
    AppView::new(lang, theme, settings)
}

fn populated(view: &mut AppView) {
    view.servers = vec![
        ServerRow {
            id: "srv-1".into(),
            name: "Amsterdam · NL-01".into(),
            protocol: "VLESS".into(),
            subscription: "Nimbo Premium".into(),
            ping_ms: Some(38),
            active: true,
        },
        ServerRow {
            id: "srv-2".into(),
            name: "Frankfurt · DE-04".into(),
            protocol: "Hysteria2".into(),
            subscription: "Nimbo Premium".into(),
            ping_ms: Some(51),
            active: false,
        },
        ServerRow {
            id: "srv-3".into(),
            name: "Helsinki · FI-02".into(),
            protocol: "Trojan".into(),
            subscription: "Nimbo Premium".into(),
            ping_ms: Some(74),
            active: false,
        },
        ServerRow {
            id: "srv-4".into(),
            name: "Tokyo · JP-01".into(),
            protocol: "Shadowsocks".into(),
            subscription: "Backup".into(),
            ping_ms: Some(184),
            active: false,
        },
    ];
    view.subscriptions = vec![
        SubscriptionRow {
            url: "https://example.com/nimbo-premium".into(),
            name: "Nimbo Premium".into(),
            servers: 3,
            fetched_at_ms: 1_764_800_000_000,
            interval_minutes: Some(60),
            show_on_home: true,
            used_bytes: Some(38_400_000_000),
            total_bytes: Some(200_000_000_000),
            expire: Some(1_796_000_000),
        },
        SubscriptionRow {
            url: "https://example.com/backup".into(),
            name: "Backup".into(),
            servers: 1,
            fetched_at_ms: 1_764_700_000_000,
            interval_minutes: None,
            show_on_home: false,
            used_bytes: None,
            total_bytes: None,
            expire: None,
        },
    ];
}

fn connected(view: &mut AppView) {
    populated(view);
    view.status = StatusView {
        state: ConnState::Connected,
        server_id: Some("srv-1".into()),
        server_name: Some("Amsterdam · NL-01".into()),
        protocol: Some("VLESS".into()),
        subscription_name: Some("Nimbo Premium".into()),
        ping_ms: Some(38),
        uptime_secs: Some(7_245),
        error: None,
        mode: ConnectionMode::Tun,
        socks_port: 20_805,
    };
    view.traffic = TrafficView {
        available: true,
        up_bps: 1_450_000.0,
        down_bps: 12_800_000.0,
        session_up: 84_000_000,
        session_down: 640_000_000,
        all_time_up: 4_200_000_000,
        all_time_down: 28_400_000_000,
        monthly_up: 1_100_000_000,
        monthly_down: 9_300_000_000,
    };
}

fn news(view: &mut AppView) {
    view.about.news = vec![
        NewsRow::from(&NewsItem {
            id: 1,
            tag: "v1.4.0-beta.1".into(),
            title: "Nimbo 1.4.0 beta: Rust desktop".into(),
            summary: "A native Rust + egui desktop shell, refreshed cores and the New Year theme on every platform.".into(),
            published_at: "2026-11-28T10:00:00Z".into(),
            url: "https://github.com/BBGGVP5/nimbo/releases/tag/v1.4.0-beta.1".into(),
            prerelease: true,
            version: "1.4.0-beta.1".into(),
        }),
        NewsRow::from(&NewsItem {
            id: 2,
            tag: "v1.3.0".into(),
            title: "Subscription import hotfix".into(),
            summary: "Fixed importing subscriptions whose headers use non-standard casing and made expiry dates readable.".into(),
            published_at: "2026-11-10T09:30:00Z".into(),
            url: "https://github.com/BBGGVP5/nimbo/releases/tag/v1.3.0".into(),
            prerelease: false,
            version: "1.3.0".into(),
        }),
        NewsRow::from(&NewsItem {
            id: 3,
            tag: "v1.2.0".into(),
            title: "Faster server list".into(),
            summary: "Parsing 50 nodes is now 4.5× faster and the desktop window starts in under 130 ms.".into(),
            published_at: "2026-10-02T12:00:00Z".into(),
            url: "https://github.com/BBGGVP5/nimbo/releases/tag/v1.2.0".into(),
            prerelease: false,
            version: "1.2.0".into(),
        }),
    ];
    view.about.origin = NewsOrigin::Network;
    view.about.loading = false;
    view.about.build = "92055b8".into();
    view.about.device_id = "a4f3c9e2b1d8".into();
    view.about.hostname = "NIMBO-DESKTOP".into();
    view.about.os = "Windows 11 24H2".into();
    view.about.user_agent = "Nimbo/1.4.0-beta.1 (Windows)".into();
}

fn harness(fixture: Fixture) -> Harness<'static, Fixture> {
    let snaps = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/snapshots");
    Harness::builder()
        .with_size(egui::vec2(1180.0, 760.0))
        .with_accessibility_check(false)
        .with_options(egui_kittest::SnapshotOptions::default().output_path(snaps))
        .with_context_setup(theme::install_fonts)
        .build_ui_state(
            move |ui, state| {
                theme::apply(ui.ctx(), &state.theme);
                let rect = ui.max_rect();
                widgets::paint_gradient(
                    ui,
                    rect,
                    state.theme.palette.background,
                    state.theme.palette.background_deep,
                );
                if state.theme.seasonal {
                    widgets::paint_snow(ui, rect, state.theme.snow, 12.0);
                    widgets::paint_garland(
                        ui,
                        egui::Rect::from_min_max(
                            egui::pos2(rect.left() + 20.0, rect.top()),
                            egui::pos2(rect.right() - 20.0, rect.top() + 24.0),
                        ),
                        state.theme.garland,
                        6.0,
                    );
                }
                egui::Frame::new()
                    .inner_margin(egui::Margin::symmetric(22, 14))
                    .show(ui, |ui| {
                        screens::show(ui, &mut state.view, &mut state.actions, NOW_MILLIS);
                    });
            },
            fixture,
        )
}

/// Snapshot helper: build the fixture, run one layout pass, save the PNG.
fn snapshot(name: &str, fixture: Fixture) {
    let mut harness = harness(fixture);
    harness.run();
    harness.snapshot(name);
}

fn fixture(mode: ThemeMode, lang: Lang, screen: Screen, seasonal: bool) -> Fixture {
    let theme = theme(mode, seasonal);
    let mut view = base_view(theme.clone(), lang);
    view.screen = screen;
    Fixture {
        view,
        actions: Vec::new(),
        theme,
    }
}

#[test]
fn desktop_home_connected() {
    let mut f = fixture(ThemeMode::Dark, Lang::Ru, Screen::Home, false);
    connected(&mut f.view);
    snapshot("desktop_home_connected", f);
}

#[test]
fn desktop_home_empty() {
    let f = fixture(ThemeMode::Dark, Lang::Ru, Screen::Home, false);
    snapshot("desktop_home_empty", f);
}

#[test]
fn desktop_servers_list() {
    let mut f = fixture(ThemeMode::Dark, Lang::Ru, Screen::Servers, false);
    populated(&mut f.view);
    f.view.status.state = ConnState::Connected;
    f.view.status.server_name = Some("Amsterdam · NL-01".into());
    snapshot("desktop_servers_list", f);
}

#[test]
fn desktop_servers_empty() {
    let f = fixture(ThemeMode::Dark, Lang::Ru, Screen::Servers, false);
    snapshot("desktop_servers_empty", f);
}

#[test]
fn desktop_subscriptions_list() {
    let mut f = fixture(ThemeMode::Dark, Lang::Ru, Screen::Subscriptions, false);
    populated(&mut f.view);
    snapshot("desktop_subscriptions_list", f);
}

#[test]
fn desktop_subscriptions_empty() {
    let f = fixture(ThemeMode::Dark, Lang::Ru, Screen::Subscriptions, false);
    snapshot("desktop_subscriptions_empty", f);
}

#[test]
fn desktop_settings_dark() {
    let f = fixture(ThemeMode::Dark, Lang::Ru, Screen::Settings, false);
    snapshot("desktop_settings_dark", f);
}

#[test]
fn desktop_settings_light() {
    let f = fixture(ThemeMode::Light, Lang::En, Screen::Settings, false);
    snapshot("desktop_settings_light", f);
}

#[test]
fn desktop_about_news() {
    let mut f = fixture(ThemeMode::Dark, Lang::Ru, Screen::About, false);
    news(&mut f.view);
    snapshot("desktop_about_news", f);
}

#[test]
fn desktop_about_offline() {
    let mut f = fixture(ThemeMode::Dark, Lang::Ru, Screen::About, false);
    f.view.about.origin = NewsOrigin::None;
    f.view.about.error = Some("Не удалось загрузить новости проекта.".into());
    f.view.about.device_id = "a4f3c9e2b1d8".into();
    snapshot("desktop_about_offline", f);
}

#[test]
fn desktop_home_new_year() {
    let mut f = fixture(ThemeMode::Dark, Lang::Ru, Screen::Home, true);
    connected(&mut f.view);
    f.view.new_year_hint = true;
    snapshot("desktop_home_new_year", f);
}

#[test]
fn desktop_settings_new_year() {
    let theme = theme(ThemeMode::Light, true);
    let mut view = base_view(theme.clone(), Lang::Ru);
    view.screen = Screen::Settings;
    view.new_year_hint = true;
    snapshot(
        "desktop_settings_new_year",
        Fixture {
            view,
            actions: Vec::new(),
            theme,
        },
    );
}

// ---------------------------------------------------------------- interactions

#[test]
fn search_matches_name_protocol_and_subscription() {
    let row = ServerRow {
        id: "1".into(),
        name: "Amsterdam".into(),
        protocol: "VLESS".into(),
        subscription: "Premium".into(),
        ping_ms: None,
        active: false,
    };
    assert!(row.matches(""));
    assert!(row.matches("ams"));
    assert!(row.matches("vless"));
    assert!(row.matches("prem"));
    assert!(!row.matches("tokyo"));
}

#[test]
fn screen_routes_round_trip() {
    for screen in Screen::ALL {
        assert_eq!(Screen::from_route(screen.route()), Some(screen));
    }
    assert_eq!(Screen::from_route("unknown"), None);
}

#[test]
fn preferences_patch_is_applied() {
    let mut prefs = AppPreferences::default();
    model::apply_patch(
        &mut prefs,
        &model::PrefsPatch::Language(Language::En),
    );
    assert_eq!(prefs.language, Language::En);
    model::apply_patch(&mut prefs, &model::PrefsPatch::Seasonal(true));
    assert_eq!(prefs.seasonal_theme, "new_year");
    model::apply_patch(&mut prefs, &model::PrefsPatch::Seasonal(false));
    assert_eq!(prefs.seasonal_theme, "default");
}

#[test]
fn toast_queue_is_bounded() {
    let theme = theme(ThemeMode::Dark, false);
    let mut view = base_view(theme, Lang::Ru);
    for index in 0..9 {
        view.push_toast(format!("toast {index}"), model::ToastKind::Info);
    }
    assert_eq!(view.toasts.len(), 4);
    assert!(view.toasts.last().unwrap().text.contains('8'));
}

#[test]
fn state_round_trip_honours_data_dir() {
    static ENV: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _guard = ENV.lock().unwrap_or_else(|error| error.into_inner());
    let dir = std::env::temp_dir().join(format!(
        "nimbo-phase8-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    std::env::set_var("NIMBO_DATA_DIR", &dir);

    let state = nimbo_desktop_core::state::AppState::load().unwrap();
    state
        .mutate(|snapshot| {
            snapshot.preferences.language = Language::En;
        })
        .unwrap();
    drop(state);

    let reloaded = nimbo_desktop_core::state::AppState::load().unwrap();
    assert_eq!(reloaded.snapshot().preferences.language, Language::En);
    assert!(dir.join("subscriptions.json").exists());

    std::env::remove_var("NIMBO_DATA_DIR");
    let _ = std::fs::remove_dir_all(&dir);
}

/// Unused in the default test run; kept so snapshot output can be regenerated
/// from a single test with `UPDATE_SNAPSHOTS=1`.
#[allow(dead_code)]
fn all_snapshots() {
    desktop_home_connected();
    desktop_home_empty();
    desktop_servers_list();
    desktop_servers_empty();
    desktop_subscriptions_list();
    desktop_subscriptions_empty();
    desktop_settings_dark();
    desktop_settings_light();
    desktop_about_news();
    desktop_about_offline();
    desktop_home_new_year();
    desktop_settings_new_year();
}
