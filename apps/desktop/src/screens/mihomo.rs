//! Mihomo profiles: import a full YAML profile, connect and remove it.

use eframe::egui::{self, Align, Layout, RichText, Ui, Vec2};

use crate::model::{Action, AppView};
use crate::screens::{page_header_actions, scroll_page};
use crate::widgets::{self, Glyph};

pub fn show(ui: &mut Ui, app: &mut AppView, actions: &mut Vec<Action>) {
    let theme = app.theme.clone();
    let lang = app.lang;
    scroll_page(ui, "mihomo", |ui| {
        let subtitle = lang.count(
            app.mihomo.profiles.len(),
            ["профиль", "профиля", "профилей"],
            "profile",
            "profiles",
        );
        page_header_actions(
            ui,
            app,
            lang.tr("Профили Mihomo", "Mihomo profiles"),
            &subtitle,
            |ui| {
                if widgets::primary_white_button(
                    ui,
                    &theme,
                    lang.tr("Импорт из файла", "Import file"),
                )
                .clicked()
                {
                    actions.push(Action::ImportMihomoFile);
                }
                ui.add_space(8.0);
                if widgets::icon_button(ui, &theme, Glyph::Refresh, lang.tr("Обновить", "Refresh"))
                    .clicked()
                {
                    actions.push(Action::RefreshMihomo);
                }
            },
        );
        ui.add_space(16.0);

        if !app.mihomo.loaded {
            widgets::card(ui, &theme, |ui| {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(
                        RichText::new(
                            lang.tr("Загружаем профили Mihomo…", "Loading Mihomo profiles…"),
                        )
                        .size(12.5)
                        .color(theme.palette.text_secondary),
                    );
                });
            });
            return;
        }

        if let Some(error) = &app.mihomo.error {
            widgets::card(ui, &theme, |ui| {
                ui.label(RichText::new(error).size(12.5).color(theme.palette.red));
            });
            ui.add_space(12.0);
        }

        widgets::card(ui, &theme, |ui| {
            widgets::section_title(ui, &theme, lang.tr("Импорт по ссылке", "Import from URL"));
            ui.add_space(6.0);
            widgets::muted(
                ui,
                &theme,
                lang.tr(
                    "Подходит полный YAML-профиль Mihomo, а не ссылка подписки.",
                    "Use a full Mihomo YAML profile, not a subscription link.",
                ),
            );
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                let width = (ui.available_width() - 132.0).max(180.0);
                ui.add(
                    egui::TextEdit::singleline(&mut app.mihomo.url)
                        .hint_text("https://example.com/config.yaml")
                        .desired_width(width)
                        .margin(Vec2::new(12.0, 9.0)),
                );
                let ready = app.mihomo.url.trim().starts_with("http");
                if widgets::primary_button(
                    ui,
                    &theme,
                    lang.tr("Импортировать", "Import"),
                    ready && !app.mihomo.busy,
                )
                .clicked()
                {
                    actions.push(Action::ImportMihomoUrl(app.mihomo.url.trim().to_owned()));
                }
            });
        });
        ui.add_space(14.0);

        if app.mihomo.profiles.is_empty() {
            widgets::card(ui, &theme, |ui| {
                widgets::empty_state(
                    ui,
                    &theme,
                    lang.tr("Профилей Mihomo нет", "No Mihomo profiles"),
                    lang.tr(
                        "Импортируйте файл или ссылку, чтобы использовать ядро Mihomo.",
                        "Import a file or URL to use the Mihomo core.",
                    ),
                );
            });
            return;
        }

        for profile in &app.mihomo.profiles {
            widgets::card(ui, &theme, |ui| {
                ui.horizontal_top(|ui| {
                    let (rect, _) = ui.allocate_exact_size(Vec2::splat(40.0), egui::Sense::hover());
                    ui.painter().rect_filled(
                        rect,
                        egui::CornerRadius::same(11),
                        theme.palette.control,
                    );
                    let center = rect.center();
                    ui.painter().circle_stroke(
                        center,
                        8.5,
                        egui::Stroke::new(1.4, theme.palette.text_secondary),
                    );
                    ui.painter().line_segment(
                        [center + Vec2::new(4.0, 6.0), center + Vec2::new(10.0, 12.0)],
                        egui::Stroke::new(1.4, theme.palette.text_secondary),
                    );
                    ui.add_space(12.0);
                    let mut column = ui.new_child(
                        egui::UiBuilder::new()
                            .max_rect(egui::Rect::from_min_size(
                                ui.cursor().min,
                                Vec2::new(ui.available_width(), 40.0),
                            ))
                            .layout(Layout::top_down(Align::Min)),
                    );
                    column.label(
                        RichText::new(&profile.name)
                            .size(15.0)
                            .color(theme.palette.text)
                            .family(crate::theme::display_family()),
                    );
                    column.add_space(3.0);
                    column.horizontal(|ui| {
                        ui.label(
                            RichText::new(&profile.kind)
                                .size(11.5)
                                .color(theme.palette.text_secondary),
                        );
                        ui.label(
                            RichText::new(format!(
                                "· {} {}",
                                lang.tr("ревизия", "revision"),
                                profile.revision
                            ))
                            .size(11.5)
                            .color(theme.palette.text_secondary),
                        );
                        if profile.issues > 0 {
                            ui.label(
                                RichText::new(format!(
                                    "· {} {}",
                                    profile.issues,
                                    lang.tr("замечаний", "issues")
                                ))
                                .size(11.5)
                                .color(theme.palette.amber),
                            );
                        }
                    });
                });
                ui.add_space(12.0);
                widgets::divider(ui, &theme);
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    if profile.active {
                        widgets::pill(
                            ui,
                            &theme,
                            lang.tr("Подключён", "Connected"),
                            theme.palette.green,
                        );
                    } else if widgets::secondary_button(
                        ui,
                        &theme,
                        lang.tr("Подключить", "Connect"),
                    )
                    .clicked()
                    {
                        actions.push(Action::ConnectMihomo(profile.id.clone()));
                    }
                    if !app.mihomo.preferred_core.eq_ignore_ascii_case("mihomo") {
                        widgets::chip(ui, &theme, "Mihomo");
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if widgets::ghost_icon_button(
                            ui,
                            &theme,
                            Glyph::Trash,
                            lang.tr("Удалить профиль", "Remove profile"),
                        )
                        .clicked()
                        {
                            actions.push(Action::RemoveMihomo(profile.id.clone()));
                        }
                    });
                });
            });
            ui.add_space(12.0);
        }

        let unresolved = app.mihomo.profiles.iter().any(|profile| !profile.validated);
        if unresolved {
            widgets::card(ui, &theme, |ui| {
                widgets::section_title(ui, &theme, "Mihomo TUN");
                ui.add_space(6.0);
                widgets::muted(
                    ui,
                    &theme,
                    lang.tr(
                        "Для TUN нужен системный помощник и подготовленное ядро Mihomo.",
                        "TUN needs the system helper and a prepared Mihomo core.",
                    ),
                );
                ui.add_space(10.0);
                if widgets::secondary_button(
                    ui,
                    &theme,
                    lang.tr("Подготовить Mihomo TUN", "Prepare Mihomo TUN"),
                )
                .clicked()
                {
                    actions.push(Action::PrepareMihomoTun);
                }
            });
        }
    });
}
