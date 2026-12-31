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
    self, Action, AppRuleRow, AppView, AppsFilter, ConnState, CorePref, InstalledAppRow,
    MihomoProfileRow, MihomoView, ModuleRow, NetworkCheckItemRow, NetworkCheckView, NewsRow,
    NotificationKind, NotificationRow, RoutingRow, Screen, ServerRow, SettingsPage, StatsRange,
    StatsTab, StatsView, StatusView, SubscriptionRow, SyncDeviceRow,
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
        accent: None,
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
            subscription_url: "https://example.com/nimbo-premium".into(),
            ping_ms: Some(38),
            active: true,
        },
        ServerRow {
            id: "srv-2".into(),
            name: "Frankfurt · DE-04".into(),
            protocol: "Hysteria2".into(),
            subscription: "Nimbo Premium".into(),
            subscription_url: "https://example.com/nimbo-premium".into(),
            ping_ms: Some(51),
            active: false,
        },
        ServerRow {
            id: "srv-3".into(),
            name: "Helsinki · FI-02".into(),
            protocol: "Trojan".into(),
            subscription: "Nimbo Premium".into(),
            subscription_url: "https://example.com/nimbo-premium".into(),
            ping_ms: Some(74),
            active: false,
        },
        ServerRow {
            id: "srv-4".into(),
            name: "Tokyo · JP-01".into(),
            protocol: "Shadowsocks".into(),
            subscription: "Backup".into(),
            subscription_url: "https://example.com/backup".into(),
            ping_ms: Some(184),
            active: false,
        },
    ];
    // Same transports as the React fixture (tools/design-parity/capture-react.mjs).
    view.server_transports = [
        ("srv-1", "TCP · REALITY"),
        ("srv-2", "QUIC"),
        ("srv-3", "TCP · TLS"),
        ("srv-4", "aes-256-gcm"),
    ]
    .into_iter()
    .map(|(id, t)| (id.to_owned(), t.to_owned()))
    .collect();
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
            mihomo_profile_id: None,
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
            mihomo_profile_id: None,
        },
    ];
    view.routing = vec![
        RoutingRow {
            id: "global".into(),
            name: "Глобальный".into(),
            description: "Весь трафик через VPN".into(),
            builtin: true,
            rules: 1,
            action: "block-proxy-direct".into(),
            strategy: "AsIs".into(),
            active: true,
        },
        RoutingRow {
            id: "lan".into(),
            name: "Обход LAN".into(),
            description: "Локальные адреса напрямую".into(),
            builtin: true,
            rules: 8,
            action: "block-proxy-direct".into(),
            strategy: "AsIs".into(),
            active: false,
        },
        RoutingRow {
            id: "cn".into(),
            name: "Китай".into(),
            description: "Китайские сайты напрямую".into(),
            builtin: true,
            rules: 9,
            action: "block-proxy-direct".into(),
            strategy: "IPIfNonMatch".into(),
            active: false,
        },
    ];
    view.routing_active = "global".into();
    view.modules = vec![
        ModuleRow {
            id: "module-block".into(),
            name: "Блокировка рекламы".into(),
            enabled: true,
            rules: 12,
            text: "domain:doubleclick.net,block\ndomain:googlesyndication.com,block".into(),
        },
        ModuleRow {
            id: "module-lan".into(),
            name: "Локальная сеть".into(),
            enabled: false,
            rules: 4,
            text: "ip-cidr:192.168.0.0/16,direct".into(),
        },
    ];
    view.app_rules = vec![
        AppRuleRow {
            id: "app-1".into(),
            name: "Telegram".into(),
            path: "C:\\Program Files\\Telegram\\Telegram.exe".into(),
            proxy: true,
            enabled: true,
        },
        AppRuleRow {
            id: "app-2".into(),
            name: "Steam".into(),
            path: "C:\\Program Files (x86)\\Steam\\steam.exe".into(),
            proxy: false,
            enabled: true,
        },
    ];
    view.installed_apps = vec![
        InstalledAppRow {
            name: "64Gram Desktop".into(),
            path: "C:\\Program Files\\64Gram\\64Gram.exe".into(),
        },
        InstalledAppRow {
            name: "Firefox".into(),
            path: "C:\\Program Files\\Mozilla Firefox\\firefox.exe".into(),
        },
        InstalledAppRow {
            name: "Discord".into(),
            path: "C:\\Users\\Danila\\AppData\\Local\\Discord\\Discord.exe".into(),
        },
    ];
    view.apps_filter = AppsFilter::All;
    view.stats = StatsView {
        connected: true,
        session_up: 84_000_000,
        session_down: 640_000_000,
        month_up: 1_100_000_000,
        month_down: 9_300_000_000,
        all_up: 4_200_000_000,
        all_down: 28_400_000_000,
        proxy_up: 64_000_000,
        proxy_down: 520_000_000,
        direct_up: 20_000_000,
        direct_down: 120_000_000,
        tcp: 37,
        udp: 12,
        up_bps: 1_450_000.0,
        down_bps: 12_800_000.0,
        month_period: "Ноябрь 2026".into(),
        connections: vec![
            model::ConnectionRow {
                id: "1".into(),
                protocol: "tcp".into(),
                state: "ESTABLISHED".into(),
                source: "192.168.1.4:52144".into(),
                destination: "api.telegram.org:443".into(),
                remote_address: "149.154.167.220".into(),
                remote_port: 443,
                route: "proxy".into(),
                rule: "default".into(),
                process: "Telegram".into(),
                process_path: Some(
                    r"C:\Users\Danila\AppData\Roaming\Telegram Desktop\Telegram.exe".into(),
                ),
                server_name: Some("Amsterdam · NL-01".into()),
                server_protocol: Some("VLESS".into()),
                first_seen_ms: NOW_MILLIS - 85_000,
                last_seen_ms: NOW_MILLIS,
                ..Default::default()
            },
            model::ConnectionRow {
                id: "2".into(),
                protocol: "udp".into(),
                state: "ESTABLISHED".into(),
                source: "192.168.1.4:53601".into(),
                destination: "1.1.1.1:53".into(),
                remote_address: "1.1.1.1".into(),
                remote_port: 53,
                route: "direct".into(),
                rule: "geoip:private".into(),
                process: "xray".into(),
                first_seen_ms: NOW_MILLIS - 110_000,
                last_seen_ms: NOW_MILLIS,
                ..Default::default()
            },
        ],
        logs: vec![model::LogRow {
            source: "xray".into(),
            level: "info".into(),
            time: "18:42:05".into(),
            message: "accepted tcp:api.telegram.org:443".into(),
        }],
        speed_history: (0..30)
            .map(|i| {
                let t = i as f64;
                model::SpeedSample {
                    at_ms: 1_796_000_000_000 + i * 1000,
                    download: 6_000_000.0 + 5_000_000.0 * (t / 4.0).sin().abs(),
                    upload: 900_000.0 + 600_000.0 * (t / 3.0).cos().abs(),
                }
            })
            .collect(),
        sessions: vec![model::SessionRecord {
            id: "1795990000000".into(),
            started_at_ms: 1_795_990_000_000,
            ended_at_ms: 1_795_993_600_000,
            server_id: Some("srv-2".into()),
            server_name: "Frankfurt · DE-04".into(),
            download: 1_200_000_000,
            upload: 90_000_000,
            ping: Some(51),
            apps: vec![model::SessionApp {
                name: "Telegram".into(),
                bytes: 800_000_000,
            }],
        }],
        app_traffic: [
            ("Telegram".to_owned(), (420_000_000.0, 50_000_000.0)),
            ("Discord".to_owned(), (120_000_000.0, 20_000_000.0)),
        ]
        .into_iter()
        .collect(),
        rules: vec![model::RuleRow {
            target: "domain:ads.example.com".into(),
            action: model::RuleAction::Block,
            ip: false,
        }],
        rules_loaded: true,
        ..Default::default()
    };
    view.stats_tab = StatsTab::Traffic;
    view.stats_range = StatsRange::Session;
    view.notifications = vec![
        NotificationRow {
            seq: 1,
            kind: NotificationKind::Update.key().into(),
            title: "Настройки сохранены.".into(),
            at_ms: NOW_MILLIS - 4 * 86_400_000,
        },
        NotificationRow {
            seq: 2,
            kind: NotificationKind::Update.key().into(),
            title: "Установлена последняя версия.".into(),
            at_ms: NOW_MILLIS - 5 * 86_400_000,
        },
        NotificationRow {
            seq: 3,
            kind: NotificationKind::Ready.key().into(),
            title: "Подписка обновлена: 90 серверов.".into(),
            at_ms: NOW_MILLIS - 9 * 86_400_000,
        },
        NotificationRow {
            seq: 4,
            kind: NotificationKind::Error.key().into(),
            title: "Не удалось подключиться к серверу.".into(),
            at_ms: NOW_MILLIS - 12 * 86_400_000,
        },
    ];
    view.sync_devices = vec![SyncDeviceRow {
        id: "device-1".into(),
        name: "Google Pixel 9 Pro XL".into(),
        platform: "Android".into(),
        os_name: "Android".into(),
        last_seen_ms: NOW_MILLIS - 2 * 3_600_000,
        auto_sync: true,
        subscriptions: 2,
        subscription_names: vec!["Nimbo Premium".into(), "Резерв".into()],
        app_version: "1.4.0".into(),
        created_at_ms: NOW_MILLIS - 30 * 86_400_000,
        categories: [true, true, false, true, true],
    }];
    view.sync_expanded = Some("device-1".into());
}

/// React browser preview of the sync page: nothing paired, a fresh one-time QR.
fn sync_pairing_fixture(view: &mut AppView, now_millis: u64) {
    view.sync_devices.clear();
    view.sync_expanded = None;
    view.sync_pairing = Some(true);
    view.sync_pair_state = Some("showing_qr".into());
    view.sync_pair_code = Some("382104".into());
    view.sync_session = crate::model::SyncSessionView {
        qr_payload: Some(
            "nimbo-sync://pair?v=1&host=192.168.1.20&port=42000&sid=browser-preview\
             &key=AQIDBAUGBwgJCgsMDQ4PEBESExQVFhcYGRobHB0eHyA&exp=1796006475000&code=382104"
                .into(),
        ),
        expires_at_ms: Some(now_millis + 75_000),
        ..Default::default()
    };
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
                if state.theme.seasonal {
                    widgets::paint_gradient_3(ui, rect, state.theme.gradient);
                    widgets::paint_top_glow(ui, rect, state.theme.palette.accent);
                    widgets::paint_snow(ui, rect, state.theme.snow, 12.0);
                    widgets::paint_garland(
                        ui,
                        egui::Rect::from_min_max(
                            rect.min,
                            egui::pos2(rect.right(), rect.top() + 18.0),
                        ),
                        state.theme.garland,
                        state.theme.garland_ice,
                        6.0,
                    );
                } else {
                    widgets::paint_gradient(
                        ui,
                        rect,
                        state.theme.palette.background,
                        state.theme.palette.background_deep,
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

// Linux has different platform labels, font rasterization and native icons.
// Keep exact comparisons on both systems and share identical fixtures.
fn snapshot_name(name: &str) -> String {
    if cfg!(target_os = "linux")
        && PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("tests/snapshots/linux")
            .join(format!("{name}.png"))
            .is_file()
    {
        format!("linux/{name}")
    } else {
        name.to_owned()
    }
}

/// Snapshot helper: build the fixture, run one layout pass, save the PNG.
fn snapshot(name: &str, fixture: Fixture) {
    let continuous = fixture.view.theme.seasonal
        || (fixture.view.settings.home_view_map
            && matches!(
                fixture.view.status.state,
                ConnState::Connected | ConnState::Connecting
            ));
    let mut harness = harness(fixture);
    if continuous {
        harness.run_steps(2);
    } else {
        harness.run();
    }
    harness.snapshot(snapshot_name(name));
}

/// Full-window snapshot: title bar, sidebar, toolbar and page together.
fn shell_snapshot(name: &str, fixture: Fixture) {
    let continuous = fixture.view.theme.seasonal
        || (fixture.view.settings.home_view_map
            && matches!(
                fixture.view.status.state,
                ConnState::Connected | ConnState::Connecting
            ));
    let mut harness = shell_harness(fixture);
    if continuous {
        harness.run_steps(2);
    } else {
        harness.run();
    }
    harness.snapshot(snapshot_name(name));
}

fn shell_harness(fixture: Fixture) -> Harness<'static, Fixture> {
    shell_harness_at(fixture, 0.25)
}

fn shell_harness_at(fixture: Fixture, dt: f32) -> Harness<'static, Fixture> {
    let snaps = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/snapshots");
    Harness::builder()
        .with_size(egui::vec2(1244.0, 820.0))
        .with_step_dt(dt)
        .with_accessibility_check(false)
        .with_options(egui_kittest::SnapshotOptions::default().output_path(snaps))
        .with_context_setup(theme::install_fonts)
        .build_ui_state(
            |ui, state| {
                theme::apply(ui.ctx(), &state.theme);
                crate::app::shell_ui(ui, &mut state.view, &mut state.actions);
            },
            fixture,
        )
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
fn desktop_server_picker() {
    let mut h = shell_harness(shell_fixture(Screen::Home, false));
    h.run();
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::K);
    h.run();
    h.snapshot(snapshot_name("desktop_server_picker"));
    h.event(egui::Event::Text("Япония".into()));
    h.run();
    h.key_press(egui::Key::Enter);
    h.run();
    assert!(matches!(h.state().actions.last(), Some(Action::SelectServer(id)) if id == "srv-4"));
}

#[test]
fn desktop_server_picker_connected() {
    let mut f = shell_fixture(Screen::Home, false);
    connected(&mut f.view);
    let mut h = shell_harness(f);
    h.run();
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::K);
    h.run();
    h.event(egui::Event::Text("Tokyo".into()));
    h.run();
    h.key_press(egui::Key::Enter);
    h.run();
    assert!(matches!(h.state().actions.last(), Some(Action::ConnectServer(id)) if id == "srv-4"));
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
fn desktop_warp_and_speed() {
    use egui_kittest::kittest::Queryable;
    let save = |h: &mut Harness<'static, Fixture>, name: &str| {
        if let Some(dir) = std::env::var_os("NIMBO_FLOW_QA") {
            h.render()
                .unwrap()
                .save(PathBuf::from(dir).join(format!("{name}.png")))
                .unwrap();
        }
    };
    let mut f = shell_fixture(Screen::Profiles, false);
    f.view.library.speed_all = true;
    for (i, s) in f.view.servers.iter().enumerate() {
        let r = nimbo_desktop_core::network_check::ServerInspectReport {
            server_id: s.id.clone(),
            ttfb_ms: Some(38 + i as u64 * 5),
            download_mbps: Some(321.5 / (i + 1) as f64),
            ..Default::default()
        };
        f.view.library.measurements.insert(s.id.clone(), r);
    }
    let mut h = shell_harness(f);
    h.run_steps(5);
    save(&mut h, "Server-Speed");
    h.get_by_role_and_label(egui::Role::Button, "Добавить подписку")
        .click();
    h.run_steps(14);
    h.get_by_role_and_label(egui::Role::Button, "Cloudflare WARP")
        .click();
    h.run_steps(6);
    assert!(h.state().view.library.warp_dialog);
    assert!(!h.state().view.library.warp_consent);
    save(&mut h, "Create-Warp");
}

#[test]
fn desktop_profiles_list() {
    let mut f = fixture(ThemeMode::Dark, Lang::Ru, Screen::Profiles, false);
    populated(&mut f.view);
    snapshot("desktop_profiles_list", f);
}

#[test]
fn desktop_profiles_empty() {
    let f = fixture(ThemeMode::Dark, Lang::Ru, Screen::Profiles, false);
    snapshot("desktop_profiles_empty", f);
}

#[test]
fn desktop_mihomo_profiles() {
    let mut f = fixture(ThemeMode::Dark, Lang::Ru, Screen::Mihomo, false);
    f.view.mihomo = MihomoView {
        loaded: true,
        preferred_core: "mihomo".into(),
        url: String::new(),
        error: None,
        busy: false,
        groups: Vec::new(),
        active_group_index: 0,
        profiles: vec![
            MihomoProfileRow {
                id: "p1".into(),
                name: "Home YAML".into(),
                kind: "mihomo yaml".into(),
                revision: 4,
                issues: 0,
                validated: true,
                active: true,
            },
            MihomoProfileRow {
                id: "p2".into(),
                name: "Work".into(),
                kind: "mihomo yaml".into(),
                revision: 2,
                issues: 1,
                validated: true,
                active: false,
            },
        ],
    };
    snapshot("desktop_mihomo_profiles", f);
}

#[test]
fn desktop_mihomo_empty() {
    let mut f = fixture(ThemeMode::Dark, Lang::Ru, Screen::Mihomo, false);
    f.view.mihomo.loaded = true;
    f.view.mihomo.preferred_core = "auto".into();
    snapshot("desktop_mihomo_empty", f);
}

#[test]
fn desktop_statistics_traffic() {
    let mut f = fixture(ThemeMode::Dark, Lang::Ru, Screen::Statistics, false);
    populated(&mut f.view);
    snapshot("desktop_statistics_traffic", f);
}

#[test]
fn desktop_statistics_connections() {
    let mut f = fixture(ThemeMode::Dark, Lang::Ru, Screen::Statistics, false);
    connected(&mut f.view);
    f.view.stats.connections_updated_ms = Some(NOW_MILLIS);
    f.view.stats_tab = StatsTab::Connections;
    f.view.stats_range = StatsRange::Month;
    snapshot("desktop_statistics_connections", f);
}

#[test]
fn request_history_retains_first_observation_and_tracks_reused_endpoints() {
    let mut stats = StatsView::default();
    let tcp = model::ConnectionRow {
        id: "endpoint".into(),
        protocol: "TCP".into(),
        remote_port: 853,
        ..Default::default()
    };
    let udp = model::ConnectionRow {
        protocol: "UDP".into(),
        remote_port: 0,
        ..tcp.clone()
    };
    stats.observe_connections(vec![tcp.clone(), udp.clone()], 100);
    stats.observe_connections(vec![tcp.clone()], 200);
    assert_eq!(stats.connections[0].first_seen_ms, 100);
    assert_eq!(stats.connections[0].last_seen_ms, 200);
    assert!(stats.connections[0].is_dns_connection());
    assert_eq!(stats.recent_connections[0].disappeared_ms, Some(200));
    assert!(!stats.recent_connections[0].is_dns_connection());

    stats.observe_connections(vec![tcp, udp], 300);
    assert_eq!(stats.connections[1].first_seen_ms, 300);
    assert_eq!(stats.recent_connections[0].first_seen_ms, 100);
    stats.clear_connections();
    assert!(stats.connections.is_empty() && stats.recent_connections.is_empty());
}

#[test]
fn requests_dns_opens_and_closes_the_inspector_in_a_narrow_window() {
    use egui_kittest::kittest::Queryable;

    let mut f = fixture(ThemeMode::Dark, Lang::Ru, Screen::Statistics, false);
    connected(&mut f.view);
    f.view.stats_tab = StatsTab::Connections;
    let mut app = harness(f);
    app.set_size(egui::vec2(420.0, 760.0));
    app.run();
    app.get_by_label("DNS").click();
    app.run();
    assert!(app.query_by_label("api.telegram.org:443").is_none());

    app.get_by_label("1.1.1.1:53").click();
    app.run();
    app.get_by_label("Сведения").click();
    app.run();
    assert!(app.query_by_label("Источник").is_some());

    app.get_by_label("← К списку").click();
    app.run();
    assert!(app.query_by_label("Сведения").is_none());
    assert!(app.query_by_label("1.1.1.1:53").is_some());
}

#[test]
#[cfg(all(windows, target_arch = "x86_64"))]
fn telegram_proxy_is_opt_in_and_only_shares_a_running_endpoint() {
    use egui_kittest::kittest::Queryable;
    let mut f = fixture(ThemeMode::Dark, Lang::Ru, Screen::Home, false);
    f.view.screen = Screen::Zapret;
    f.view.bypass.zapret2_installed = true;
    let mut app = harness(f);
    app.run();
    assert!(app.query_by_label("Открыть Telegram").is_none());
    app.get_by_label("Прокси Telegram · Zapret 2").click();
    app.run();
    let f = app.state_mut();
    let Action::PatchPreferences(patch) = f.actions.pop().unwrap() else {
        panic!("expected preference")
    };
    model::apply_patch(&mut f.view.settings.prefs, &patch);
    assert!(f.view.settings.prefs.zapret2_telegram);
    assert_eq!(f.view.settings.prefs.bypass_strategy, "zapret2_auto");
    f.view.bypass.strategy_id = "zapret2_auto".into();
    f.view.bypass.active = true;
    f.view.bypass.telegram_running = true;
    app.run();
    app.get_by_label("Копировать ссылку").click();
    app.run();
    assert!(
        matches!(app.state().actions.last(), Some(Action::Copy(link)) if link == "tg://socks?server=127.0.0.1&port=20818")
    );
    app.get_by_label("Открыть Telegram").click();
    app.run();
    assert!(matches!(
        app.state().actions.last(),
        Some(Action::OpenTelegramProxy)
    ));
}

#[test]
fn network_tools_go_back_to_settings() {
    use egui_kittest::kittest::Queryable;
    let mut f = fixture(ThemeMode::Dark, Lang::Ru, Screen::Settings, false);
    f.view.settings_page = Some(SettingsPage::NetworkCheck);
    f.view.network_check.ran = true;
    let mut app = harness(f);
    app.run();
    app.set_size(egui::vec2(320.0, 570.0));
    app.run();
    let copy = app.get_by_label("Скопировать отчёт").rect();
    let run = app.get_by_label("Проверить снова").rect();
    assert!(copy.left() > 0.0 && run.right() < 320.0 && copy.bottom() < run.top());
    app.get_by_label("Пинг").click();
    app.run();
    app.get_by_label("Назад").click();
    app.run();
    assert_eq!(app.state().view.settings_page, None);
}

#[test]
fn requests_expand_and_restore_the_list() {
    use egui_kittest::kittest::Queryable;
    let mut f = fixture(ThemeMode::Dark, Lang::Ru, Screen::Statistics, false);
    connected(&mut f.view);
    f.view.stats_tab = StatsTab::Connections;
    let mut app = harness(f);
    app.run();
    let grip = app.get_by_label("Ширина списка").rect().center();
    let end = grip - egui::vec2(80.0, 0.0);
    app.hover_at(grip);
    app.run();
    app.drag_at(grip);
    app.run();
    app.hover_at(end);
    app.run();
    app.drop_at(end);
    app.run();
    assert!(app.get_by_label("Ширина списка").rect().center().x < grip.x - 60.0);
    app.get_by_label("Развернуть сведения").click();
    app.run();
    assert!(app.query_by_label("1.1.1.1:53").is_none());
    app.get_by_label("Показать список").click();
    app.run();
    assert!(app.query_by_label("1.1.1.1:53").is_some());
}

#[test]
fn desktop_globe_hands_over_to_one_interactive_map_and_returns() {
    use egui_kittest::kittest::Queryable;
    let mut app = shell_harness(shell_fixture(Screen::Home, false));
    app.set_size(egui::vec2(990., 710.));
    app.run_steps(12);
    let connect = |h: &Harness<'_, Fixture>| {
        h.get_by_role_and_label(egui::Role::Button, "Подключиться")
            .rect()
    };
    let before = connect(&app);
    app.get_by_role_and_label(egui::Role::Button, "Сменить сервер");
    app.get_by_role_and_label(egui::Role::Button, "Открыть карту")
        .click();
    app.run_steps(3);
    assert!(matches!(
        app.state().actions.last(),
        Some(Action::PatchPreferences(model::PrefsPatch::Pref(
            model::PrefField::HomeViewMap(true)
        )))
    ));
    app.state_mut().view.settings.home_view_map = true;
    for _ in 0..6 {
        app.run_steps(1);
        assert_eq!(connect(&app), before);
    }
    assert!(app.query_by_label("Открыть карту").is_none());
    assert!(app.query_by_label("3D-глобус").is_none());
    app.get_by_role_and_label(egui::Role::Button, "Скрыть карту");
    app.set_size(egui::vec2(720., 820.));
    app.run_steps(6);
    app.get_by_role_and_label(egui::Role::Button, "Подключиться");
    app.state_mut().view.settings.home_view_map = false;
    app.run_steps(36);
    app.get_by_role_and_label(egui::Role::Button, "Открыть карту");
}

#[test]
fn desktop_home_unfolds_in_place_at_sixty_hz() {
    use egui_kittest::kittest::Queryable;
    let captures = std::env::var_os("NIMBO_MAP_FRAMES").map(PathBuf::from);
    let mut f = shell_fixture(Screen::Home, false);
    f.view.settings.prefs.nav_icon_motion = true;
    let mut h = shell_harness_at(f, 1. / 60.);
    h.run_steps(5);
    let button = |h: &Harness<'_, Fixture>| {
        h.get_by_role_and_label(egui::Role::Button, "Подключиться")
            .rect()
    };
    let before = button(&h);
    for n in 0..96 {
        if n == 8 || n == 55 {
            h.state_mut().view.settings.home_view_map = n == 8;
        }
        h.run_steps(1);
        assert_eq!(button(&h), before);
        if n == 0 || n == 95 {
            h.get_by_role_and_label(egui::Role::Button, "Открыть карту");
        }
        if n == 49 {
            h.get_by_role_and_label(egui::Role::Button, "Скрыть карту");
        }
        if let Some(dir) = &captures {
            h.render()
                .expect("map frame")
                .save(dir.join(format!("frame-{n:03}.png")))
                .unwrap();
        }
    }
}

#[test]
fn desktop_map_keeps_dashboard_and_can_be_closed_in_rail_mode() {
    use egui_kittest::kittest::Queryable;
    let mut f = shell_fixture(Screen::Home, false);
    f.view.settings.home_view_map = true;
    let mut app = shell_harness(f);
    app.set_size(egui::vec2(990., 620.));
    app.run_steps(12);
    app.snapshot(snapshot_name("desktop_shell_map_rail"));
    app.get_by_label("Развернуть панель");
    app.get_by_role_and_label(egui::Role::Button, "Подключиться");
    app.get_by_role_and_label(egui::Role::Button, "Скрыть карту")
        .click();
    app.run_steps(12);
    assert!(matches!(
        app.state().actions.last(),
        Some(Action::PatchPreferences(model::PrefsPatch::Pref(
            model::PrefField::HomeViewMap(false)
        )))
    ));
}

#[test]
fn desktop_menu_shows_labels_at_default_width_and_restores_workspace() {
    use egui_kittest::kittest::Queryable;
    let mut app = shell_harness(fixture(ThemeMode::Dark, Lang::Ru, Screen::Profiles, false));
    app.set_size(egui::vec2(1100.0, 620.0));
    app.run();
    app.get_by_label("Свернуть панель").click();
    app.run();
    app.get_by_label("Развернуть панель").click();
    app.run();
    app.get_by_label("Свернуть панель").click();
    app.run();
    app.get_by_label("Развернуть рабочую область").click();
    app.run();
    assert!(app.state().view.workspace_expanded);
    app.get_by_label("Показать меню").click();
    app.run();
    assert!(!app.state().view.workspace_expanded);
    let label = Screen::Zapret.label(Lang::Ru);
    app.get_by_label(label).hover();
    app.run_steps(25);
    let button = app.get_by_role_and_label(egui::Role::Button, label);
    button.get_by_role(egui::Role::Tooltip).get_by_label(label);
    button.click();
    app.run();
    assert!(matches!(
        app.state().actions.last(),
        Some(Action::Navigate(Screen::Zapret))
    ));
}

#[cfg(all(windows, target_arch = "x86_64"))]
#[test]
fn desktop_shell_zapret() {
    let mut f = fixture(ThemeMode::Dark, Lang::Ru, Screen::Zapret, false);
    f.view.bypass.strategy_id = "zapret2_auto".into();
    f.view.bypass.zapret2_installed = true;
    f.view.bypass.zapret2_strategy = Some("multisplit");
    f.view.bypass.active = true;
    f.view.bypass.telegram_running = true;
    f.view.settings.prefs.zapret2_telegram = true;
    shell_snapshot("desktop_shell_zapret", f);
}

#[test]
fn desktop_routing_profiles() {
    let mut f = fixture(ThemeMode::Dark, Lang::Ru, Screen::Routing, false);
    populated(&mut f.view);
    f.view.settings.ad_blocking = false;
    snapshot("desktop_routing_profiles", f);
}

#[test]
#[cfg(all(windows, target_arch = "x86_64"))]
fn desktop_check_plugins_install_example() {
    use egui_kittest::kittest::Queryable;
    let mut h = harness(fixture(ThemeMode::Dark, Lang::Ru, Screen::Modules, false));
    h.set_size(egui::vec2(920., 1230.));
    h.run();
    h.get_by_label("Управление плагинами").click();
    h.run();
    h.get_by_label("Вставить пример").click();
    h.run();
    h.get_by_label("Установить · Voice").click();
    h.run();
    assert!(matches!(
        h.state().actions.last(),
        Some(Action::PatchPreferences(model::PrefsPatch::Pref(model::PrefField::CheckPlugins(r))))
        if r.plugins.len() == 1 && r.plugins[0].name == "Voice" && r.active().name == "Баланс"
    ));
}

#[test]
#[cfg(all(windows, target_arch = "x86_64"))]
fn desktop_check_services_separate_from_retest() {
    use egui_kittest::kittest::Queryable;
    let mut f = fixture(ThemeMode::Dark, Lang::Ru, Screen::Zapret, false);
    f.view.bypass.strategy_id = "zapret2_auto".into();
    f.view.bypass.zapret2_installed = true;
    f.view.bypass.active = true;
    f.view.status.state = ConnState::Disconnected;
    let mut h = shell_harness(f);
    h.set_size(egui::vec2(1250., 1060.));
    h.run();
    h.get_by_label("Проверить сейчас").click();
    h.run();
    assert!(matches!(h.state().actions.last(), Some(Action::CheckServices)));
    h.get_by_label("Подобрать заново").click();
    h.run();
    assert!(matches!(h.state().actions.last(), Some(Action::SelectBypassStrategy(id)) if id == "zapret2_auto"));
}

#[test]
fn desktop_modules_list() {
    let mut f = fixture(ThemeMode::Dark, Lang::Ru, Screen::Modules, false);
    populated(&mut f.view);
    snapshot("desktop_modules_list", f);
}

#[test]
fn desktop_modules_empty() {
    let f = fixture(ThemeMode::Dark, Lang::Ru, Screen::Modules, false);
    snapshot("desktop_modules_empty", f);
}

#[test]
fn desktop_applications_rules() {
    let mut f = fixture(ThemeMode::Dark, Lang::Ru, Screen::Applications, false);
    populated(&mut f.view);
    snapshot("desktop_applications_rules", f);
}

#[test]
fn desktop_notifications_history() {
    let mut f = fixture(ThemeMode::Dark, Lang::Ru, Screen::Notifications, false);
    populated(&mut f.view);
    snapshot("desktop_notifications_history", f);
}

#[test]
fn desktop_sync_devices() {
    let mut f = fixture(ThemeMode::Dark, Lang::Ru, Screen::Sync, false);
    populated(&mut f.view);
    snapshot("desktop_sync_devices", f);
}

#[test]
fn desktop_sync_pairing() {
    let mut f = fixture(ThemeMode::Dark, Lang::Ru, Screen::Sync, false);
    sync_pairing_fixture(&mut f.view, NOW_MILLIS);
    snapshot("desktop_sync_pairing", f);
}

#[test]
fn desktop_sync_empty() {
    let f = fixture(ThemeMode::Dark, Lang::Ru, Screen::Sync, false);
    snapshot("desktop_sync_empty", f);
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
fn desktop_settings_network_check() {
    let mut f = fixture(ThemeMode::Dark, Lang::Ru, Screen::Settings, false);
    f.view.settings_page = Some(SettingsPage::NetworkCheck);
    f.view.network_check = NetworkCheckView {
        running: false,
        ran: true,
        via_proxy: true,
        error: None,
        items: vec![
            NetworkCheckItemRow {
                id: "Google".into(),
                group: "international".into(),
                available: true,
                elapsed_ms: Some(42),
                detail: "HTTP 204".into(),
            },
            NetworkCheckItemRow {
                id: "GitHub".into(),
                group: "international".into(),
                available: true,
                elapsed_ms: Some(118),
                detail: "HTTP 200".into(),
            },
            NetworkCheckItemRow {
                id: "Яндекс".into(),
                group: "local".into(),
                available: false,
                elapsed_ms: None,
                detail: "Нет ответа".into(),
            },
            NetworkCheckItemRow {
                id: "DNS Google".into(),
                group: "infra".into(),
                available: true,
                elapsed_ms: Some(12),
                detail: "TCP".into(),
            },
        ],
    };
    snapshot("desktop_settings_network_check", f);
}

#[test]
fn desktop_settings_updates() {
    let mut f = fixture(ThemeMode::Dark, Lang::Ru, Screen::Settings, false);
    f.view.settings_page = Some(SettingsPage::Updates);
    f.view.updates.info = Some(nimbo_desktop_core::updater::UpdateInfo {
        available: true,
        is_rebuild: false,
        channel: nimbo_desktop_core::state::UpdateChannel::Beta,
        current_version: "1.4.0-beta.1".into(),
        latest_version: "1.4.0-beta.2".into(),
        release_name: "Nimbo 1.4.0 beta 2".into(),
        notes: Some("Нативный Rust-клиент для Windows и Linux.\nНовый сезонный стиль.".into()),
        release_url: "https://example.com/releases".into(),
        published_at: Some("2026-12-02T10:00:00Z".into()),
        asset: Some(nimbo_desktop_core::updater::UpdateAsset {
            name: "Nimbo-Setup-x64.exe".into(),
            url: "https://example.com/Nimbo-Setup-x64.exe".into(),
            size: 25 * 1024 * 1024,
            digest: Some("sha256:0".into()),
            updated_at: None,
        }),
    });
    snapshot("desktop_settings_updates", f);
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
    f.view.about.build = "92055b8".into();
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
        subscription_url: "https://example.com/premium".into(),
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
    model::apply_patch(&mut prefs, &model::PrefsPatch::Language(Language::En));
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

fn shell_fixture(screen: Screen, seasonal: bool) -> Fixture {
    let mut f = fixture(ThemeMode::Dark, Lang::Ru, screen, seasonal);
    populated(&mut f.view);
    if screen == Screen::Home {
        // The reference Home is disconnected but still has a selected server.
        f.view.status.state = ConnState::Disconnected;
        f.view.status.server_name = Some(f.view.servers[0].name.clone());
    }
    f
}

#[test]
fn desktop_shell_home() {
    shell_snapshot("desktop_shell_home", shell_fixture(Screen::Home, false));
}

#[test]
fn desktop_shell_profiles() {
    shell_snapshot(
        "desktop_shell_profiles",
        shell_fixture(Screen::Profiles, false),
    );
}

#[test]
#[ignore = "renders a local motion preview with synthetic routes"]
fn desktop_gaming_preview() {
    let dir = PathBuf::from(std::env::var_os("NIMBO_GAMING_QA").unwrap()).join("motion");
    std::fs::create_dir_all(&dir).unwrap();
    let mut f = shell_fixture(Screen::Home, false);
    f.view.settings.prefs.nav_icon_motion = true;
    f.view.status.server_id = Some(f.view.servers[0].id.clone());
    let mut h = Harness::builder()
        .with_size(egui::vec2(1244., 820.))
        .with_step_dt(1. / 30.)
        .with_accessibility_check(false)
        .with_context_setup(theme::install_fonts)
        .build_ui_state(
            |ui, state: &mut Fixture| {
                theme::apply(ui.ctx(), &state.theme);
                crate::app::shell_ui(ui, &mut state.view, &mut state.actions);
                crate::app::launch_motion(ui, &state.theme, ui.input(|i| i.time) as f32);
            },
            f,
        );
    for frame in 0..192 {
        let v = &mut h.state_mut().view;
        match frame {
            48 => v.screen = Screen::Gaming,
            86 => {
                v.gaming.auto = true;
                v.gaming.pending = 4;
                v.gaming.cancel = Some(Default::default());
            }
            98 | 107 | 116 | 125 => {
                let idx = (frame - 98) / 9;
                let base = [38, 16, 24, 71][idx];
                v.gaming.samples.insert(
                    v.servers[idx].id.clone(),
                    Some(nimbo_desktop_core::gaming::Sample {
                        rtt: [3, 0, 1, 6, 2, 1, 0, 2, 5, 1]
                            .into_iter()
                            .map(|n| Some(base + n))
                            .collect(),
                    }),
                );
                if frame == 125 {
                    v.gaming.cancel = None;
                    v.gaming.checked_at = Some(std::time::Instant::now());
                }
            }
            147 => {
                v.status.state = ConnState::Connecting;
                v.status.server_name = Some(v.servers[1].name.clone());
                v.status.server_id = Some(v.servers[1].id.clone());
            }
            174 => v.status.state = ConnState::Connected,
            _ => {}
        }
        h.run_steps(1);
        h.render()
            .unwrap()
            .save(dir.join(format!("{frame:03}.png")))
            .unwrap();
    }
}

#[test]
fn desktop_gaming_routes_and_controls() {
    use egui_kittest::kittest::Queryable;
    let mut f = shell_fixture(Screen::Gaming, false);
    f.view.settings.prefs.nav_icon_motion = false;
    for (s, base) in f.view.servers.iter().zip([38u32, 16, 24, 71]) {
        f.view.gaming.samples.insert(
            s.id.clone(),
            Some(nimbo_desktop_core::gaming::Sample {
                rtt: [3, 0, 1, 6, 2, 1, 0, 2, 5, 1]
                    .iter()
                    .map(|n| Some(base + n))
                    .collect(),
            }),
        );
    }
    f.view.gaming.checked_at = Some(std::time::Instant::now());
    f.view.gaming.auto = true;
    let mut h = shell_harness(f);
    h.run_steps(5);
    if let Some(dir) = std::env::var_os("NIMBO_GAMING_QA") {
        h.render()
            .unwrap()
            .save(PathBuf::from(&dir).join("Gaming.png"))
            .unwrap();
    }
    h.get_by_role_and_label(egui::Role::Button, "Подключить")
        .click();
    h.run_steps(3);
    assert!(matches!(h.state().actions.last(),Some(Action::ConnectServer(id)) if id=="srv-2"));
    h.get_by_role_and_label(egui::Role::Button, "Тест UDP")
        .click();
    h.run_steps(3);
    assert!(matches!(h.state().actions.last(),Some(Action::GamingTest(ids)) if ids.len()==4));
    h.set_size(egui::vec2(740., 740.));
    h.run_steps(4);
    if let Some(dir) = std::env::var_os("NIMBO_GAMING_QA") {
        h.render()
            .unwrap()
            .save(PathBuf::from(&dir).join("Gaming-compact.png"))
            .unwrap();
    }
}

#[test]
fn desktop_shell_statistics() {
    shell_snapshot(
        "desktop_shell_statistics",
        shell_fixture(Screen::Statistics, false),
    );
}

#[test]
fn desktop_shell_routing() {
    shell_snapshot(
        "desktop_shell_routing",
        shell_fixture(Screen::Routing, false),
    );
}

#[test]
fn desktop_shell_modules() {
    shell_snapshot(
        "desktop_shell_modules",
        shell_fixture(Screen::Modules, false),
    );
}

#[test]
fn desktop_shell_applications() {
    shell_snapshot(
        "desktop_shell_applications",
        shell_fixture(Screen::Applications, false),
    );
}

#[test]
fn desktop_shell_notifications() {
    shell_snapshot(
        "desktop_shell_notifications",
        shell_fixture(Screen::Notifications, false),
    );
}

#[test]
fn desktop_shell_sync() {
    shell_snapshot("desktop_shell_sync", shell_fixture(Screen::Sync, false));
}

#[test]
fn desktop_shell_settings() {
    shell_snapshot(
        "desktop_shell_settings",
        shell_fixture(Screen::Settings, false),
    );
}

#[test]
fn desktop_shell_home_new_year() {
    shell_snapshot(
        "desktop_shell_home_new_year",
        shell_fixture(Screen::Home, true),
    );
}

#[test]
fn desktop_shell_widgets() {
    shell_snapshot(
        "desktop_shell_widgets",
        shell_fixture(Screen::Widgets, false),
    );
}

#[test]
fn desktop_home_globe() {
    let mut f = shell_fixture(Screen::Home, false);
    f.view.settings.home_view_map = false;
    f.view.settings.prefs.home_widgets = vec![
        "connection".into(),
        "timer".into(),
        "speed".into(),
        "network".into(),
        "subscriptions".into(),
    ];
    f.view.status.state = ConnState::Connected;
    snapshot("desktop_home_globe", f);
}

/// Unused in the default test run; kept so snapshot output can be regenerated
/// from a single test with `UPDATE_SNAPSHOTS=1`.
#[allow(dead_code)]
fn all_snapshots() {
    desktop_home_connected();
    desktop_home_empty();
    desktop_servers_list();
    desktop_servers_empty();
    desktop_profiles_list();
    desktop_profiles_empty();
    desktop_statistics_traffic();
    desktop_statistics_connections();
    desktop_routing_profiles();
    desktop_modules_list();
    desktop_modules_empty();
    desktop_applications_rules();
    desktop_notifications_history();
    desktop_sync_devices();
    desktop_sync_pairing();
    desktop_sync_empty();
    desktop_settings_dark();
    desktop_settings_light();
    desktop_about_news();
    desktop_about_offline();
    desktop_home_new_year();
    desktop_settings_new_year();
    desktop_shell_home();
    desktop_shell_profiles();
    desktop_shell_statistics();
    desktop_shell_routing();
    desktop_shell_modules();
    desktop_shell_applications();
    desktop_shell_notifications();
    desktop_shell_sync();
    desktop_shell_settings();
    desktop_shell_home_new_year();
}

#[test]
fn deep_links_select_existing_shell_routes() {
    for (url, expected) in [
        ("nimbo://home", Some(Screen::Home)),
        ("nimbo://settings?section=updates", Some(Screen::Settings)),
        ("nimbo://about/", Some(Screen::About)),
        ("nimbo://servers#top", Some(Screen::Servers)),
        ("nimbo://", None),
        ("https://example.com/settings", None),
    ] {
        let route = crate::route_from_deep_link(url);
        assert_eq!(
            route.as_deref().and_then(Screen::from_route),
            expected,
            "{url}"
        );
    }
}

// ------------------------------------------------- design parity (React → egui)

/// Renders every screen the way `tools/design-parity/capture-react.mjs` captures the
/// React UI: same data, same 1244×788 client area, native frame (no custom title bar).
/// Run: `cargo test -p nimbo-desktop design_parity_snapshots -- --ignored`
#[test]
#[ignore]
fn design_parity_snapshots() {
    // NIMBO_PARITY_SIZE=1100x720 renders the default window (icon rail) into egui-1100/.
    let size = std::env::var("NIMBO_PARITY_SIZE").unwrap_or_else(|_| "1244x788".into());
    let (w, h) = size
        .split_once('x')
        .map(|(w, h)| (w.parse::<f32>().unwrap(), h.parse::<f32>().unwrap()))
        .unwrap();
    let dir = if size == "1244x788" {
        "egui".to_owned()
    } else {
        format!("egui-{}", w as u32)
    };
    let out = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../tools/design-parity")
        .join(dir);
    std::fs::create_dir_all(&out).unwrap();
    std::env::set_var("UPDATE_SNAPSHOTS", "1");
    let mut results = egui_kittest::SnapshotResults::new();
    let pages: [(&str, Screen, Option<SettingsPage>, Option<StatsTab>); 14] = [
        ("home", Screen::Home, None, None),
        ("subscriptions", Screen::Profiles, None, None),
        ("servers", Screen::Servers, None, None),
        ("routing", Screen::Routing, None, None),
        ("modules", Screen::Modules, None, None),
        ("apps", Screen::Applications, None, None),
        (
            "connections",
            Screen::Statistics,
            None,
            Some(StatsTab::Connections),
        ),
        (
            "statistics",
            Screen::Statistics,
            None,
            Some(StatsTab::Traffic),
        ),
        (
            "tunnel-logs",
            Screen::Statistics,
            None,
            Some(StatsTab::Logs),
        ),
        (
            "network-check",
            Screen::Settings,
            Some(SettingsPage::NetworkCheck),
            None,
        ),
        ("notifications", Screen::Notifications, None, None),
        ("sync", Screen::Sync, None, None),
        ("settings", Screen::Settings, None, None),
        ("mihomo", Screen::Mihomo, None, None),
    ];
    // NIMBO_PARITY_ONLY=home,settings renders only screens whose name contains one of these.
    let only: Vec<String> = std::env::var("NIMBO_PARITY_ONLY")
        .map(|v| {
            v.split(',')
                .map(|s| s.trim().to_owned())
                .filter(|s| !s.is_empty())
                .collect()
        })
        .unwrap_or_default();
    for (theme_name, mode) in [("dark", ThemeMode::Dark), ("light", ThemeMode::Light)] {
        for (name, screen, page, tab) in pages {
            if !only.is_empty() && !only.iter().any(|o| name.contains(o.as_str())) {
                continue;
            }
            let mut f = fixture(mode, Lang::Ru, screen, false);
            populated(&mut f.view);
            f.view.status.state = ConnState::Disconnected;
            f.view.status.server_name = Some(f.view.servers[0].name.clone());
            f.view.settings_page = page;
            if screen == Screen::Sync {
                // The shell renders with the wall clock: keep 75 s on the timer.
                sync_pairing_fixture(
                    &mut f.view,
                    nimbo_desktop_core::news::now_epoch_millis() - 600,
                );
            }
            if let Some(tab) = tab {
                f.view.stats_tab = tab;
            }
            let mut harness = Harness::builder()
                .with_size(egui::vec2(w, h))
                .with_accessibility_check(false)
                .with_options(egui_kittest::SnapshotOptions::default().output_path(&out))
                .with_context_setup(theme::install_fonts)
                .build_ui_state(
                    |ui, state| {
                        theme::apply(ui.ctx(), &state.theme);
                        // The live app draws edge to edge: escape the harness panel margin.
                        let full = ui.ctx().content_rect();
                        let mut root = ui.new_child(egui::UiBuilder::new().max_rect(full));
                        root.set_clip_rect(full);
                        crate::app::shell_ui(&mut root, &mut state.view, &mut state.actions);
                    },
                    f,
                );
            harness.run_steps(6);
            harness.snapshot(format!("{theme_name}-{name}"));
            results.extend(harness.take_snapshot_results());
        }
    }
    drop(results);
}

#[test]
#[ignore = "renders visual polish preview PNGs to NIMBO_POLISH_PREVIEW_DIR"]
fn render_polish_previews() {
    let out_dir = match std::env::var("NIMBO_POLISH_PREVIEW_DIR") {
        Ok(v) if !v.is_empty() => PathBuf::from(v),
        _ => return,
    };
    let _ = std::fs::create_dir_all(&out_dir);

    let save = |name: &str, f: Fixture| {
        let mut harness = Harness::builder()
            .with_size(egui::vec2(1280.0, 820.0))
            .with_accessibility_check(false)
            .with_context_setup(theme::install_fonts)
            .build_ui_state(
                |ui, state| {
                    theme::apply(ui.ctx(), &state.theme);
                    let full = ui.ctx().content_rect();
                    let mut root = ui.new_child(egui::UiBuilder::new().max_rect(full));
                    root.set_clip_rect(full);
                    crate::app::shell_ui(&mut root, &mut state.view, &mut state.actions);
                },
                f,
            );
        harness.run_steps(6);
        let img = harness.render().expect("render polish preview");
        img.save(out_dir.join(format!("{name}.png")))
            .expect("save polish preview");
    };

    // 1. Home — Flat Map (New Year Dark)
    {
        let mut f = shell_fixture(Screen::Home, true);
        f.view.settings.home_view_map = true;
        save("01_home_map_ny", f);
    }

    // 2. Home — 3D Globe (New Year Dark, Connected, clustered Europe flags)
    {
        let mut f = shell_fixture(Screen::Home, true);
        f.view.settings.home_view_map = false;
        f.view.status.state = ConnState::Connected;
        save("02_home_globe_ny", f);
    }

    // 3. Widgets screen (New Year Dark)
    {
        let f = shell_fixture(Screen::Widgets, true);
        save("03_widgets_ny", f);
    }

    // 4. Applications screen (New Year Dark — empty list & Explorer menu card check)
    {
        let mut f = shell_fixture(Screen::Applications, true);
        f.view.app_rules.clear();
        f.view.installed_apps.clear();
        save("04_applications_empty_ny", f);
    }

    // 5. Statistics screen (New Year Dark — Reset button & donut center check)
    {
        let f = shell_fixture(Screen::Statistics, true);
        save("05_statistics_ny", f);
    }

    // 6. Widgets full catalog (tall canvas to inspect all 6 rich widget previews)
    {
        let f = shell_fixture(Screen::Widgets, true);
        let mut harness = Harness::builder()
            .with_size(egui::vec2(1280.0, 1520.0))
            .with_accessibility_check(false)
            .with_context_setup(theme::install_fonts)
            .build_ui_state(
                |ui, state| {
                    theme::apply(ui.ctx(), &state.theme);
                    let full = ui.ctx().content_rect();
                    let mut root = ui.new_child(egui::UiBuilder::new().max_rect(full));
                    root.set_clip_rect(full);
                    crate::app::shell_ui(&mut root, &mut state.view, &mut state.actions);
                },
                f,
            );
        harness.run_steps(6);
        let img = harness.render().expect("render widgets catalog");
        img.save(out_dir.join("06_widgets_full_ny.png"))
            .expect("save widgets catalog");
    }

    // 7. Home — 4-Cell Grid + Nimbo Smart Stack (timer+network+speed)
    {
        let mut f = shell_fixture(Screen::Home, true);
        f.view.settings.home_view_map = false;
        f.view.status.state = ConnState::Connected;
        f.view.settings.prefs.home_widgets = vec![
            "connection".into(),
            "timer+network+speed".into(),
            "subscriptions".into(),
        ];
        f.view
            .settings
            .prefs
            .home_widget_sizes
            .insert("connection".into(), "2x1".into());
        f.view
            .settings
            .prefs
            .home_widget_sizes
            .insert("timer".into(), "2x1".into());
        f.view
            .settings
            .prefs
            .home_widget_sizes
            .insert("subscriptions".into(), "4x1".into());
        save("07_home_stack_4cell", f);
    }

    // 8. Settings — Widgets moved out of sidebar into Settings → Application
    {
        let f = shell_fixture(Screen::Settings, true);
        save("08_settings_widgets_ny", f);
    }
}

#[test]
#[ignore = "renders update download progress preview PNG to NIMBO_DESKTOP_PREVIEW_DIR"]
fn render_update_download_progress_preview() {
    let out_dir = match std::env::var("NIMBO_DESKTOP_PREVIEW_DIR") {
        Ok(v) if !v.is_empty() => std::path::PathBuf::from(v),
        _ => return,
    };
    let _ = std::fs::create_dir_all(&out_dir);

    let mut f = shell_fixture(Screen::Settings, true);
    f.view.settings_page = Some(SettingsPage::Updates);
    f.view.about.version = "1.4.0-beta.1".into();
    f.view.updates.downloading = true;
    f.view.updates.download_stage = Some(nimbo_desktop_core::updater::DownloadStage::Downloading);
    f.view.updates.download_bytes = 26_004_685; // ~24.8 MB
    f.view.updates.download_total = 61_236_838; // ~58.4 MB
    f.view.updates.download_speed_bps = 6_501_171; // ~6.2 MB/s
    f.view.updates.info = Some(nimbo_desktop_core::updater::UpdateInfo {
        available: true,
        is_rebuild: true,
        channel: nimbo_desktop_core::state::UpdateChannel::Beta,
        current_version: "1.4.0-beta.1".into(),
        latest_version: "1.4.0-beta.1".into(),
        release_name: "Nimbo 1.4.0-beta.1".into(),
        notes: Some("## Интерактивная карта мира и 3D-глобус\n- Новый режим главного экрана Карта / 3D-шар.\n- Адаптивный установщик и прогресс загрузки обновлений.".into()),
        release_url: "https://github.com/BBGGVP5/nimbo/releases/tag/v1.4.0-beta.1".into(),
        published_at: Some("2026-12-07T07:32:30Z".into()),
        asset: Some(nimbo_desktop_core::updater::UpdateAsset {
            name: "NimboSetup_1.4.0-beta.1_x64.exe".into(),
            url: "https://example.invalid/NimboSetup.exe".into(),
            size: 61_236_838,
            digest: None,
            updated_at: Some("2026-12-07T07:31:50Z".into()),
        }),
    });

    let mut harness = Harness::builder()
        .with_size(egui::vec2(1100.0, 720.0))
        .with_accessibility_check(false)
        .with_context_setup(theme::install_fonts)
        .build_ui_state(
            |ui, state| {
                theme::apply(ui.ctx(), &state.theme);
                let full = ui.ctx().content_rect();
                let mut root = ui.new_child(egui::UiBuilder::new().max_rect(full));
                root.set_clip_rect(full);
                crate::app::shell_ui(&mut root, &mut state.view, &mut state.actions);
            },
            f,
        );
    harness.run_steps(4);
    let img = harness.render().expect("render update progress preview");
    img.save(out_dir.join("desktop_update_downloading_42pct.png"))
        .expect("save update progress png");
}

#[test]
fn ping_shortcut_picks_cancel_subscription_or_all() {
    let mut f = shell_fixture(Screen::Profiles, true);
    assert_eq!(
        crate::app::shortcut_ping_action(&f.view, None),
        Some(Action::PingAll)
    );
    f.view.screen = Screen::Servers;
    assert_eq!(
        crate::app::shortcut_ping_action(&f.view, Some("https://example.com/sub")),
        Some(Action::PingSubscription("https://example.com/sub".into()))
    );
    f.view.busy = Some(crate::model::Busy::Ping);
    assert_eq!(
        crate::app::shortcut_ping_action(&f.view, None),
        Some(Action::CancelPing)
    );
}

#[test]
fn tray_quick_servers_prioritizes_active_favorites_and_recent() {
    let f = shell_fixture(Screen::Profiles, true);
    let mut favs = std::collections::HashSet::new();
    let last_id = f.view.servers.last().unwrap().id.clone();
    favs.insert(last_id.clone());
    let picks = crate::tray::select_tray_quick_servers(
        &f.view.servers,
        &favs,
        &[],
        &f.view.settings.latency_protocol,
        &f.view.settings.prefs.latency_display_format,
        5,
    );
    assert!(picks.len() >= 2);
    assert!(picks[0].active);
    assert_eq!(picks[1].id, last_id);
}

#[test]
fn desktop_server_grouping_puts_favorites_adblock_bypass_regions_in_order() {
    let mk = |id: &str, name: &str| ServerRow {
        id: id.into(),
        name: name.into(),
        protocol: "VLESS".into(),
        subscription: "Main".into(),
        subscription_url: "https://example.com".into(),
        ping_ms: Some(100),
        active: false,
    };
    let list = vec![
        mk("r", "Германия"),
        mk("b", "Обход LTE #1"),
        mk("a", "Россия · Без рекламы"),
        mk("f", "Нидерланды"),
    ];
    let mut favs = std::collections::HashSet::new();
    favs.insert("f".to_owned());
    let grouped = crate::screens::profiles::group_desktop_servers(&list, &favs);
    assert_eq!(grouped.len(), 4);
    assert_eq!(grouped[0].1[0].id, "f");
    assert_eq!(grouped[1].1[0].id, "a");
    assert_eq!(grouped[2].1[0].id, "b");
    assert_eq!(grouped[3].1[0].id, "r");
}

#[test]
fn toolbar_navigates_both_ways_and_opens_server_picker() {
    use egui_kittest::kittest::Queryable;
    let mut app = shell_harness(shell_fixture(Screen::Settings, false));
    app.run();
    app.get_by_role_and_label(egui::Role::Button, "Назад")
        .click();
    app.run();
    assert!(matches!(
        app.state().actions.last(),
        Some(Action::Navigate(Screen::Home))
    ));
    app.state_mut().view.screen = Screen::Home;
    app.run();
    app.get_by_role_and_label(egui::Role::Button, "Вперёд")
        .click();
    app.run();
    assert!(matches!(
        app.state().actions.last(),
        Some(Action::Navigate(Screen::Settings))
    ));
    app.state_mut().view.screen = Screen::Settings;
    app.run();
    app.get_by_role_and_label(egui::Role::Button, "Поиск сервера")
        .click();
    app.run();
    app.event(egui::Event::Text("Япония".into()));
    app.run();
    app.key_press(egui::Key::Enter);
    app.run();
    assert!(matches!(app.state().actions.last(),Some(Action::SelectServer(id)) if id=="srv-4"));
}

#[test]
#[cfg(all(windows, target_arch = "x86_64"))]
fn zapret_versions_remember_strategies_and_install_independently() {
    use egui_kittest::kittest::Queryable;
    let mut f = fixture(ThemeMode::Light, Lang::Ru, Screen::Zapret, false);
    let prefs = &mut f.view.settings.prefs;
    for id in ["zapret_alt3", "zapret2_split", "xray_fragment_tls"] {
        model::select_bypass_strategy(prefs, id);
    }
    f.view.bypass.strategy_id = prefs.bypass_strategy.clone();
    let mut h = shell_harness(f);
    h.set_size(egui::vec2(710., 730.));
    h.run();
    h.get_by_role_and_label(egui::Role::Button, "Zapret 1")
        .click();
    h.run();
    assert!(
        matches!(h.state().actions.last(),Some(Action::SelectBypassStrategy(id)) if id=="zapret_alt3")
    );
    h.state_mut().view.bypass.strategy_id = "zapret_alt3".to_owned();
    h.run();
    h.snapshot("desktop_shell_zapret1");
    h.get_by_label("Установить Zapret 1").click();
    h.run();
    assert!(matches!(
        h.state().actions.last(),
        Some(Action::DownloadZapret)
    ));
    h.get_by_role_and_label(egui::Role::Button, "Zapret 2")
        .click();
    h.run();
    assert!(
        matches!(h.state().actions.last(),Some(Action::SelectBypassStrategy(id)) if id=="zapret2_split")
    );
    h.state_mut().view.bypass.strategy_id = "zapret2_split".to_owned();
    h.run();
    h.get_by_label("Установить Zapret 2").click();
    h.run();
    assert!(matches!(
        h.state().actions.last(),
        Some(Action::DownloadZapret2)
    ));
}

#[cfg(all(windows, target_arch = "x86_64"))]
#[test]
fn desktop_shell_zapret_new_year() {
    let mut f = fixture(ThemeMode::Dark, Lang::Ru, Screen::Zapret, true);
    f.view.bypass.strategy_id = "zapret2_auto".into();
    f.view.bypass.zapret2_installed = true;
    f.view.bypass.zapret_installed = true;
    f.view.bypass.zapret2_strategy = Some("multisplit");
    f.view.bypass.active = true;
    f.view.bypass.telegram_running = true;
    f.view.settings.prefs.zapret2_telegram = true;
    shell_snapshot("desktop_shell_zapret_new_year", f);
}

#[test]
fn desktop_glass_workspace() {
    use crate::appearance::{Appearance, Style};
    let mut glass = Appearance::default();
    glass.style = Style::Glass;
    for (screen, name) in [
        (Screen::Home, "Home"),
        (Screen::Profiles, "Profiles"),
        (Screen::Gaming, "Gaming"),
        (Screen::Zapret, "Zapret"),
        (Screen::Modules, "Plugins"),
        (Screen::Settings, "Settings"),
    ] {
        let mut preview = shell_fixture(screen, false);
        preview.view.subscriptions[0].expire = None;
        if screen == Screen::Zapret {
            preview.view.bypass.strategy_id = "zapret2_auto".into();
            preview.view.bypass.zapret2_installed = true;
            preview.view.status.state = ConnState::Disconnected;
        }
        let mut h = shell_harness(preview);
        glass.save(&h.ctx);
        h.run_steps(4);
        assert_eq!(crate::appearance::get(&h.ctx).style, Style::Glass);
        if let Some(dir) = std::env::var_os("NIMBO_FLOW_QA") {
            h.render()
                .unwrap()
                .save(PathBuf::from(&dir).join(format!("Glass-{name}.png")))
                .unwrap();
        }
    }
}

#[test]
fn desktop_flow_glass() {
    use crate::appearance::{Appearance, Style};
    use egui_kittest::kittest::Queryable;
    let mut appearance = Appearance::default();
    appearance.style = Style::Glass;
    let mut h = shell_harness(shell_fixture(Screen::Home, false));
    appearance.save(&h.ctx);
    h.run_steps(3);
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::K);
    h.run_steps(15);
    let save = |h: &mut Harness<'static, Fixture>, name: &str| {
        if let Some(dir) = std::env::var_os("NIMBO_FLOW_QA") {
            h.render()
                .unwrap()
                .save(PathBuf::from(&dir).join(format!("{name}.png")))
                .unwrap();
        }
    };
    save(&mut h, "Sheet");
    h.get_by_role_and_label(egui::Role::Button, "Изменить высоту")
        .click();
    h.run_steps(15);
    save(&mut h, "SheetFull");
    h.key_press(egui::Key::Escape);
    h.run_steps(16);
    assert!(h.query_by_label("Изменить высоту").is_none());
    let mut h = shell_harness(shell_fixture(Screen::Profiles, false));
    appearance.save(&h.ctx);
    h.run_steps(4);
    h.get_by_role_and_label(egui::Role::Button, "Добавить подписку")
        .click();
    h.run_steps(14);
    save(&mut h, "Plus");
    h.get_by_role_and_label(egui::Role::Button, "Ввести ссылку")
        .click();
    h.run_steps(4);
    assert!(h.state().view.show_add_sub);
}

#[test]
fn desktop_flow_keyboard_selection() {
    use crate::appearance::{Appearance, Style};
    let mut appearance = Appearance::default();
    appearance.style = Style::Glass;
    for active in [false, true] {
        let mut f = shell_fixture(Screen::Home, false);
        if active {
            connected(&mut f.view);
        }
        let mut h = shell_harness(f);
        appearance.save(&h.ctx);
        h.run_steps(3);
        h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::K);
        h.run_steps(15);
        h.event(egui::Event::Text("Япония".into()));
        h.run_steps(3);
        h.key_press(egui::Key::Enter);
        h.run_steps(16);
        let picked = h
            .state()
            .actions
            .iter()
            .filter(|a| match a {
                Action::ConnectServer(id) => active && id == "srv-4",
                Action::SelectServer(id) => !active && id == "srv-4",
                _ => false,
            })
            .count();
        assert_eq!(picked, 1, "active={active}");
    }
}

/// Optional recording at a fixed timestep, using the real shell and input handlers.
#[test]
fn desktop_flow_preview() {
    use crate::appearance::{Appearance, Style};
    use egui_kittest::kittest::Queryable;
    let Some(output) = std::env::var_os("NIMBO_FLOW_VIDEO") else {
        return;
    };
    let dir = PathBuf::from(output);
    std::fs::create_dir_all(&dir).unwrap();
    let first = std::env::var("NIMBO_FLOW_FIRST_FRAME")
        .ok()
        .and_then(|s| s.parse::<usize>().ok())
        .unwrap_or_default();
    let mut counter = 0;
    for (screen, motion, length) in [
        (Screen::Home, crate::flow::Motion::Bounce, 166),
        (Screen::Profiles, crate::flow::Motion::Smooth, 60),
        (Screen::Profiles, crate::flow::Motion::Cascade, 60),
    ] {
        let mut h = shell_harness_at(shell_fixture(screen, false), 1. / 30.);
        let mut appearance = Appearance::default();
        appearance.style = Style::Glass;
        appearance.motion = motion;
        appearance.save(&h.ctx);
        h.run_steps(4);
        for frame in 0..length {
            match (screen, frame) {
                (Screen::Home, 10) => h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::K),
                (Screen::Home, 46 | 87 | 115) => h
                    .get_by_role_and_label(egui::Role::Button, "Изменить высоту")
                    .click(),
                (Screen::Home, 146) | (Screen::Profiles, 44) => h.key_press(egui::Key::Escape),
                (Screen::Profiles, 8) => h
                    .get_by_role_and_label(egui::Role::Button, "Добавить подписку")
                    .click(),
                _ => {}
            }
            h.run_steps(1);
            if counter >= first {
                h.render()
                    .unwrap()
                    .save(dir.join(format!("{counter:04}.png")))
                    .unwrap();
            }
            counter += 1;
        }
    }
}

#[test]
fn desktop_appearance_variants() {
    use crate::appearance::{Appearance, Style};
    use egui_kittest::kittest::Queryable;
    for (style, name, screen) in [
        (Style::Glass, "Servers-glass", Screen::Profiles),
        (Style::Material, "Servers-material", Screen::Profiles),
        (Style::Classic, "Appearance", Screen::Settings),
        (Style::Classic, "Servers-narrow", Screen::Profiles),
    ] {
        let mut f = shell_fixture(screen, false);
        if screen == Screen::Settings {
            f.view.settings_page = Some(crate::model::SettingsPage::Appearance);
        }
        let mut h = shell_harness(f);
        if name == "Servers-narrow" {
            h.set_size(egui::vec2(728., 930.));
        }
        let mut a = Appearance::default();
        a.style = style;
        a.save(&h.ctx);
        h.run_steps(4);
        if let Some(dir) = std::env::var_os("NIMBO_GAMING_QA") {
            h.render()
                .unwrap()
                .save(PathBuf::from(&dir).join(format!("{name}.png")))
                .unwrap();
        }

        if screen == Screen::Settings {
            for (label, expected) in [
                ("Жидкое стекло", Style::Glass),
                ("Material 3", Style::Material),
                ("Nimbo", Style::Classic),
            ] {
                h.get_by_role_and_label(egui::Role::Button, label).click();
                h.run_steps(3);
                assert_eq!(crate::appearance::get(&h.ctx).style, expected);
            }
        }
    }
}
