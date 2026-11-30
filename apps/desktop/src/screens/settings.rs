//! Settings: a hub with search, a simple/advanced switch and detail pages.

use eframe::egui::{
    self, Align, Align2, CornerRadius, FontId, Layout, Margin, RichText, Sense, Stroke, Ui, Vec2,
};

use nimbo_desktop_core::state::{ConnectionMode, Language, ThemeMode, UpdateChannel};

use crate::model::{Action, AppView, CorePref, PrefsPatch, Screen, SettingsPage, StatsTab};
use crate::screens::{page_header, page_header_actions, scroll_page};
use crate::theme::Theme;
use crate::widgets::{self, Glyph};

const ACCENTS: [(&str, &str); 6] = [
    ("#75a7ff", "Небо"),
    ("#7cd4fd", "Лёд"),
    ("#8ef0c0", "Мята"),
    ("#ffd479", "Янтарь"),
    ("#ff9db0", "Роза"),
    ("#c3a6ff", "Сирень"),
];

#[derive(Clone, Copy)]
enum TileTarget {
    Page(SettingsPage),
    Screen(Screen),
    Logs,
    Ping,
}

struct Tile {
    glyph: Glyph,
    title: String,
    subtitle: String,
    target: TileTarget,
}

pub fn show(ui: &mut Ui, app: &mut AppView, actions: &mut Vec<Action>) {
    scroll_page(ui, "settings", |ui| match app.settings_page {
        Some(page) => detail(ui, app, actions, page),
        None => hub(ui, app, actions),
    });
}

fn hub(ui: &mut Ui, app: &mut AppView, actions: &mut Vec<Action>) {
    let theme = app.theme.clone();
    let lang = app.lang;
    page_header(
        ui,
        app,
        lang.tr("Настройки", "Settings"),
        lang.tr("Всё нужное — на своём месте.", "Everything in its place."),
    );
    ui.add_space(14.0);

    let width = ui.available_width();
    ui.horizontal(|ui| {
        let search_width = (width - 232.0).max(240.0);
        ui.allocate_ui_with_layout(
            Vec2::new(search_width, 46.0),
            Layout::left_to_right(Align::Center),
            |ui| {
                ui.set_width(search_width);
                widgets::search_field(
                    ui,
                    &theme,
                    &mut app.settings_query,
                    lang.tr("Поиск: DNS, ядро, тема…", "Search: DNS, core, theme…"),
                );
            },
        );
        ui.add_space(12.0);
        let options = [
            (false, lang.tr("Простой", "Simple")),
            (true, lang.tr("Расширенный", "Advanced")),
        ];
        if let Some(advanced) =
            widgets::segmented(ui, &theme, "settings-mode", &options, app.settings_advanced)
        {
            app.settings_advanced = advanced;
        }
    });
    ui.add_space(20.0);

    if app.settings_advanced {
        advanced_cards(ui, app, actions);
        return;
    }

    let q = app.settings_query.trim().to_lowercase();
    let keep = |tile: &Tile| {
        q.is_empty()
            || tile.title.to_lowercase().contains(&q)
            || tile.subtitle.to_lowercase().contains(&q)
    };

    let connection = vec![Tile {
        glyph: Glyph::Power,
        title: lang.tr("Соединение", "Connection").to_owned(),
        subtitle: lang
            .tr("Ядро: Xray · TUN · Kill Switch", "Core: Xray · TUN · Kill switch")
            .to_owned(),
        target: TileTarget::Page(SettingsPage::Connection),
    }];
    let diagnostics = vec![
        Tile {
            glyph: Glyph::Ping,
            title: lang.tr("Проверка задержки", "Latency check").to_owned(),
            subtitle: "Nimbo Ping".to_owned(),
            target: TileTarget::Ping,
        },
        Tile {
            glyph: Glyph::Info,
            title: lang.tr("Проверка сети", "Network check").to_owned(),
            subtitle: lang
                .tr("Белые списки, пинг и скорость", "Allowlists, ping and speed")
                .to_owned(),
            target: TileTarget::Page(SettingsPage::NetworkCheck),
        },
        Tile {
            glyph: Glyph::Copy,
            title: lang.tr("Логи", "Logs").to_owned(),
            subtitle: lang
                .tr("Отчёт об ошибке · журнал ядра", "Bug report · core log")
                .to_owned(),
            target: TileTarget::Logs,
        },
    ];
    let subscriptions = vec![
        Tile {
            glyph: Glyph::Refresh,
            title: lang.tr("Подписки", "Subscriptions").to_owned(),
            subtitle: lang
                .tr("Обновление и импорт", "Updates and import")
                .to_owned(),
            target: TileTarget::Screen(Screen::Profiles),
        },
        Tile {
            glyph: Glyph::Folder,
            title: lang.tr("Резервная копия", "Backup").to_owned(),
            subtitle: lang
                .tr("Экспорт и восстановление", "Export and restore")
                .to_owned(),
            target: TileTarget::Page(SettingsPage::Backup),
        },
    ];
    let application = vec![
        Tile {
            glyph: Glyph::Star,
            title: lang.tr("Внешний вид", "Appearance").to_owned(),
            subtitle: lang
                .tr("Тема, цвет и язык", "Theme, colour and language")
                .to_owned(),
            target: TileTarget::Page(SettingsPage::Appearance),
        },
        Tile {
            glyph: Glyph::ChevronDown,
            title: lang.tr("Общие", "General").to_owned(),
            subtitle: lang
                .tr("Запуск и поведение", "Startup and behaviour")
                .to_owned(),
            target: TileTarget::Page(SettingsPage::General),
        },
        Tile {
            glyph: Glyph::ArrowDown,
            title: lang.tr("Обновления", "Updates").to_owned(),
            subtitle: format!("v{}", app.about.version),
            target: TileTarget::Page(SettingsPage::Updates),
        },
    ];

    let connection: Vec<_> = connection.into_iter().filter(|t| keep(t)).collect();
    let diagnostics: Vec<_> = diagnostics.into_iter().filter(|t| keep(t)).collect();
    let subscriptions: Vec<_> = subscriptions.into_iter().filter(|t| keep(t)).collect();
    let application: Vec<_> = application.into_iter().filter(|t| keep(t)).collect();

    if connection.is_empty()
        && diagnostics.is_empty()
        && subscriptions.is_empty()
        && application.is_empty()
    {
        widgets::empty_state(
            ui,
            &theme,
            lang.tr("Ничего не найдено", "Nothing found"),
            lang.tr(
                "Попробуйте другой запрос: DNS, ядро, тема.",
                "Try another query: DNS, core, theme.",
            ),
        );
        return;
    }

    let column = (width - 18.0) / 2.0;
    if !connection.is_empty() || !subscriptions.is_empty() {
        ui.horizontal_top(|ui| {
            ui.allocate_ui_with_layout(
                Vec2::new(column, 0.0),
                Layout::top_down(Align::Min),
                |ui| {
                    if !connection.is_empty() {
                        group(
                            ui,
                            app,
                            actions,
                            lang.tr("Соединение", "Connection"),
                            &connection,
                        );
                    }
                },
            );
            ui.add_space(18.0);
            ui.allocate_ui_with_layout(
                Vec2::new(column, 0.0),
                Layout::top_down(Align::Min),
                |ui| {
                    if !subscriptions.is_empty() {
                        group(
                            ui,
                            app,
                            actions,
                            lang.tr("Подписки", "Subscriptions"),
                            &subscriptions,
                        );
                    }
                },
            );
        });
        if !diagnostics.is_empty() || !application.is_empty() {
            ui.add_space(30.0);
        }
    }
    if !diagnostics.is_empty() || !application.is_empty() {
        ui.horizontal_top(|ui| {
            ui.allocate_ui_with_layout(
                Vec2::new(column, 0.0),
                Layout::top_down(Align::Min),
                |ui| {
                    if !diagnostics.is_empty() {
                        group(
                            ui,
                            app,
                            actions,
                            lang.tr("Диагностика", "Diagnostics"),
                            &diagnostics,
                        );
                    }
                },
            );
            ui.add_space(18.0);
            ui.allocate_ui_with_layout(
                Vec2::new(column, 0.0),
                Layout::top_down(Align::Min),
                |ui| {
                    if !application.is_empty() {
                        group(
                            ui,
                            app,
                            actions,
                            lang.tr("Приложение", "Application"),
                            &application,
                        );
                    }
                },
            );
        });
    }
}

fn advanced_cards(ui: &mut Ui, app: &mut AppView, actions: &mut Vec<Action>) {
    let width = ui.available_width();
    ui.horizontal_top(|ui| {
        let column = (width - 14.0) / 2.0;
        ui.allocate_ui_with_layout(
            Vec2::new(column, 0.0),
            Layout::top_down(Align::Min),
            |ui| {
                appearance_card(ui, app, actions);
                ui.add_space(12.0);
                language_card(ui, app, actions);
            },
        );
        ui.add_space(14.0);
        ui.allocate_ui_with_layout(
            Vec2::new(column, 0.0),
            Layout::top_down(Align::Min),
            |ui| {
                network_card(ui, app, actions);
                ui.add_space(12.0);
                startup_card(ui, app, actions);
            },
        );
    });
    ui.add_space(12.0);
    core_card(ui, app, actions);
    ui.add_space(12.0);
    updates_card(ui, app, actions);
}

fn group(ui: &mut Ui, app: &mut AppView, actions: &mut Vec<Action>, label: &str, tiles: &[Tile]) {
    let theme = app.theme.clone();
    widgets::group_label(ui, &theme, label);
    ui.add_space(7.0);
    egui::Frame::new()
        .fill(theme.palette.surface_strong)
        .stroke(Stroke::new(1.0, theme.palette.border))
        .corner_radius(CornerRadius::same(18))
        .inner_margin(Margin::same(6))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            for (index, tile) in tiles.iter().enumerate() {
                if index > 0 {
                    ui.add_space(2.0);
                    egui::Frame::new()
                        .inner_margin(Margin::symmetric(16, 0))
                        .show(ui, |ui| widgets::divider(ui, &theme));
                    ui.add_space(2.0);
                }
                if tile_row(ui, &theme, tile) {
                    match tile.target {
                        TileTarget::Page(page) => app.settings_page = Some(page),
                        TileTarget::Screen(screen) => actions.push(Action::Navigate(screen)),
                        TileTarget::Logs => {
                            app.stats_tab = StatsTab::Logs;
                            actions.push(Action::Navigate(Screen::Statistics));
                        }
                        TileTarget::Ping => {
                            actions.push(Action::PingAll);
                            actions.push(Action::Navigate(Screen::Servers));
                        }
                    }
                }
            }
        });
}

fn tile_row(ui: &mut Ui, theme: &Theme, tile: &Tile) -> bool {
    let width = ui.available_width();
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, 72.0), Sense::click());
    let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
    if response.hovered() {
        ui.painter().rect_filled(
            rect.shrink2(Vec2::new(0.0, 2.0)),
            CornerRadius::same(12),
            theme.palette.soft,
        );
    }
    let icon = egui::Rect::from_min_size(
        rect.left_top() + Vec2::new(14.0, 16.0),
        Vec2::splat(40.0),
    );
    ui.painter()
        .rect_filled(icon, CornerRadius::same(12), theme.palette.control);
    widgets::paint_glyph(ui.painter(), icon.center(), tile.glyph, theme.palette.text);
    let text_x = icon.right() + 14.0;
    ui.painter().text(
        egui::pos2(text_x, rect.center().y - 10.0),
        Align2::LEFT_CENTER,
        &tile.title,
        FontId::new(15.0, egui::FontFamily::Proportional),
        theme.palette.text,
    );
    ui.painter().text(
        egui::pos2(text_x, rect.center().y + 11.0),
        Align2::LEFT_CENTER,
        &tile.subtitle,
        FontId::new(12.0, egui::FontFamily::Proportional),
        theme.palette.text_secondary,
    );
    widgets::paint_glyph(
        ui.painter(),
        egui::pos2(rect.right() - 20.0, rect.center().y),
        Glyph::ChevronRight,
        theme.palette.text_secondary,
    );
    response.clicked()
}

fn detail(ui: &mut Ui, app: &mut AppView, actions: &mut Vec<Action>, page: SettingsPage) {
    let theme = app.theme.clone();
    let lang = app.lang;
    let (title, subtitle) = match page {
        SettingsPage::Connection => (
            lang.tr("Соединение", "Connection"),
            lang.tr(
                "Ядро, режим подключения и Kill Switch",
                "Core, connection mode and kill switch",
            ),
        ),
        SettingsPage::Backup => (
            lang.tr("Резервная копия", "Backup"),
            lang.tr(
                "Экспорт и восстановление конфигурации",
                "Export and restore your configuration",
            ),
        ),
        SettingsPage::NetworkCheck => (
            lang.tr("Проверка сети", "Network check"),
            lang.tr(
                "Доступность сервисов, телеметрия и DNS",
                "Service reachability, telemetry and DNS",
            ),
        ),
        SettingsPage::Appearance => (
            lang.tr("Внешний вид", "Appearance"),
            lang.tr("Тема, цвет и язык", "Theme, colour and language"),
        ),
        SettingsPage::General => (
            lang.tr("Общие", "General"),
            lang.tr("Запуск и поведение", "Startup and behaviour"),
        ),
        SettingsPage::Updates => (
            lang.tr("Обновления", "Updates"),
            lang.tr(
                "Канал обновлений и новости проекта",
                "Update channel and project news",
            ),
        ),
    };
    let mut back = false;
    page_header_actions(ui, app, title, subtitle, |ui| {
        if widgets::secondary_button(ui, &theme, lang.tr("Назад", "Back")).clicked() {
            back = true;
        }
    });
    ui.add_space(14.0);

    match page {
        SettingsPage::Connection => {
            network_card(ui, app, actions);
            ui.add_space(12.0);
            core_card(ui, app, actions);
        }
        SettingsPage::Backup => backup_card(ui, app, actions),
        SettingsPage::NetworkCheck => {
            network_check_page(ui, app, actions);
            ui.add_space(12.0);
            ping_card(ui, app, actions);
        }
        SettingsPage::Appearance => {
            appearance_card(ui, app, actions);
            ui.add_space(12.0);
            language_card(ui, app, actions);
        }
        SettingsPage::General => {
            startup_card(ui, app, actions);
        }
        SettingsPage::Updates => {
            updates_card(ui, app, actions);
            ui.add_space(12.0);
            core_card(ui, app, actions);
        }
    }
    if back {
        app.settings_page = None;
    }
}

fn backup_card(ui: &mut Ui, app: &AppView, actions: &mut Vec<Action>) {
    let theme = &app.theme;
    widgets::card(ui, theme, |ui| {
        widgets::section_title(ui, theme, app.lang.tr("Резервная копия", "Backup"));
        ui.add_space(6.0);
        widgets::muted(
            ui,
            theme,
            app.lang.tr(
                "Подписки, маршрутизация и настройки в одном JSON-файле.",
                "Subscriptions, routing and settings in one JSON file.",
            ),
        );
        ui.add_space(12.0);
        if widgets::primary_button(
            ui,
            theme,
            app.lang.tr("Скопировать резервную копию", "Copy backup"),
            true,
        )
        .clicked()
        {
            actions.push(Action::ExportBackup);
        }
    });
}

fn ping_card(ui: &mut Ui, app: &AppView, actions: &mut Vec<Action>) {
    let theme = &app.theme;
    widgets::card(ui, theme, |ui| {
        widgets::section_title(ui, theme, app.lang.tr("Проверка задержки", "Latency check"));
        ui.add_space(6.0);
        widgets::muted(
            ui,
            theme,
            app.lang.tr(
                "Пингует все серверы активной подписки и показывает задержку.",
                "Pings every server in the active subscription and shows latencies.",
            ),
        );
        ui.add_space(12.0);
        if widgets::primary_button(ui, theme, app.lang.tr("Пинговать все", "Ping all"), true)
            .clicked()
        {
            actions.push(Action::PingAll);
        }
    });
}

fn appearance_card(ui: &mut Ui, app: &AppView, actions: &mut Vec<Action>) {
    let theme = &app.theme;
    widgets::card(ui, theme, |ui| {
        widgets::section_title(ui, theme, app.lang.tr("Внешний вид", "Appearance"));
        ui.add_space(8.0);
        ui.label(
            RichText::new(app.lang.tr("Тема", "Theme"))
                .size(12.5)
                .color(theme.palette.text),
        );
        ui.add_space(4.0);
        let options = [
            (ThemeMode::System, app.lang.tr("Система", "System")),
            (ThemeMode::Dark, app.lang.tr("Тёмная", "Dark")),
            (ThemeMode::Black, app.lang.tr("Чёрная", "Black")),
            (ThemeMode::Light, app.lang.tr("Светлая", "Light")),
        ];
        if let Some(mode) =
            widgets::segmented(ui, theme, "theme-mode", &options, app.settings.theme_mode)
        {
            actions.push(Action::PatchPreferences(PrefsPatch::ThemeMode(mode)));
        }

        ui.add_space(10.0);
        let mut seasonal = app.settings.seasonal;
        if widgets::toggle_row(
            ui,
            theme,
            app.lang.tr("Новогоднее оформление", "New Year theme"),
            app.lang.tr(
                "Снег, гирлянды и зимняя палитра",
                "Snow, garlands and a winter palette",
            ),
            &mut seasonal,
        ) {
            actions.push(Action::PatchPreferences(PrefsPatch::Seasonal(seasonal)));
        }

        ui.add_space(10.0);
        ui.label(
            RichText::new(app.lang.tr("Акцент", "Accent"))
                .size(12.5)
                .color(theme.palette.text),
        );
        ui.add_space(6.0);
        ui.horizontal_wrapped(|ui| {
            for (hex, name) in ACCENTS {
                let selected = app.settings.accent_color.eq_ignore_ascii_case(hex);
                let color = crate::theme::parse_hex(hex).unwrap_or(theme.palette.accent);
                let (rect, response) =
                    ui.allocate_exact_size(Vec2::splat(26.0), egui::Sense::click());
                let response = response.on_hover_text(name);
                ui.painter().circle_filled(rect.center(), 11.0, color);
                if selected {
                    ui.painter().circle_stroke(
                        rect.center(),
                        13.0,
                        egui::Stroke::new(2.0, theme.palette.text),
                    );
                } else if response.hovered() {
                    ui.painter().circle_stroke(
                        rect.center(),
                        13.0,
                        egui::Stroke::new(1.0, theme.palette.border),
                    );
                }
                if response.clicked() {
                    actions.push(Action::PatchPreferences(PrefsPatch::Accent(
                        (*hex).to_owned(),
                    )));
                }
            }
        });
    });
}

fn language_card(ui: &mut Ui, app: &AppView, actions: &mut Vec<Action>) {
    let theme = &app.theme;
    widgets::card(ui, theme, |ui| {
        widgets::section_title(ui, theme, app.lang.tr("Язык", "Language"));
        ui.add_space(8.0);
        let options = [
            (Language::Ru, "Русский"),
            (Language::En, "English"),
            (Language::System, app.lang.tr("Система", "System")),
        ];
        if let Some(language) =
            widgets::segmented(ui, theme, "language", &options, app.settings.language)
        {
            actions.push(Action::PatchPreferences(PrefsPatch::Language(language)));
        }
        ui.add_space(6.0);
        widgets::muted(
            ui,
            theme,
            app.lang.tr(
                "Интерфейс переключается сразу, без перезапуска.",
                "The interface switches immediately, without a restart.",
            ),
        );
    });
}

fn network_check_page(ui: &mut Ui, app: &AppView, actions: &mut Vec<Action>) {
    let theme = &app.theme;
    let lang = app.lang;
    widgets::card(ui, theme, |ui| {
        ui.horizontal(|ui| {
            widgets::section_title(ui, theme, lang.tr("Проверка сети", "Network check"));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if app.network_check.running {
                    ui.spinner();
                } else if widgets::primary_button(
                    ui,
                    theme,
                    lang.tr("Проверить", "Run check"),
                    true,
                )
                .clicked()
                {
                    actions.push(Action::RunNetworkCheck);
                }
            });
        });
        ui.add_space(6.0);
        widgets::muted(
            ui,
            theme,
            lang.tr(
                "Проверяет доступность сервисов, телеметрию и DNS через текущий маршрут.",
                "Checks services, telemetry and DNS through the current route.",
            ),
        );

        if let Some(error) = &app.network_check.error {
            ui.add_space(8.0);
            ui.label(
                RichText::new(error)
                    .size(12.0)
                    .color(theme.palette.red),
            );
        }

        if app.network_check.ran {
            ui.add_space(10.0);
            widgets::pill(
                ui,
                theme,
                if app.network_check.via_proxy {
                    lang.tr("Через прокси Nimbo", "Through the Nimbo proxy")
                } else {
                    lang.tr("Напрямую", "Direct")
                },
                theme.palette.text_secondary,
            );
        }

        let groups = [
            (
                "international",
                lang.tr("Международные", "International"),
            ),
            ("local", lang.tr("Локальные", "Local")),
            ("telemetry", lang.tr("Телеметрия", "Telemetry")),
            ("infra", lang.tr("Инфраструктура", "Infrastructure")),
        ];
        for (key, label) in groups {
            let items: Vec<_> = app
                .network_check
                .items
                .iter()
                .filter(|item| item.group == key)
                .collect();
            if items.is_empty() {
                continue;
            }
            ui.add_space(12.0);
            widgets::divider(ui, theme);
            ui.add_space(8.0);
            widgets::group_label(ui, theme, label);
            ui.add_space(4.0);
            for item in items {
                ui.horizontal(|ui| {
                    let color = if item.available {
                        theme.palette.green
                    } else {
                        theme.palette.red
                    };
                    widgets::dot(ui, color);
                    ui.label(
                        RichText::new(&item.id)
                            .size(12.5)
                            .color(theme.palette.text),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let value = match item.elapsed_ms {
                            Some(ms) => format!("{ms} {}", lang.tr("мс", "ms")),
                            None => item.detail.clone(),
                        };
                        ui.label(
                            RichText::new(value)
                                .size(11.5)
                                .color(theme.palette.text_secondary),
                        );
                    });
                });
                ui.add_space(4.0);
            }
        }

        if app.network_check.ran && app.network_check.items.is_empty() {
            ui.add_space(12.0);
            widgets::empty_state(
                ui,
                theme,
                lang.tr("Нет результатов", "No results"),
                lang.tr(
                    "Запустите проверку, когда соединение установлено.",
                    "Run the check once a connection is active.",
                ),
            );
        }
    });
}

fn network_card(ui: &mut Ui, app: &AppView, actions: &mut Vec<Action>) {
    let theme = &app.theme;
    widgets::card(ui, theme, |ui| {
        widgets::section_title(ui, theme, app.lang.tr("Сеть", "Network"));
        ui.add_space(8.0);
        ui.label(
            RichText::new(app.lang.tr("Режим подключения", "Connection mode"))
                .size(12.5)
                .color(theme.palette.text),
        );
        ui.add_space(4.0);
        let options = [
            (ConnectionMode::SystemProxy, app.lang.tr("Прокси", "Proxy")),
            (ConnectionMode::Tun, "TUN"),
            (ConnectionMode::Both, app.lang.tr("Оба", "Both")),
        ];
        if let Some(mode) = widgets::segmented(
            ui,
            theme,
            "connection-mode",
            &options,
            app.settings.connection_mode,
        ) {
            actions.push(Action::PatchPreferences(PrefsPatch::ConnectionMode(mode)));
        }

        ui.add_space(10.0);
        let mut kill_switch = app.settings.kill_switch;
        if widgets::toggle_row(
            ui,
            theme,
            app.lang.tr("Kill switch", "Kill switch"),
            app.lang.tr(
                "Блокировать трафик при обрыве туннеля",
                "Block traffic when the tunnel drops",
            ),
            &mut kill_switch,
        ) {
            actions.push(Action::PatchPreferences(PrefsPatch::KillSwitch(kill_switch)));
        }

        ui.add_space(8.0);
        widgets::divider(ui, theme);
        ui.add_space(8.0);
        status_row(
            ui,
            theme,
            app.lang.tr("Системный помощник", "System helper"),
            if app.settings.helper_installed {
                app.lang.tr("Установлен", "Installed")
            } else {
                app.lang.tr("Не установлен", "Not installed")
            },
            app.settings.helper_installed,
        );
        ui.add_space(4.0);
        status_row(
            ui,
            theme,
            "TUN",
            if app.settings.tun_message.is_empty() {
                if app.settings.tun_ready {
                    app.lang.tr("Готов", "Ready")
                } else {
                    app.lang.tr("Не готов", "Not ready")
                }
            } else {
                &app.settings.tun_message
            },
            app.settings.tun_ready,
        );
        if !app.settings.tun_ready {
            ui.add_space(6.0);
            if widgets::secondary_button(
                ui,
                theme,
                app.lang.tr("Установить драйвер TUN", "Install TUN driver"),
            )
            .clicked()
            {
                actions.push(Action::InstallTun);
            }
        }
    });
}

fn startup_card(ui: &mut Ui, app: &AppView, actions: &mut Vec<Action>) {
    let theme = &app.theme;
    widgets::card(ui, theme, |ui| {
        widgets::section_title(ui, theme, app.lang.tr("Запуск", "Startup"));
        ui.add_space(8.0);
        let mut launch = app.settings.launch_at_login;
        if widgets::toggle_row(
            ui,
            theme,
            app.lang.tr("Запускать при входе", "Launch at login"),
            "",
            &mut launch,
        ) {
            actions.push(Action::PatchPreferences(PrefsPatch::LaunchAtLogin(launch)));
        }
        let mut auto_connect = app.settings.auto_connect;
        if widgets::toggle_row(
            ui,
            theme,
            app.lang.tr("Подключаться автоматически", "Connect automatically"),
            "",
            &mut auto_connect,
        ) {
            actions.push(Action::PatchPreferences(PrefsPatch::AutoConnect(auto_connect)));
        }
        let mut minimized = app.settings.start_minimized;
        if widgets::toggle_row(
            ui,
            theme,
            app.lang.tr("Стартовать свёрнутым", "Start minimized"),
            "",
            &mut minimized,
        ) {
            actions.push(Action::PatchPreferences(PrefsPatch::StartMinimized(minimized)));
        }
        let mut tray = app.settings.minimize_to_tray;
        if widgets::toggle_row(
            ui,
            theme,
            app.lang.tr("Сворачивать в трей", "Minimize to tray"),
            "",
            &mut tray,
        ) {
            actions.push(Action::PatchPreferences(PrefsPatch::MinimizeToTray(tray)));
        }
        let mut ping = app.settings.ping_on_launch;
        if widgets::toggle_row(
            ui,
            theme,
            app.lang.tr("Пинговать при запуске", "Ping on launch"),
            "",
            &mut ping,
        ) {
            actions.push(Action::PatchPreferences(PrefsPatch::PingOnLaunch(ping)));
        }
    });
}

fn core_card(ui: &mut Ui, app: &AppView, actions: &mut Vec<Action>) {
    let theme = &app.theme;
    widgets::card(ui, theme, |ui| {
        widgets::section_title(ui, theme, app.lang.tr("Ядро", "Core"));
        ui.add_space(4.0);
        widgets::muted(
            ui,
            theme,
            app.lang.tr(
                "Предпочтение применяется к следующему подключению.",
                "The preference applies to the next connection.",
            ),
        );
        ui.add_space(10.0);
        let width = ui.available_width();
        let card_width = ((width - 36.0) / 4.0).max(140.0);
        ui.horizontal_wrapped(|ui| {
            for core in CorePref::ALL {
                let selected = app.settings.core == core;
                let frame = egui::Frame::new()
                    .fill(if selected {
                        theme.palette.accent.gamma_multiply(if theme.dark { 0.22 } else { 0.14 })
                    } else {
                        theme.palette.control
                    })
                    .stroke(egui::Stroke::new(
                        if selected { 1.5 } else { 1.0 },
                        if selected {
                            theme.palette.accent
                        } else {
                            theme.palette.border
                        },
                    ))
                    .corner_radius(egui::CornerRadius::same(14))
                    .inner_margin(egui::Margin::same(12));
                let response = frame
                    .show(ui, |ui| {
                        ui.set_width(card_width - 24.0);
                        ui.label(
                            RichText::new(core.label())
                                .size(14.0)
                                .strong()
                                .color(theme.palette.text),
                        );
                        ui.add_space(2.0);
                        ui.label(
                            RichText::new(core.description(app.lang))
                                .size(11.0)
                                .color(theme.palette.text_secondary),
                        );
                    })
                    .response;
                let response = response.interact(egui::Sense::click());
                if response.clicked() {
                    actions.push(Action::SetCore(core));
                }
                if response.hovered() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                }
            }
        });
    });
}

fn updates_card(ui: &mut Ui, app: &AppView, actions: &mut Vec<Action>) {
    let theme = &app.theme;
    widgets::card(ui, theme, |ui| {
        ui.horizontal(|ui| {
            widgets::section_title(ui, theme, app.lang.tr("Обновления", "Updates"));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if widgets::secondary_button(
                    ui,
                    theme,
                    app.lang.tr("Проверить сейчас", "Check now"),
                )
                .clicked()
                {
                    actions.push(Action::CheckUpdates);
                }
            });
        });
        ui.add_space(8.0);
        if app.updates.checking {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(
                    RichText::new(app.lang.tr("Проверяем обновления…", "Checking for updates…"))
                        .size(12.0)
                        .color(theme.palette.text_secondary),
                );
            });
        } else if let Some(error) = &app.updates.error {
            ui.label(
                RichText::new(error)
                    .size(12.0)
                    .color(theme.palette.red),
            );
        } else if let Some(info) = &app.updates.info {
            if info.available {
                widgets::pill(
                    ui,
                    theme,
                    &format!(
                        "{} {}",
                        app.lang.tr("Доступна версия", "Version available"),
                        info.latest_version
                    ),
                    theme.palette.green,
                );
                ui.add_space(6.0);
                ui.label(
                    RichText::new(&info.release_name)
                        .size(13.0)
                        .color(theme.palette.text),
                );
                if let Some(notes) = &info.notes {
                    ui.add_space(4.0);
                    let preview: Vec<&str> = notes.lines().take(6).collect();
                    widgets::muted(ui, theme, &preview.join("\n"));
                }
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if app.updates.downloading {
                        ui.spinner();
                        ui.label(
                            RichText::new(
                                app.lang
                                    .tr("Скачиваем установщик…", "Downloading the installer…"),
                            )
                            .size(12.0)
                            .color(theme.palette.text_secondary),
                        );
                    } else if widgets::primary_button(
                        ui,
                        theme,
                        app.lang.tr("Скачать и установить", "Download and install"),
                        true,
                    )
                    .clicked()
                    {
                        actions.push(Action::DownloadUpdate);
                    }
                    if let Some(asset) = &info.asset {
                        ui.add_space(8.0);
                        let size = asset.size as f64 / (1024.0 * 1024.0);
                        ui.label(
                            RichText::new(format!("{} · {size:.1} {}", asset.name, app.lang.tr("МБ", "MB")))
                                .size(11.5)
                                .color(theme.palette.text_secondary),
                        );
                    }
                });
                if let Some(path) = &app.updates.downloaded_path {
                    ui.add_space(4.0);
                    widgets::muted(
                        ui,
                        theme,
                        &format!(
                            "{} {path}",
                            app.lang.tr("Установщик открыт:", "Installer opened:")
                        ),
                    );
                }
                ui.add_space(4.0);
                if widgets::secondary_button(
                    ui,
                    theme,
                    app.lang.tr("Открыть страницу релиза", "Open release page"),
                )
                .clicked()
                {
                    actions.push(Action::OpenUrl(info.release_url.clone()));
                }
            } else {
                widgets::pill(
                    ui,
                    theme,
                    app.lang.tr("Установлена последняя версия", "You are up to date"),
                    theme.palette.text_secondary,
                );
            }
        } else {
            widgets::muted(
                ui,
                theme,
                app.lang.tr(
                    "Проверка идёт через GitHub Releases.",
                    "Checks run against GitHub Releases.",
                ),
            );
        }
        ui.add_space(12.0);
        widgets::divider(ui, theme);
        ui.add_space(10.0);
        ui.label(
            RichText::new(app.lang.tr("Канал", "Channel"))
                .size(12.5)
                .color(theme.palette.text),
        );
        ui.add_space(4.0);
        let options = [
            (UpdateChannel::Stable, app.lang.tr("Стабильный", "Stable")),
            (UpdateChannel::Beta, "Beta"),
        ];
        if let Some(channel) =
            widgets::segmented(ui, theme, "update-channel", &options, app.settings.channel)
        {
            actions.push(Action::PatchPreferences(PrefsPatch::Channel(channel)));
        }
        ui.add_space(8.0);
        let mut check = app.settings.check_updates;
        if widgets::toggle_row(
            ui,
            theme,
            app.lang.tr("Проверять при запуске", "Check on launch"),
            "",
            &mut check,
        ) {
            actions.push(Action::PatchPreferences(PrefsPatch::CheckUpdates(check)));
        }
        let mut auto = app.settings.auto_update;
        if widgets::toggle_row(
            ui,
            theme,
            app.lang.tr("Автообновление подписок", "Auto-update subscriptions"),
            "",
            &mut auto,
        ) {
            actions.push(Action::PatchPreferences(PrefsPatch::AutoUpdate(auto)));
        }
        if auto {
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(app.lang.tr("Каждые", "Every"))
                        .size(12.0)
                        .color(theme.palette.text_secondary),
                );
                let mut hours = app.settings.update_interval_hours as f64;
                let suffix = format!(" {}", app.lang.tr("ч", "h"));
                if ui
                    .add(
                        egui::Slider::new(&mut hours, 1.0..=48.0)
                            .integer()
                            .suffix(suffix),
                    )
                    .changed()
                {
                    actions.push(Action::PatchPreferences(PrefsPatch::UpdateInterval(
                        hours.round() as u32,
                    )));
                }
            });
        }
        ui.add_space(6.0);
        widgets::muted(
            ui,
            theme,
            &format!(
                "{} {}",
                app.lang.tr("Версия", "Version"),
                app.about.version
            ),
        );
    });
}

fn status_row(ui: &mut Ui, theme: &crate::theme::Theme, title: &str, value: &str, ok: bool) {
    ui.horizontal(|ui| {
        widgets::dot(
            ui,
            if ok {
                theme.palette.green
            } else {
                theme.palette.amber
            },
        );
        ui.label(
            RichText::new(title)
                .size(12.0)
                .color(theme.palette.text_secondary),
        );
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.label(
                RichText::new(value)
                    .size(12.0)
                    .color(if ok {
                        theme.palette.text
                    } else {
                        theme.palette.amber
                    }),
            );
        });
    });
}
