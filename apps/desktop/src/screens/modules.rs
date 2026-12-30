//! Routing modules: rule snippets layered on top of the active profile.
//!
//! Mirrors React `pages/RoutingModules.tsx` (`.secondary-page`, Signal style):
//! header, three metrics, then a two-column grid of `.module-card`s or the
//! empty `.secondary-state`.

use eframe::egui::{self, CornerRadius, Pos2, Rect, RichText, Sense, Stroke, TextEdit, Ui, Vec2};

use crate::model::{Action, AppView, ModuleRow, Screen};
use crate::screens::routing::{
    box_paint, draw, galley, metrics, primary_btn, secondary_btn, secondary_header, state_panel,
};
use crate::screens::scroll_page;
use crate::theme::{self, Theme};

pub fn show(ui: &mut Ui, app: &mut AppView, actions: &mut Vec<Action>) {
    let theme = app.theme.clone();
    let lang = app.lang;
    scroll_page(ui, "modules", |ui| {
        ui.spacing_mut().item_spacing = Vec2::ZERO;
        let origin = ui.cursor().min;
        let width = ui.available_width();
        let title = lang.tr("Модули и плагины", "Modules and plugins");
        let new_label = lang.tr("Новый модуль", "New module");

        let (header_h, clicked) = secondary_header(
            ui,
            &theme,
            lang,
            Rect::from_min_size(origin, Vec2::new(width, 0.0)),
            title,
            lang.tr(
                "Добавьте правила маршрутизации или настройте проверки для Zapret.",
                "Add routing rules or customize service checks for Zapret.",
            ),
            &[
                secondary_btn(&theme, lang.tr("Маршрутизация", "Routing")),
                primary_btn(&theme, new_label),
            ],
        );
        match clicked {
            Some(0) => actions.push(Action::Navigate(Screen::Routing)),
            Some(_) => actions.push(Action::NewModule),
            None => {}
        }

        let rules: usize = app.modules.iter().map(|row| row.rules).sum();
        let metrics_top = origin.y + header_h + 24.0;
        let metrics_h = metrics(
            ui,
            &theme,
            Pos2::new(origin.x, metrics_top),
            width,
            [
                (lang.tr("Модули маршрутизации", "Routing modules"), app.modules.len().to_string()),
                (
                    lang.tr("Включены", "Enabled"),
                    app.modules
                        .iter()
                        .filter(|row| row.enabled)
                        .count()
                        .to_string(),
                ),
                (lang.tr("правил", "rules"), rules.to_string()),
            ],
        );
        let mut top = metrics_top + metrics_h + 24.0;
        ui.allocate_rect(
            Rect::from_min_max(origin, Pos2::new(origin.x + width, top)),
            Sense::hover(),
        );

        super::checks::plugins(ui, app, actions);
        ui.add_space(16.);
        top = ui.cursor().min.y;
        if let Some(draft) = app.module_draft.as_mut() {
            editor_card(ui, &theme, draft, lang, actions);
            ui.add_space(24.0);
            top = ui.cursor().min.y;
        }

        let bottom = if app.modules.is_empty() {
            let rect = Rect::from_min_size(Pos2::new(origin.x, top), Vec2::new(width, 224.0));
            if state_panel(
                ui,
                &theme,
                rect,
                lang.tr("Модулей пока нет", "No modules yet"),
                lang.tr(
                    "Добавьте готовый список правил или создайте свой.",
                    "Add an existing rule list or create your own.",
                ),
                Some(new_label),
            ) {
                actions.push(Action::NewModule);
            }
            rect.bottom()
        } else {
            // `.module-list`: two columns (>= 768 px) or 1 column below.
            let cols = if ui.ctx().content_rect().width() < 768.0 {
                1usize
            } else {
                2usize
            };
            let column = if cols == 1 {
                width
            } else {
                (width - 16.0) / 2.0
            };
            let mut bottom = top;
            let mut row_top = top;
            for pair in app.modules.chunks(cols) {
                let mut row_h: f32 = 0.0;
                for (col, module) in pair.iter().enumerate() {
                    let at = Pos2::new(origin.x + col as f32 * (column + 16.0), row_top);
                    row_h = row_h.max(module_card(ui, &theme, lang, actions, module, at, column));
                }
                bottom = row_top + row_h;
                row_top = bottom + 16.0;
            }
            bottom
        };
        ui.allocate_rect(
            Rect::from_min_max(
                Pos2::new(origin.x, top),
                Pos2::new(origin.x + width, bottom + 24.0),
            ),
            Sense::hover(),
        );
    });
}

/// `.module-card` (`.universal-surface`, padding 24, column gap 20): name,
/// "N правил · Включён" note and the Edit / Enable / Delete buttons.
fn module_card(
    ui: &Ui,
    theme: &Theme,
    lang: crate::i18n::Lang,
    actions: &mut Vec<Action>,
    module: &ModuleRow,
    at: Pos2,
    width: f32,
) -> f32 {
    let p = &theme.palette;
    let x = at.x + 25.0;
    let inner = width - 50.0;
    let name = galley(
        ui,
        &module.name,
        theme::display(16.0, 600),
        p.text,
        -0.352,
        22.4,
        Some(inner),
    );
    let note = format!(
        "{} {} · {}",
        module.rules,
        lang.tr("правил", "rules"),
        if module.enabled {
            lang.tr("Включён", "Enabled")
        } else {
            lang.tr("Выключен", "Disabled")
        }
    );
    let note = galley(
        ui,
        &note,
        theme::sans(13.0, 400),
        p.text_secondary,
        0.0,
        21.45,
        Some(inner),
    );
    let toggle_label = if module.enabled {
        lang.tr("Выключить", "Disable")
    } else {
        lang.tr("Включить", "Enable")
    };
    let buttons = [
        secondary_btn(theme, lang.tr("Редактировать", "Edit")),
        // `aria-pressed="true"` paints the primary fill in the Signal style.
        if module.enabled {
            primary_btn(theme, toggle_label)
        } else {
            secondary_btn(theme, toggle_label)
        },
        secondary_btn(theme, lang.tr("Удалить", "Delete")),
    ];
    let mut bx = x;
    let mut btn_rows = 1usize;
    for button in &buttons {
        let w = button.width(ui);
        if bx + w > at.x + width - 25.0 && bx > x {
            bx = x;
            btn_rows += 1;
        }
        bx += w + 8.0;
    }
    let btn_area_h = 44.0 * btn_rows as f32 + 8.0 * (btn_rows - 1) as f32;
    let height = 1.0 + 24.0 + name.size().y + note.size().y + 20.0 + btn_area_h + 24.0 + 1.0;
    let rect = Rect::from_min_size(at, Vec2::new(width, height));
    box_paint(ui, rect, 18, p.surface, Some(p.border));
    let mut y = at.y + 25.0;
    draw(ui, Pos2::new(x, y), &name);
    y += name.size().y;
    draw(ui, Pos2::new(x, y), &note);
    y += note.size().y + 20.0;

    let mut bx = x;
    let mut by = y;
    for (index, button) in buttons.iter().enumerate() {
        let w = button.width(ui);
        if bx + w > at.x + width - 25.0 && bx > x {
            bx = x;
            by += 52.0;
        }
        let r = Rect::from_min_size(Pos2::new(bx, by), Vec2::new(w, 44.0));
        if button
            .show(ui, r, ("module-button", &module.id, index))
            .clicked()
        {
            actions.push(match index {
                0 => Action::EditModule(module.id.clone()),
                1 => Action::ToggleModule(module.id.clone()),
                _ => Action::DeleteModule(module.id.clone()),
            });
        }
        bx += w + 8.0;
    }
    height
}

/// Module editor (React shows it as `.module-editor` dialog): name, rule text,
/// rule count, Cancel / Save.
fn editor_card(
    ui: &mut Ui,
    theme: &Theme,
    draft: &mut crate::model::ModuleDraft,
    lang: crate::i18n::Lang,
    actions: &mut Vec<Action>,
) {
    let p = &theme.palette;
    egui::Frame::new()
        .fill(p.surface)
        .stroke(Stroke::new(1.0, p.border))
        .corner_radius(CornerRadius::same(18))
        .inner_margin(egui::Margin::same(24))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing = Vec2::new(8.0, 10.0);
            ui.label(
                RichText::new(if draft.name.trim().is_empty() {
                    lang.tr("Новый модуль", "New module")
                } else {
                    draft.name.as_str()
                })
                .font(theme::display(16.0, 600))
                .color(p.text),
            );
            let rules = draft.text.lines().filter(|line| !line.trim().is_empty()).count();
            ui.label(
                RichText::new(format!("{rules} {}", lang.tr("правил", "rules")))
                    .font(theme::sans(13.0, 400))
                    .color(p.text_secondary),
            );
            ui.add(
                TextEdit::singleline(&mut draft.name)
                    .hint_text(lang.tr("Название модуля", "Module name"))
                    .desired_width(ui.available_width())
                    .margin(Vec2::new(14.0, 12.0)),
            );
            ui.add(
                TextEdit::multiline(&mut draft.text)
                    .code_editor()
                    .desired_width(ui.available_width())
                    .desired_rows(9)
                    .margin(Vec2::new(14.0, 12.0)),
            );
            ui.label(
                RichText::new("DOMAIN, DOMAIN-SUFFIX, DOMAIN-KEYWORD, IP-CIDR, GEOIP, GEOSITE · DIRECT / PROXY / REJECT")
                    .font(theme::sans(13.0, 400))
                    .color(p.text_secondary),
            );
            let row_top = ui.cursor().min;
            let cancel = secondary_btn(theme, lang.tr("Отмена", "Cancel"));
            let save = primary_btn(theme, lang.tr("Сохранить", "Save"));
            let cw = cancel.width(ui);
            let sw = save.width(ui);
            let right = row_top.x + ui.available_width();
            let save_rect = Rect::from_min_size(Pos2::new(right - sw, row_top.y), Vec2::new(sw, 44.0));
            let cancel_rect = Rect::from_min_size(
                Pos2::new(save_rect.left() - 8.0 - cw, row_top.y),
                Vec2::new(cw, 44.0),
            );
            if cancel.show(ui, cancel_rect, "module-cancel").clicked() {
                actions.push(Action::CloseModuleEditor);
            }
            if save.show(ui, save_rect, "module-save").clicked() {
                actions.push(Action::SaveModule(draft.clone()));
            }
            ui.allocate_rect(
                Rect::from_min_size(row_top, Vec2::new(ui.available_width(), 44.0)),
                Sense::hover(),
            );
        });
}
