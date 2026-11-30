//! Routing modules: rule snippets layered on top of the active profile.

use eframe::egui::{self, Align, Color32, CornerRadius, Layout, RichText, Stroke, TextEdit, Ui, Vec2};

use crate::model::{Action, AppView, ModuleRow, Screen};
use crate::screens::{page_header_actions, scroll_page};
use crate::widgets::{self, Glyph};

pub fn show(ui: &mut Ui, app: &mut AppView, actions: &mut Vec<Action>) {
    let theme = app.theme.clone();
    let lang = app.lang;
    scroll_page(ui, "modules", |ui| {
        let rules: usize = app.modules.iter().map(|row| row.rules).sum();
        page_header_actions(
            ui,
            app,
            lang.tr("Модули маршрутизации", "Routing modules"),
            lang.tr(
                "Свои правила поверх активного профиля — без изменения его настроек.",
                "Your rules on top of the active profile — without changing it.",
            ),
            |ui| {
                if widgets::primary_white_button(ui, &theme, lang.tr("Новый модуль", "New module"))
                    .clicked()
                {
                    actions.push(Action::NewModule);
                }
                ui.add_space(8.0);
                if widgets::secondary_button(ui, &theme, lang.tr("Маршрутизация", "Routing"))
                    .clicked()
                {
                    actions.push(Action::Navigate(Screen::Routing));
                }
            },
        );
        ui.add_space(18.0);

        let width = ui.available_width();
        let gap = 14.0;
        let column = ((width - gap * 2.0) / 3.0).max(180.0);
        ui.horizontal_top(|ui| {
            for (label, value) in [
                (lang.tr("Модули", "Modules"), app.modules.len().to_string()),
                (
                    lang.tr("Включены", "Enabled"),
                    app.modules.iter().filter(|row| row.enabled).count().to_string(),
                ),
                (lang.tr("Правил", "Rules"), rules.to_string()),
            ] {
                ui.allocate_ui_with_layout(
                    Vec2::new(column, 0.0),
                    Layout::top_down(Align::Min),
                    |ui| widgets::stat_card(ui, &theme, label, &value),
                );
                ui.add_space(gap);
            }
        });

        ui.add_space(16.0);
        if let Some(draft) = app.module_draft.as_mut() {
            editor_card(ui, &theme, draft, lang, actions);
            ui.add_space(14.0);
        }

        if app.modules.is_empty() {
            widgets::card(ui, &theme, |ui| {
                ui.add_space(26.0);
                ui.vertical_centered(|ui| {
                    let (rect, _) = ui.allocate_exact_size(
                        Vec2::splat(46.0),
                        egui::Sense::hover(),
                    );
                    ui.painter().rect_filled(
                        rect,
                        egui::CornerRadius::same(13),
                        theme.palette.control,
                    );
                    ui.painter().rect_stroke(
                        rect,
                        egui::CornerRadius::same(13),
                        egui::Stroke::new(1.0, theme.palette.border),
                        egui::StrokeKind::Inside,
                    );
                    let center = rect.center();
                    ui.painter().line_segment(
                        [
                            center - Vec2::new(7.0, 3.0),
                            center - Vec2::new(1.0, 3.0),
                        ],
                        egui::Stroke::new(1.4, theme.palette.text_secondary),
                    );
                    ui.painter().line_segment(
                        [
                            center + Vec2::new(1.0, 3.0),
                            center + Vec2::new(7.0, 3.0),
                        ],
                        egui::Stroke::new(1.4, theme.palette.text_secondary),
                    );
                    ui.add_space(14.0);
                    ui.label(
                        RichText::new(lang.tr("Модулей пока нет", "No modules yet"))
                            .size(16.0)
                            .color(theme.palette.text)
                            .family(crate::theme::display_family()),
                    );
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new(lang.tr(
                            "Добавьте готовый список правил или создайте свой.",
                            "Add a ready-made rule list or write your own.",
                        ))
                        .size(12.5)
                        .color(theme.palette.text_secondary),
                    );
                    ui.add_space(16.0);
                    if widgets::secondary_button(
                        ui,
                        &theme,
                        lang.tr("Новый модуль", "New module"),
                    )
                    .clicked()
                    {
                        actions.push(Action::NewModule);
                    }
                });
                ui.add_space(26.0);
            });
            return;
        }

        let modules = app.modules.clone();
        widgets::card(ui, &theme, |ui| {
            ui.horizontal(|ui| {
                widgets::section_title(ui, &theme, lang.tr("Подключённые модули", "Enabled modules"));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    widgets::muted(
                        ui,
                        &theme,
                        &format!("{} {}", app.modules.len(), lang.tr("всего", "total")),
                    );
                });
            });
            ui.add_space(4.0);
            for (index, module) in modules.iter().enumerate() {
                if index > 0 {
                    widgets::divider(ui, &theme);
                }
                module_row(ui, app, actions, module);
            }
        });
        ui.add_space(12.0);
    });
}

fn editor_card(
    ui: &mut Ui,
    theme: &crate::theme::Theme,
    draft: &mut crate::model::ModuleDraft,
    lang: crate::i18n::Lang,
    actions: &mut Vec<Action>,
) {
    widgets::card(ui, theme, |ui| {
        ui.horizontal(|ui| {
            widgets::section_title(
                ui,
                theme,
                if draft.id.is_empty() {
                    lang.tr("НОВЫЙ МОДУЛЬ", "NEW MODULE")
                } else {
                    lang.tr("РЕДАКТОР МОДУЛЯ", "MODULE EDITOR")
                },
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if widgets::ghost_icon_button(ui, theme, Glyph::Close, lang.tr("Закрыть", "Close"))
                    .clicked()
                {
                    actions.push(Action::CloseModuleEditor);
                }
            });
        });
        ui.add_space(8.0);
        ui.add(
            TextEdit::singleline(&mut draft.name)
                .hint_text(lang.tr("Название модуля", "Module name"))
                .desired_width(ui.available_width())
                .margin(Vec2::new(10.0, 8.0)),
        );
        ui.add_space(8.0);
        egui::Frame::new()
            .fill(theme.palette.control.gamma_multiply(0.7))
            .stroke(Stroke::new(1.0, theme.palette.border))
            .corner_radius(CornerRadius::same(12))
            .inner_margin(egui::Margin::same(10))
            .show(ui, |ui| {
                ui.add(
                    TextEdit::multiline(&mut draft.text)
                        .hint_text(lang.tr(
                            "domain:example.com\nip-cidr:10.0.0.0/8,block",
                            "domain:example.com\nip-cidr:10.0.0.0/8,block",
                        ))
                        .code_editor()
                        .desired_width(ui.available_width())
                        .desired_rows(9),
                );
            });
        ui.add_space(10.0);
        ui.horizontal(|ui| {
            if widgets::primary_button(ui, theme, lang.tr("Сохранить", "Save"), true).clicked() {
                actions.push(Action::SaveModule(draft.clone()));
            }
            ui.add_space(6.0);
            if widgets::secondary_button(ui, theme, lang.tr("Отмена", "Cancel")).clicked() {
                actions.push(Action::CloseModuleEditor);
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                widgets::muted(
                    ui,
                    theme,
                    &lang.count(
                        draft.text.lines().filter(|line| !line.trim().is_empty()).count(),
                        ["правило", "правила", "правил"],
                        "rule",
                        "rules",
                    ),
                );
            });
        });
    });
}

fn module_row(ui: &mut Ui, app: &AppView, actions: &mut Vec<Action>, module: &ModuleRow) {
    let theme = &app.theme;
    let lang = app.lang;
    ui.add_space(10.0);
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(Vec2::splat(36.0), egui::Sense::hover());
        ui.painter().rect_filled(
            rect,
            CornerRadius::same(10),
            if module.enabled {
                theme.palette.accent.gamma_multiply(0.18)
            } else {
                theme.palette.control
            },
        );
        paint_module_icon(
            ui.painter(),
            rect.center(),
            if module.enabled {
                theme.palette.accent
            } else {
                theme.palette.text_secondary
            },
        );
        ui.add_space(10.0);
        ui.vertical(|ui| {
            ui.label(
                RichText::new(&module.name)
                    .size(14.5)
                    .color(theme.palette.text),
            );
            let preview = module
                .text
                .lines()
                .find(|line| !line.trim().is_empty())
                .map(|line| crate::format::shorten(line, 52))
                .unwrap_or_else(|| lang.tr("Пустой модуль", "Empty module").to_owned());
            ui.label(
                RichText::new(preview)
                    .size(11.5)
                    .color(theme.palette.text_secondary),
            );
        });
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let mut enabled = module.enabled;
            if widgets::switch(ui, theme, &mut enabled) {
                actions.push(Action::ToggleModule(module.id.clone()));
            }
            ui.add_space(8.0);
            if widgets::ghost_icon_button(ui, theme, Glyph::Trash, lang.tr("Удалить", "Delete"))
                .clicked()
            {
                actions.push(Action::DeleteModule(module.id.clone()));
            }
            ui.add_space(2.0);
            if widgets::ghost_icon_button(ui, theme, Glyph::Pencil, lang.tr("Изменить", "Edit"))
                .clicked()
            {
                actions.push(Action::EditModule(module.id.clone()));
            }
            ui.add_space(10.0);
            widgets::chip(
                ui,
                theme,
                &lang.count(
                    module.rules,
                    ["правило", "правила", "правил"],
                    "rule",
                    "rules",
                ),
            );
        });
    });
    ui.add_space(10.0);
}

fn paint_module_icon(painter: &egui::Painter, center: egui::Pos2, color: Color32) {
    let stroke = Stroke::new(1.5, color);
    for (dx, dy) in [(-4.5_f32, -4.5_f32), (2.0, -4.5), (-4.5, 2.0), (2.0, 2.0)] {
        painter.rect_stroke(
            egui::Rect::from_min_size(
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
