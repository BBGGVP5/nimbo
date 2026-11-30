//! Routing: built-in and custom profiles plus the ad-blocking switch.

use eframe::egui::{self, Align, Color32, CornerRadius, Layout, RichText, Stroke, Ui, Vec2};

use crate::model::{Action, AppView, RoutingRow, Screen};
use crate::screens::{page_header_actions, scroll_page};
use crate::widgets::{self, Glyph};

pub fn show(ui: &mut Ui, app: &mut AppView, actions: &mut Vec<Action>) {
    let theme = app.theme.clone();
    let lang = app.lang;
    scroll_page(ui, "routing", |ui| {
        let subtitle = format!(
            "{} {}",
            app.routing.len(),
            lang.tr("профилей", "profiles")
        );
        page_header_actions(ui, app, lang.tr("Маршрутизация", "Routing"), &subtitle, |ui| {
            if widgets::primary_icon_button(
                ui,
                &theme,
                Glyph::Plus,
                lang.tr("Новый модуль", "New module"),
            )
            .clicked()
            {
                actions.push(Action::NewModule);
            }
            ui.add_space(8.0);
            if widgets::icon_button(ui, &theme, Glyph::Refresh, lang.tr("Обновить", "Refresh"))
                .clicked()
            {
                actions.push(Action::RefreshRouting);
            }
            ui.add_space(8.0);
            if widgets::secondary_button(ui, &theme, lang.tr("Модули", "Modules")).clicked() {
                actions.push(Action::Navigate(Screen::Modules));
            }
        });
        ui.add_space(16.0);

        ad_block_card(ui, app, actions);
        ui.add_space(14.0);

        if app.routing.is_empty() {
            widgets::card(ui, &theme, |ui| {
                widgets::empty_state(
                    ui,
                    &theme,
                    lang.tr("Профилей нет", "No profiles"),
                    lang.tr(
                        "Базовые профили появятся после запуска ядра.",
                        "Base profiles appear after the core starts.",
                    ),
                );
            });
            return;
        }

        let profiles = app.routing.clone();
        let gap = 14.0;
        let width = (ui.available_width() - gap) / 2.0;
        for pair in profiles.chunks(2) {
            ui.horizontal_top(|ui| {
                for profile in pair {
                    ui.allocate_ui_with_layout(
                        Vec2::new(width, 0.0),
                        Layout::top_down(Align::Min),
                        |ui| profile_card(ui, app, actions, profile),
                    );
                    if pair.len() == 2 {
                        ui.add_space(gap);
                    }
                }
            });
            ui.add_space(gap);
        }
    });
}

fn ad_block_card(ui: &mut Ui, app: &AppView, actions: &mut Vec<Action>) {
    let theme = &app.theme;
    let lang = app.lang;
    widgets::card(ui, theme, |ui| {
        ui.horizontal(|ui| {
            let (rect, _) = ui.allocate_exact_size(Vec2::splat(44.0), egui::Sense::hover());
            ui.painter()
                .rect_filled(rect, CornerRadius::same(12), theme.palette.control);
            paint_shield(ui.painter(), rect.center(), theme.palette.text_secondary);
            ui.add_space(12.0);
            let mut child = ui.new_child(
                egui::UiBuilder::new()
                    .max_rect(egui::Rect::from_min_size(
                        ui.cursor().min,
                        Vec2::new(ui.available_width(), 44.0),
                    ))
                    .layout(Layout::left_to_right(Align::Center)),
            );
            child.vertical(|ui| {
                ui.label(
                    RichText::new(lang.tr("Блокировка рекламы", "Ad blocking"))
                        .size(17.0)
                        .color(theme.palette.text)
                        .family(crate::theme::display_family()),
                );
                ui.add_space(2.0);
                ui.label(
                    RichText::new(lang.tr(
                        "Рекламные домены · не вся реклама",
                        "Ad domains · not every advert",
                    ))
                    .size(12.0)
                    .color(theme.palette.text_secondary),
                );
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let mut value = app.settings.ad_blocking;
                if widgets::switch(ui, theme, &mut value) {
                    actions.push(Action::ToggleAdBlocking(value));
                }
            });
        });
        ui.add_space(12.0);
        ui.horizontal(|ui| {
            ui.add_space(56.0);
            let mut value = app.settings.ad_blocking;
            ui.label(
                RichText::new(if value {
                    lang.tr(
                        "Включена для следующего подключения",
                        "Enabled for the next connection",
                    )
                } else {
                    lang.tr(
                        "Выключена для следующего подключения",
                        "Disabled for the next connection",
                    )
                })
                .size(12.0)
                .color(theme.palette.text_secondary),
            );
            if widgets::secondary_button(ui, theme, lang.tr("Подробнее", "Details")).clicked() {
                value = !value;
                actions.push(Action::ToggleAdBlocking(value));
            }
        });
    });
}

fn profile_card(ui: &mut Ui, app: &AppView, actions: &mut Vec<Action>, profile: &RoutingRow) {
    let theme = &app.theme;
    let lang = app.lang;
    egui::Frame::new()
        .fill(theme.palette.surface_strong)
        .stroke(Stroke::new(
            if profile.active { 1.5 } else { 1.0 },
            if profile.active {
                theme.palette.accent.gamma_multiply(0.75)
            } else {
                theme.palette.border
            },
        ))
        .corner_radius(CornerRadius::same(18))
        .inner_margin(egui::Margin::same(18))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(&profile.name)
                                .size(19.0)
                                .color(theme.palette.text)
                                .family(crate::theme::display_family()),
                        );
                        ui.add_space(4.0);
                        widgets::chip(
                            ui,
                            theme,
                            if profile.builtin {
                                lang.tr("Встроенный", "Built-in")
                            } else {
                                lang.tr("Свой", "Custom")
                            },
                        );
                    });
                    ui.add_space(3.0);
                    ui.label(
                        RichText::new(if profile.description.is_empty() {
                            lang.tr("Без описания", "No description")
                        } else {
                            profile.description.as_str()
                        })
                        .size(12.5)
                        .color(theme.palette.text_secondary),
                    );
                });
            });
            ui.add_space(12.0);
            ui.horizontal_wrapped(|ui| {
                widgets::chip(
                    ui,
                    theme,
                    &lang.count(
                        profile.rules as usize,
                        ["правило", "правила", "правил"],
                        "rule",
                        "rules",
                    ),
                );
                if !profile.action.is_empty() {
                    widgets::chip(ui, theme, &profile.action);
                }
                if !profile.strategy.is_empty() {
                    widgets::chip(ui, theme, &profile.strategy);
                }
            });
            ui.add_space(18.0);
            widgets::divider(ui, theme);
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                if profile.active {
                    widgets::pill(
                        ui,
                        theme,
                        lang.tr("Активен", "Active"),
                        theme.palette.text_secondary,
                    );
                } else if widgets::secondary_button(
                    ui,
                    theme,
                    lang.tr("Активировать", "Activate"),
                )
                .clicked()
                {
                    actions.push(Action::ActivateRouting(profile.id.clone()));
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if widgets::ghost_icon_button(
                        ui,
                        theme,
                        Glyph::Trash,
                        lang.tr("Удалить", "Delete"),
                    )
                    .clicked()
                    {
                        actions.push(Action::DeleteRouting(profile.id.clone()));
                    }
                    ui.add_space(4.0);
                    if widgets::ghost_icon_button(
                        ui,
                        theme,
                        Glyph::Pencil,
                        lang.tr("Модули", "Modules"),
                    )
                    .clicked()
                    {
                        actions.push(Action::Navigate(Screen::Modules));
                    }
                    ui.add_space(4.0);
                    if widgets::ghost_icon_button(
                        ui,
                        theme,
                        Glyph::Copy,
                        lang.tr("Скопировать ID", "Copy id"),
                    )
                    .clicked()
                    {
                        actions.push(Action::Copy(profile.id.clone()));
                    }
                });
            });
        });
}

fn paint_shield(painter: &egui::Painter, center: egui::Pos2, color: Color32) {
    let stroke = Stroke::new(1.6, color);
    painter.add(egui::Shape::closed_line(
        vec![
            center + Vec2::new(0.0, -8.0),
            center + Vec2::new(7.0, -5.0),
            center + Vec2::new(6.0, 2.0),
            center + Vec2::new(0.0, 8.0),
            center + Vec2::new(-6.0, 2.0),
            center + Vec2::new(-7.0, -5.0),
        ],
        stroke,
    ));
    painter.circle_filled(center + Vec2::new(0.0, -1.0), 1.6, color);
    painter.line_segment(
        [
            center + Vec2::new(0.0, 0.0),
            center + Vec2::new(0.0, 4.0),
        ],
        stroke,
    );
}
