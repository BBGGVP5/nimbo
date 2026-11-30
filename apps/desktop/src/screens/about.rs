//! About: version, device identity and the project news feed.

use eframe::egui::{self, Align, Color32, Layout, RichText, Sense, Stroke, Ui, Vec2};

use nimbo_desktop_core::news::NewsOrigin;

use crate::format;
use crate::model::{Action, AppView, Busy};
use crate::screens::{page_header, scroll_page};
use crate::theme::display_family;
use crate::widgets;

const REPO_URL: &str = "https://github.com/BBGGVP5/nimbo";
const RELEASES_URL: &str = "https://github.com/BBGGVP5/nimbo/releases";

pub fn show(ui: &mut Ui, app: &mut AppView, actions: &mut Vec<Action>) {
    let lang = app.lang;
    scroll_page(ui, "about", |ui| {
        page_header(
            ui,
            app,
            lang.tr("О программе", "About"),
            lang.tr("Версия, устройство и новости проекта", "Version, device and project news"),
        );
        ui.add_space(14.0);

        hero(ui, app, actions);

        ui.add_space(14.0);
        let width = ui.available_width();
        ui.horizontal_top(|ui| {
            let left = (width * 0.46).min(width - 280.0).max(260.0);
            let right = (width - left - 14.0).max(240.0);
            ui.allocate_ui_with_layout(
                Vec2::new(left, 0.0),
                Layout::top_down(Align::Min),
                |ui| device_card(ui, app, actions),
            );
            ui.add_space(14.0);
            ui.allocate_ui_with_layout(
                Vec2::new(right, 0.0),
                Layout::top_down(Align::Min),
                |ui| links_card(ui, app, actions),
            );
        });

        ui.add_space(16.0);
        news_section(ui, app, actions);
        ui.add_space(12.0);
    });
}

fn hero(ui: &mut Ui, app: &AppView, actions: &mut Vec<Action>) {
    let theme = &app.theme;
    widgets::card(ui, theme, |ui| {
        ui.horizontal(|ui| {
            logo(ui, theme);
            ui.add_space(12.0);
            ui.vertical(|ui| {
                ui.label(
                    RichText::new("Nimbo")
                        .size(28.0)
                        .color(theme.palette.text)
                        .family(display_family()),
                );
                ui.label(
                    RichText::new(app.lang.tr(
                        "Клиент для защищённого соединения",
                        "A client for a protected connection",
                    ))
                    .size(12.5)
                    .color(theme.palette.text_secondary),
                );
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    widgets::pill(ui, theme, &format!("v{}", app.about.version), theme.palette.accent);
                    widgets::pill(
                        ui,
                        theme,
                        &format!("build {}", app.about.build),
                        theme.palette.text_secondary,
                    );
                    widgets::pill(ui, theme, "Rust · egui", theme.palette.accent_ice);
                });
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if widgets::secondary_button(
                    ui,
                    theme,
                    app.lang.tr("Релизы", "Releases"),
                )
                .clicked()
                {
                    actions.push(Action::OpenUrl(RELEASES_URL.into()));
                }
            });
        });
    });
}

fn logo(ui: &mut Ui, theme: &crate::theme::Theme) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(64.0), Sense::hover());
    let painter = ui.painter();
    painter.circle_filled(
        rect.center(),
        30.0,
        theme.palette.accent.gamma_multiply(0.16),
    );
    painter.circle_stroke(
        rect.center(),
        30.0,
        Stroke::new(1.0, theme.palette.accent.gamma_multiply(0.5)),
    );
    let center = rect.center();
    for (angle, radius, color) in [
        (0.0_f32, 16.0_f32, theme.palette.accent),
        (2.09, 16.0, theme.palette.accent_ice),
        (4.19, 16.0, theme.palette.green),
    ] {
        let offset = Vec2::angled(angle) * radius;
        painter.circle_filled(center + offset, 8.0, color.gamma_multiply(0.85));
    }
    painter.circle_filled(center, 7.0, theme.palette.surface_strong);
}

fn device_card(ui: &mut Ui, app: &AppView, actions: &mut Vec<Action>) {
    let theme = &app.theme;
    widgets::card(ui, theme, |ui| {
        widgets::section_title(ui, theme, app.lang.tr("Устройство", "Device"));
        ui.add_space(8.0);
        let short_id = if app.about.device_id.is_empty() {
            "—".to_owned()
        } else {
            format::shorten(&app.about.device_id, 24)
        };
        info_row(
            ui,
            theme,
            app.lang,
            app.lang.tr("ID устройства", "Device ID"),
            &short_id,
            Some(app.about.device_id.clone()),
            actions,
        );
        info_row(
            ui,
            theme,
            app.lang,
            app.lang.tr("Компьютер", "Hostname"),
            if app.about.hostname.is_empty() {
                "—"
            } else {
                &app.about.hostname
            },
            None,
            actions,
        );
        info_row(
            ui,
            theme,
            app.lang,
            "OS",
            if app.about.os.is_empty() {
                "—"
            } else {
                &app.about.os
            },
            None,
            actions,
        );
        ui.add_space(8.0);
        widgets::section_title(ui, theme, "User-Agent");
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.add(
                egui::Label::new(
                    RichText::new(if app.about.user_agent.is_empty() {
                        "—"
                    } else {
                        &app.about.user_agent
                    })
                    .size(10.5)
                    .monospace()
                    .color(theme.palette.text_secondary),
                )
                .truncate(),
            );
            if widgets::secondary_button(ui, theme, app.lang.tr("Копировать", "Copy")).clicked() {
                actions.push(Action::Copy(app.about.user_agent.clone()));
            }
        });
    });
}

fn info_row(
    ui: &mut Ui,
    theme: &crate::theme::Theme,
    lang: crate::i18n::Lang,
    title: &str,
    value: &str,
    copy: Option<String>,
    actions: &mut Vec<Action>,
) {
    ui.horizontal(|ui| {
            ui.label(
                RichText::new(title)
                    .size(12.0)
                    .color(theme.palette.text_secondary),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if let Some(copy) = copy {
                    if widgets::secondary_button(ui, theme, lang.tr("Копировать", "Copy")).clicked()
                    {
                        actions.push(Action::Copy(copy));
                    }
                }
                ui.add(
                    egui::Label::new(
                        RichText::new(value)
                            .size(12.0)
                            .color(theme.palette.text),
                    )
                    .truncate(),
                );
            });
    });
}

fn links_card(ui: &mut Ui, app: &AppView, actions: &mut Vec<Action>) {
    let theme = &app.theme;
    widgets::card(ui, theme, |ui| {
        widgets::section_title(ui, theme, app.lang.tr("Ссылки", "Links"));
        ui.add_space(6.0);
        link_row(ui, theme, "GitHub", REPO_URL, actions);
        link_row(ui, theme, app.lang.tr("Релизы", "Releases"), RELEASES_URL, actions);
        link_row(
            ui,
            theme,
            app.lang.tr("Журналы", "Logs"),
            "nimbo://logs",
            actions,
        );
        ui.add_space(6.0);
        widgets::muted(
            ui,
            theme,
            app.lang.tr(
                "Nimbo не собирает телеметрию. Настройки хранятся локально.",
                "Nimbo collects no telemetry. Settings are stored locally.",
            ),
        );
    });
}

fn link_row(
    ui: &mut Ui,
    theme: &crate::theme::Theme,
    label: &str,
    url: &str,
    actions: &mut Vec<Action>,
) {
    let response = ui.add(
        egui::Label::new(
            RichText::new(format!("↗  {label}"))
                .size(12.5)
                .color(theme.palette.accent_ice),
        )
        .sense(Sense::click()),
    );
    if response.clicked() {
        actions.push(Action::OpenUrl(url.to_owned()));
    }
    if response.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
}

fn news_section(ui: &mut Ui, app: &AppView, actions: &mut Vec<Action>) {
    let theme = &app.theme;
    ui.horizontal(|ui| {
        widgets::heading(ui, theme, app.lang.tr("НОВОСТИ ПРОЕКТА", "PROJECT NEWS"));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if widgets::secondary_button(
                ui,
                theme,
                if app.busy == Some(Busy::News) {
                    app.lang.tr("Обновляем…", "Refreshing…")
                } else {
                    app.lang.tr("Обновить", "Refresh")
                },
            )
            .clicked()
            {
                actions.push(Action::RefreshNews);
            }
            origin_badge(ui, app);
        });
    });
    ui.add_space(8.0);

    if app.about.loading && app.about.news.is_empty() {
        widgets::card(ui, theme, |ui| {
            ui.horizontal(|ui| {
                ui.spinner();
                widgets::muted(ui, theme, app.lang.tr("Загружаем новости…", "Loading news…"));
            });
        });
        return;
    }

    if app.about.news.is_empty() {
        widgets::card(ui, theme, |ui| {
            widgets::empty_state(
                ui,
                theme,
                app.lang.tr("Новости недоступны", "News unavailable"),
                &app.about.error.clone().unwrap_or_else(|| {
                    app.lang
                        .tr("Проверьте соединение и повторите.", "Check the connection and retry.")
                        .to_owned()
                }),
            );
            ui.vertical_centered(|ui| {
                if widgets::primary_button(
                    ui,
                    theme,
                    app.lang.tr("Повторить", "Retry"),
                    true,
                )
                .clicked()
                {
                    actions.push(Action::RefreshNews);
                }
            });
        });
        return;
    }

    for item in &app.about.news {
        ui.push_id(item.id, |ui| news_card(ui, app, actions, item));
        ui.add_space(9.0);
    }
}

fn origin_badge(ui: &mut Ui, app: &AppView) {
    let (label, color) = match app.about.origin {
        NewsOrigin::Network => (
            app.lang.tr("Обновлено", "Fresh"),
            app.theme.palette.green,
        ),
        NewsOrigin::Cache => (
            app.lang.tr("Из кэша", "From cache"),
            app.theme.palette.amber,
        ),
        NewsOrigin::Fallback => (
            app.lang.tr("Встроенный список", "Bundled"),
            app.theme.palette.amber,
        ),
        NewsOrigin::None => (
            app.lang.tr("Нет данных", "No data"),
            app.theme.palette.text_secondary,
        ),
    };
    widgets::pill(ui, &app.theme, label, color);
}

fn news_card(ui: &mut Ui, app: &AppView, actions: &mut Vec<Action>, item: &crate::model::NewsRow) {
    let theme = &app.theme;
    widgets::card(ui, theme, |ui| {
        ui.horizontal(|ui| {
            widgets::pill(ui, theme, &item.tag, theme.palette.accent);
            if item.prerelease {
                widgets::pill(
                    ui,
                    theme,
                    app.lang.tr("бета", "beta"),
                    theme.palette.amber,
                );
            }
            ui.label(
                RichText::new(&item.date)
                    .size(11.0)
                    .color(theme.palette.text_secondary),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if widgets::secondary_button(
                    ui,
                    theme,
                    app.lang.tr("Открыть", "Open"),
                )
                .clicked()
                {
                    actions.push(Action::OpenUrl(item.url.clone()));
                }
            });
        });
        ui.add_space(6.0);
        ui.label(
            RichText::new(&item.title)
                .size(15.0)
                .strong()
                .color(theme.palette.text),
        );
        if !item.summary.is_empty() {
            ui.add_space(3.0);
            ui.add(
                egui::Label::new(
                    RichText::new(&item.summary)
                        .size(12.5)
                        .color(theme.palette.text_secondary),
                )
                .wrap(),
            );
        }
    });
    let _ = Color32::WHITE;
}
