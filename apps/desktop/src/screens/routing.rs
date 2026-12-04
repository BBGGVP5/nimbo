//! Routing: built-in and custom profiles plus the ad-blocking switch.
//!
//! Laid out with absolute geometry taken from the React page (`pages/Routing.tsx`,
//! `components/AdBlockingControl.tsx`, Signal style) so both shells match 1:1.
//! The small painter kit at the bottom is shared with `modules.rs` and
//! `applications.rs`.

use std::sync::Arc;

use eframe::egui::{
    self, text::LayoutJob, Color32, CornerRadius, FontId, Galley, Pos2, Rect, Sense, Stroke, Ui,
    Vec2,
};

use crate::model::{Action, AppView, RoutingRow, Screen};
use crate::screens::scroll_page;
use crate::theme::{self, Theme};

const CARD_H: f32 = 181.0;
const CARD_GAP: f32 = 16.0;

pub fn show(ui: &mut Ui, app: &mut AppView, actions: &mut Vec<Action>) {
    let theme = app.theme.clone();
    let lang = app.lang;
    scroll_page(ui, "routing", |ui| {
        ui.spacing_mut().item_spacing = Vec2::ZERO;
        let origin = ui.cursor().min;
        let width = ui.available_width();
        let p = &theme.palette;

        // ---- header: `.routing-header` (title + count, actions top-aligned)
        // ---- header: `.routing-header` stacks below 640 px window width
        let narrow_hdr = ui.ctx().content_rect().width() <= 640.0;
        let title = galley(
            ui,
            lang.tr("Маршрутизация", "Routing"),
            theme::display(28.0, 650),
            p.text,
            -0.98,
            35.0,
            Some(width),
        );
        draw(ui, origin, &title);
        let count = format!("{} {}", app.routing.len(), lang.tr("профилей", "profiles"));
        let count = galley(
            ui,
            &count,
            theme::sans(12.0, 500),
            p.text_secondary,
            0.0,
            17.4,
            None,
        );
        draw(ui, origin + Vec2::new(0.0, title.size().y + 10.0), &count);

        let modules = galley(
            ui,
            lang.tr("Модули", "Modules"),
            theme::sans(13.0, 400),
            p.text,
            0.0,
            15.6,
            None,
        );
        let actions_y = if narrow_hdr {
            origin.y + title.size().y + 10.0 + 17.4 + 16.0
        } else {
            origin.y
        };
        let mut x = origin.x + width;
        // `.routing-add-button`: 44×44, radius 12, accent fill, plus 20 px.
        x -= 44.0;
        let add = Rect::from_min_size(Pos2::new(x, actions_y), Vec2::splat(44.0));
        let add_fill = p.accent;
        let response =
            click(ui, add, "routing-add").on_hover_text(lang.tr("Добавить свой", "Add custom"));
        box_paint(ui, add, 12, add_fill, None);
        crate::icons::paint(ui, "59b1d87f", centered(add, 20.0), p.on_accent());
        if response.clicked() {
            actions.push(Action::NewModule);
        }
        // `.routing-action-button` ×2: round, hairline-strong border, text 4 %.
        let round_fill = mix(p.text, p.background, 0.04);
        for (salt, icon, tip) in [
            (
                "routing-refresh",
                "1bc440cb",
                lang.tr("Обновить", "Refresh"),
            ),
            (
                "routing-folder",
                "718d68c9",
                lang.tr("Открыть папку", "Open folder"),
            ),
        ] {
            x -= 8.0 + 44.0;
            let rect = Rect::from_min_size(Pos2::new(x, actions_y), Vec2::splat(44.0));
            let response = click(ui, rect, salt).on_hover_text(tip);
            box_paint(ui, rect, 22, round_fill, Some(theme::border_strong(&theme)));
            crate::icons::paint(ui, icon, centered(rect, 16.0), p.text_secondary);
            if response.clicked() {
                if salt == "routing-refresh" {
                    actions.push(Action::RefreshRouting);
                } else {
                    actions.push(Action::OpenRoutingFolder);
                }
            }
        }
        // `.routing-modules-link`: padding 0 14, 13 px text, surface fill.
        let link = if narrow_hdr {
            Rect::from_min_max(
                Pos2::new(origin.x, actions_y),
                Pos2::new((x - 8.0).max(origin.x + 60.0), actions_y + 44.0),
            )
        } else {
            let link_w = modules.size().x + 30.0;
            x -= 8.0 + link_w;
            Rect::from_min_size(Pos2::new(x, actions_y), Vec2::new(link_w, 44.0))
        };
        let response = click(ui, link, "routing-modules");
        box_paint(ui, link, 12, p.surface, Some(p.border));
        draw_centered(ui, link, &modules);
        if response.clicked() {
            actions.push(Action::Navigate(Screen::Modules));
        }

        // ---- ad blocking: `.ad-blocking-control`
        let ad_top = if narrow_hdr {
            actions_y + 44.0 + 18.0
        } else {
            origin.y + 80.0
        };
        let ad_h = ad_block_card(
            ui,
            &theme,
            app,
            actions,
            Rect::from_min_size(Pos2::new(origin.x, ad_top), Vec2::new(width, 0.0)),
        );

        // ---- profile grid: `.routing-list` 2 columns (>= 760 px) or 1 column below
        let list_top = ad_top + ad_h + 20.0;
        let cols = if ui.ctx().content_rect().width() < 760.0 {
            1usize
        } else {
            2usize
        };
        let column = if cols == 1 {
            width
        } else {
            (width - CARD_GAP) / 2.0
        };
        let profiles = app.routing.clone();
        let mut bottom = list_top;
        if profiles.is_empty() {
            let rect = Rect::from_min_size(Pos2::new(origin.x, list_top), Vec2::new(width, 224.0));
            state_panel(
                ui,
                &theme,
                rect,
                lang.tr("Профилей нет", "No profiles"),
                lang.tr(
                    "Базовые профили появятся после запуска ядра.",
                    "Base profiles appear after the core starts.",
                ),
                None,
            );
            bottom = rect.bottom();
        }
        for (index, profile) in profiles.iter().enumerate() {
            let row = (index / cols) as f32;
            let col = (index % cols) as f32;
            let rect = Rect::from_min_size(
                Pos2::new(
                    origin.x + col * (column + CARD_GAP),
                    list_top + row * (CARD_H + CARD_GAP),
                ),
                Vec2::new(column, CARD_H),
            );
            profile_card(ui, &theme, lang, actions, profile, rect);
            bottom = rect.bottom();
        }
        ui.allocate_rect(
            Rect::from_min_max(origin, Pos2::new(origin.x + width, bottom + 24.0)),
            Sense::hover(),
        );
    });
}

/// `.ad-blocking-control`; returns its height.
fn ad_block_card(
    ui: &mut Ui,
    theme: &Theme,
    app: &AppView,
    actions: &mut Vec<Action>,
    frame: Rect,
) -> f32 {
    let p = &theme.palette;
    let lang = app.lang;
    let open_id = ui.scope_id().with("ad-blocking-details");
    let open = ui
        .ctx()
        .data(|d| d.get_temp::<bool>(open_id).unwrap_or(false));
    let left = frame.left() + 19.0;
    let text_x = left + 56.0;
    let top = frame.top() + 19.0;
    let right = frame.right() - 19.0;

    let mut details: Vec<Arc<Galley>> = Vec::new();
    if open {
        for line in [
            lang.tr(
                "Mihomo требует режим rule. При включённой опции global и direct недоступны.",
                "Mihomo requires rule mode while this option is on; global and direct are unavailable.",
            ),
            lang.tr(
                "Встроенная реклама, обход Nimbo и собственный зашифрованный DNS приложений могут остаться. Правила подписки и ваши правила сохраняются и при выключенной опции.",
                "In-app/video ads, bypass traffic and encrypted DNS may remain. Provider and custom rules are preserved, even when this option is off.",
            ),
        ] {
            details.push(galley(ui, line, theme::sans(12.0, 400), p.text_secondary, 0.0, 18.0, Some(right - text_x)));
        }
    }
    // heading 44 + state (8 + 16.5) + summary (1 + 29) + details (8 + p)…
    let mut content_bottom = top + 100.0;
    for g in &details {
        content_bottom += 8.0 + g.size().y;
    }
    let height = content_bottom + 19.0 - frame.top();
    let card = Rect::from_min_size(frame.min, Vec2::new(frame.width(), height));
    box_paint(ui, card, 16, p.surface, Some(p.border));

    // icon tile 42×42 (radius 12, `--color-card`), shield 24 px
    let tile = Rect::from_min_size(Pos2::new(left, top + 1.0), Vec2::splat(42.0));
    box_paint(ui, tile, 12, p.surface_strong, None);
    crate::icons::paint(ui, "24cb07df", centered(tile, 24.0), p.text);

    let title = galley(
        ui,
        lang.tr("Блокировка рекламы", "Ad blocking"),
        theme::display(16.0, 600),
        p.text,
        -0.352,
        23.2,
        None,
    );
    draw(ui, Pos2::new(text_x, top), &title);
    let desc = galley(
        ui,
        lang.tr(
            "Рекламные домены · не вся реклама",
            "Ad domains · not all ads",
        ),
        theme::sans(12.0, 400),
        p.text_secondary,
        0.0,
        18.0,
        None,
    );
    draw(ui, Pos2::new(text_x, top + 27.0), &desc);

    // `.ad-blocking-switch`: 48×44 hit box, track inset 9 px, knob 20 px.
    let hit = Rect::from_min_size(Pos2::new(right - 48.0, top), Vec2::new(48.0, 44.0));
    let response = click(ui, hit, "ad-blocking-switch");
    let on = app.settings.ad_blocking;
    paint_switch(ui, theme, hit, on);
    if response.clicked() {
        actions.push(Action::ToggleAdBlocking(!on));
    }

    let state = galley(
        ui,
        if on {
            lang.tr(
                "Включена для следующего подключения",
                "On for the next connection",
            )
        } else {
            lang.tr(
                "Выключена для следующего подключения",
                "Off for the next connection",
            )
        },
        theme::sans(11.0, 400),
        p.text_secondary,
        0.0,
        16.5,
        None,
    );
    draw(ui, Pos2::new(text_x, top + 53.0), &state);

    // `<details><summary>`: disclosure triangle + 12 px label, padding 6 0.
    let summary_top = top + 71.0;
    let label = galley(
        ui,
        lang.tr("Подробнее", "Details"),
        theme::sans(12.0, 400),
        p.text,
        0.0,
        17.4,
        None,
    );
    let marker_w = 13.0;
    let summary = Rect::from_min_size(
        Pos2::new(text_x, summary_top),
        Vec2::new(marker_w + label.size().x, 29.0),
    );
    let response = click(ui, summary, "ad-blocking-summary");
    paint_disclosure(
        ui,
        Pos2::new(text_x + 3.5, summary.center().y + 0.5),
        open,
        p.text,
    );
    draw(ui, Pos2::new(text_x + marker_w, summary_top + 6.0), &label);
    if response.clicked() {
        ui.ctx().data_mut(|d| d.insert_temp(open_id, !open));
    }
    let mut y = summary.bottom();
    for g in &details {
        y += 8.0;
        draw(ui, Pos2::new(text_x, y), g);
        y += g.size().y;
    }
    height
}

fn profile_card(
    ui: &mut Ui,
    theme: &Theme,
    lang: crate::i18n::Lang,
    actions: &mut Vec<Action>,
    profile: &RoutingRow,
    rect: Rect,
) {
    let p = &theme.palette;
    // `.routing-card-select` covers the body: clicking it activates the profile.
    let body = Rect::from_min_max(rect.min, Pos2::new(rect.right(), rect.top() + 115.0));
    let response = click(ui, body, ("routing-card", &profile.id));
    let border = if profile.active || response.hovered() {
        if profile.active {
            p.text_secondary
        } else {
            theme::border_strong(theme)
        }
    } else {
        p.border
    };
    box_paint(ui, rect, 18, p.surface, Some(border));
    if response.clicked() && !profile.active {
        actions.push(Action::ActivateRouting(profile.id.clone()));
    }

    let x = rect.left() + 21.0;
    let top = rect.top() + 21.0;
    let name = galley(
        ui,
        &profile.name,
        theme::sans(16.0, 700),
        p.text,
        -0.16,
        23.2,
        None,
    );
    draw(ui, Pos2::new(x, top), &name);
    if profile.builtin {
        badge(
            ui,
            theme,
            Pos2::new(x + name.size().x + 10.0, top + 2.0),
            &lang.tr("Встроенный", "Built-in").to_uppercase(),
        );
    }
    let description = if profile.description.is_empty() {
        lang.tr("Без описания", "No description")
    } else {
        profile.description.as_str()
    };
    let description = galley(
        ui,
        description,
        theme::sans(13.0, 400),
        p.text_secondary,
        0.0,
        18.85,
        None,
    );
    draw(ui, Pos2::new(x, top + 28.0), &description);

    // `.routing-card-meta`: mono pill + "·" separated action / strategy, gap 6.
    let meta_top = top + 55.0;
    let mono = FontId::monospace(11.0);
    let pill = galley(
        ui,
        &format!("{} {}", profile.rules, lang.tr("правил", "rules")),
        mono.clone(),
        p.text_secondary,
        0.0,
        15.95,
        None,
    );
    let pill_rect = Rect::from_min_size(
        Pos2::new(x, meta_top),
        Vec2::new(pill.size().x + 12.0, 20.0),
    );
    box_paint(ui, pill_rect, 4, p.surface_strong, None);
    draw(ui, pill_rect.min + Vec2::new(6.0, 2.0), &pill);
    let mut cx = pill_rect.right();
    for part in [profile.action.as_str(), profile.strategy.as_str()] {
        if part.is_empty() {
            continue;
        }
        let sep = galley(
            ui,
            "·",
            mono.clone(),
            p.text_secondary.gamma_multiply(0.5),
            0.0,
            15.95,
            None,
        );
        cx += 6.0;
        draw(ui, Pos2::new(cx, meta_top + 2.0), &sep);
        cx += sep.size().x + 6.0;
        let text = galley(ui, part, mono.clone(), p.text_secondary, 0.0, 15.95, None);
        draw(ui, Pos2::new(cx, meta_top + 2.0), &text);
        cx += text.size().x;
    }

    // `.routing-card-actions`: top hairline, padding 10 16, right-aligned 44 px buttons.
    let divider_y = rect.top() + 115.5;
    ui.painter().hline(
        (rect.left() + 1.0)..=(rect.right() - 1.0),
        divider_y,
        Stroke::new(1.0, p.border),
    );
    let button_top = rect.top() + 126.0;
    let mut bx = rect.right() - 17.0;
    let buttons: [(&str, &str, Option<Action>); 4] = [
        (
            "3a8b4efd",
            lang.tr("Удалить", "Delete"),
            Some(Action::DeleteRouting(profile.id.clone())),
        ),
        (
            "947cca53",
            lang.tr("Редактировать профиль", "Edit profile"),
            Some(Action::Navigate(Screen::Modules)),
        ),
        (
            "452ae765",
            lang.tr("Скопировать", "Copy"),
            Some(Action::CopyRouting(profile.id.clone())),
        ),
        (
            "0c6d4ed9",
            lang.tr("Вставить", "Paste"),
            Some(Action::PasteRouting),
        ),
    ];
    for (icon, tip, action) in buttons {
        bx -= 44.0;
        let button = Rect::from_min_size(Pos2::new(bx, button_top), Vec2::splat(44.0));
        let response = click(ui, button, (icon, &profile.id)).on_hover_text(tip);
        if response.hovered() {
            box_paint(ui, button, 12, mix(p.text, p.surface, 0.04), None);
        }
        crate::icons::paint(ui, icon, centered(button, 16.0), p.text_secondary);
        if response.clicked() {
            if let Some(action) = action {
                actions.push(action);
            }
        }
        bx -= 6.0;
    }
    if profile.active {
        // `.routing-active-pill`: 11/700, padding 5 11, accent 22 % fill, 40 % border.
        let label = galley(
            ui,
            lang.tr("Активен", "Active"),
            theme::sans(11.0, 700),
            p.accent_ice,
            0.0,
            15.95,
            None,
        );
        let w = label.size().x + 24.0;
        let pill = Rect::from_min_size(
            Pos2::new(bx - 4.0 - w, rect.top() + 134.0),
            Vec2::new(w, 28.0),
        );
        box_paint(
            ui,
            pill,
            14,
            mix(p.accent, p.surface, 0.22),
            Some(mix(p.accent, p.surface, 0.40)),
        );
        draw_centered(ui, pill, &label);
    }
}

/// `.routing-badge-builtin` (Signal): 10/700 uppercase, padding 2 8, radius 6.
fn badge(ui: &Ui, theme: &Theme, at: Pos2, text: &str) {
    let p = &theme.palette;
    let label = galley(
        ui,
        text,
        theme::sans(10.0, 700),
        p.text_secondary,
        0.8,
        14.5,
        None,
    );
    let rect = Rect::from_min_size(at, Vec2::new(label.size().x + 18.0, 21.0));
    box_paint(ui, rect, 6, mix(p.text, p.surface, 0.04), Some(p.border));
    draw(ui, at + Vec2::new(9.0, 3.0), &label);
}

/// The ad-blocking switch: track `--color-border-strong` (accent when on),
/// knob `--color-text-dim` (surface when on).
fn paint_switch(ui: &Ui, theme: &Theme, hit: Rect, on: bool) {
    let p = &theme.palette;
    let t = ui.ctx().animate_bool_with_time(
        ui.scope_id()
            .with(("switch", hit.min.x as i32, hit.min.y as i32)),
        on,
        0.18,
    );
    let track = Rect::from_min_max(
        Pos2::new(hit.left(), hit.top() + 9.0),
        Pos2::new(hit.right(), hit.bottom() - 9.0),
    );
    let fill = mix(p.accent, theme::border_strong(theme), t);
    box_paint(ui, track, 13, fill, Some(if on { fill } else { p.border }));
    let knob = Pos2::new(hit.left() + 13.0 + 22.0 * t, hit.center().y);
    ui.painter()
        .circle_filled(knob, 10.0, mix(p.surface, p.text_secondary, t));
}

fn paint_disclosure(ui: &Ui, at: Pos2, open: bool, color: Color32) {
    let points = if open {
        vec![
            at + Vec2::new(-3.5, -2.0),
            at + Vec2::new(3.5, -2.0),
            at + Vec2::new(0.0, 3.0),
        ]
    } else {
        vec![
            at + Vec2::new(-2.5, -3.5),
            at + Vec2::new(2.5, 0.0),
            at + Vec2::new(-2.5, 3.5),
        ]
    };
    ui.painter()
        .add(egui::Shape::convex_polygon(points, color, Stroke::NONE));
}

// ------------------------------------------------------------------ painter kit

/// Lays out `text` like CSS: `line_height` px line box (glyphs centred in it),
/// optional wrap width.
pub(super) fn galley(
    ui: &Ui,
    text: &str,
    font: FontId,
    color: Color32,
    letter_spacing: f32,
    line_height: f32,
    wrap: Option<f32>,
) -> Arc<Galley> {
    let mut job = LayoutJob::single_section(
        text.to_owned(),
        egui::TextFormat {
            font_id: font,
            color,
            extra_letter_spacing: letter_spacing,
            line_height: Some(line_height),
            ..Default::default()
        },
    );
    if let Some(width) = wrap {
        job.wrap.max_width = width;
    }
    ui.painter().layout_job(job)
}

/// Single line cut with "…" to `width` (CSS `truncate`).
pub(super) fn galley_elided(
    ui: &Ui,
    text: &str,
    font: FontId,
    color: Color32,
    line_height: f32,
    width: f32,
) -> Arc<Galley> {
    let mut job = LayoutJob::single_section(
        text.to_owned(),
        egui::TextFormat {
            font_id: font,
            color,
            line_height: Some(line_height),
            ..Default::default()
        },
    );
    job.wrap = egui::text::TextWrapping::truncate_at_width(width);
    ui.painter().layout_job(job)
}

pub(super) fn draw(ui: &Ui, at: Pos2, galley: &Arc<Galley>) {
    ui.painter()
        .galley(at, galley.clone(), Color32::PLACEHOLDER);
}

pub(super) fn draw_centered(ui: &Ui, rect: Rect, galley: &Arc<Galley>) {
    draw(ui, rect.center() - galley.size() / 2.0, galley);
}

/// CSS box: fill plus an optional 1 px inside border.
pub(super) fn box_paint(ui: &Ui, rect: Rect, radius: u8, fill: Color32, border: Option<Color32>) {
    let radius = CornerRadius::same(radius);
    ui.painter().rect_filled(rect, radius, fill);
    if let Some(border) = border {
        ui.painter().rect_stroke(
            rect,
            radius,
            Stroke::new(1.0, border),
            egui::StrokeKind::Inside,
        );
    }
}

pub(super) fn click(
    ui: &Ui,
    rect: Rect,
    salt: impl std::hash::Hash + std::fmt::Debug,
) -> egui::Response {
    ui.interact(rect, ui.scope_id().with(salt), Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand)
}

pub(super) fn centered(rect: Rect, size: f32) -> Rect {
    Rect::from_center_size(rect.center(), Vec2::splat(size))
}

/// CSS `color-mix(in srgb, fg a, bg)`.
pub(super) fn mix(fg: Color32, bg: Color32, a: f32) -> Color32 {
    let ch = |f: u8, b: u8| (b as f32 + (f as f32 - b as f32) * a).round() as u8;
    Color32::from_rgb(ch(fg.r(), bg.r()), ch(fg.g(), bg.g()), ch(fg.b(), bg.b()))
}

/// A `.btn`-like box: label (optionally after a 16 px icon), padding `pad_x`.
pub(super) struct Btn<'a> {
    pub text: &'a str,
    pub font: FontId,
    pub color: Color32,
    pub letter_spacing: f32,
    pub fill: Color32,
    pub border: Option<Color32>,
    pub radius: u8,
    pub pad_x: f32,
    pub icon: Option<&'a str>,
}

impl Btn<'_> {
    pub(super) fn width(&self, ui: &Ui) -> f32 {
        let label = self.label(ui);
        let icon = if self.icon.is_some() { 24.0 } else { 0.0 };
        label.size().x + icon + self.pad_x * 2.0 + 2.0
    }

    fn label(&self, ui: &Ui) -> Arc<Galley> {
        galley(
            ui,
            self.text,
            self.font.clone(),
            self.color,
            self.letter_spacing,
            self.font.size * 1.45,
            None,
        )
    }

    /// Paints into `rect` (content centred) and returns the click response.
    pub(super) fn show(
        &self,
        ui: &Ui,
        rect: Rect,
        salt: impl std::hash::Hash + std::fmt::Debug,
    ) -> egui::Response {
        let response = click(ui, rect, salt);
        box_paint(ui, rect, self.radius, self.fill, self.border);
        let label = self.label(ui);
        let icon_w = if self.icon.is_some() { 24.0 } else { 0.0 };
        let content = label.size().x + icon_w;
        let left = rect.center().x - content / 2.0;
        if let Some(icon) = self.icon {
            let r = Rect::from_min_size(Pos2::new(left, rect.center().y - 8.0), Vec2::splat(16.0));
            crate::icons::paint(ui, icon, r, self.color);
        }
        draw(
            ui,
            Pos2::new(left + icon_w, rect.center().y - label.size().y / 2.0),
            &label,
        );
        response
    }
}

/// `.secondary-page .btn`: 44 px, padding 10 16, card fill, 12/600.
pub(super) fn secondary_btn<'a>(theme: &Theme, text: &'a str) -> Btn<'a> {
    let p = &theme.palette;
    Btn {
        text,
        font: theme::sans(12.0, 600),
        color: p.text,
        letter_spacing: 0.0,
        fill: p.surface_strong,
        border: Some(p.border),
        radius: 12,
        pad_x: 16.0,
        icon: None,
    }
}

/// `.primary-button.btn` (and `aria-pressed` buttons) in the Signal style.
pub(super) fn primary_btn<'a>(theme: &Theme, text: &'a str) -> Btn<'a> {
    let p = &theme.palette;
    Btn {
        text,
        font: theme::sans(12.0, 600),
        color: p.on_accent(),
        letter_spacing: -0.12,
        fill: p.accent,
        border: None,
        radius: 12,
        pad_x: 16.0,
        icon: None,
    }
}

/// `.secondary-header`: eyebrow, h1, description; actions bottom-aligned on
/// the right (or stacked below the description below 768 px).
pub(super) fn secondary_header(
    ui: &Ui,
    theme: &Theme,
    lang: crate::i18n::Lang,
    frame: Rect,
    title: &str,
    description: &str,
    buttons: &[Btn<'_>],
) -> (f32, Option<usize>) {
    let (origin, width) = (frame.min, frame.width());
    let p = &theme.palette;
    let buttons_w: f32 = buttons.iter().map(|b| b.width(ui)).sum::<f32>()
        + 8.0 * buttons.len().saturating_sub(1) as f32;
    let narrow = ui.ctx().content_rect().width() < 768.0;
    let stacked = !buttons.is_empty() && (narrow || width < buttons_w + 320.0);
    let text_max = if !buttons.is_empty() && !stacked {
        (width - buttons_w - 16.0).max(120.0)
    } else {
        width
    };

    let eyebrow = galley(
        ui,
        lang.tr("ИНСТРУМЕНТЫ NIMBO", "NIMBO TOOLS"),
        theme::sans(10.0, 650),
        p.text_secondary,
        1.4,
        12.0,
        None,
    );
    draw(ui, origin + Vec2::new(0.0, 4.0), &eyebrow);
    let h1 = galley(
        ui,
        title,
        theme::display(28.0, 650),
        p.text,
        -0.98,
        35.0,
        Some(text_max),
    );
    let h1_top = 25.0;
    draw(ui, origin + Vec2::new(0.0, h1_top), &h1);
    let desc_top = h1_top + h1.size().y + 8.0;
    let text = galley(
        ui,
        description,
        theme::sans(13.0, 400),
        p.text_secondary,
        0.0,
        21.45,
        Some(text_max),
    );
    draw(ui, origin + Vec2::new(0.0, desc_top), &text);
    let text_bottom = desc_top + text.size().y;

    let mut clicked = None;
    let total_h = if stacked {
        let mut bx = origin.x;
        let mut by = origin.y + text_bottom + 16.0;
        for (index, button) in buttons.iter().enumerate() {
            let w = button.width(ui);
            if bx + w > origin.x + width && bx > origin.x {
                bx = origin.x;
                by += 52.0;
            }
            let rect = Rect::from_min_size(Pos2::new(bx, by), Vec2::new(w, 44.0));
            if button.show(ui, rect, ("secondary-header", index)).clicked() {
                clicked = Some(index);
            }
            bx += w + 8.0;
        }
        (by - origin.y) + 44.0
    } else {
        let h = text_bottom.max(89.0);
        let mut x = origin.x + width;
        for (index, button) in buttons.iter().enumerate().rev() {
            let w = button.width(ui);
            x -= w;
            let rect = Rect::from_min_size(Pos2::new(x, origin.y + h - 44.0), Vec2::new(w, 44.0));
            if button.show(ui, rect, ("secondary-header", index)).clicked() {
                clicked = Some(index);
            }
            x -= 8.0;
        }
        h
    };
    (total_h, clicked)
}

/// `.secondary-metrics`: three equal cards, gap 16 (8 below 768 px).
pub(super) fn metrics(
    ui: &Ui,
    theme: &Theme,
    origin: Pos2,
    width: f32,
    items: [(&str, String); 3],
) -> f32 {
    let p = &theme.palette;
    let compact = ui.ctx().content_rect().width() < 768.0;
    let gap = if compact { 8.0 } else { 16.0 };
    let pad_x = if compact { 10.0 } else { 23.0 };
    let pad_y = if compact { 14.0 } else { 23.0 };
    let radius = if compact { 14 } else { 18 };
    let label_size = if compact { 10.0 } else { 12.0 };
    let value_size = if compact { 20.0 } else { 27.368 };
    let w = (width - gap * 2.0) / 3.0;
    let labels: Vec<_> = items
        .iter()
        .map(|(l, _)| {
            galley(
                ui,
                l,
                theme::sans(label_size, 400),
                p.text_secondary,
                0.0,
                label_size * 1.45,
                Some((w - pad_x * 2.0).max(40.0)),
            )
        })
        .collect();
    let max_label_h = labels.iter().map(|g| g.size().y).fold(17.4_f32, f32::max);
    let card_h = if compact {
        (pad_y * 2.0 + max_label_h + 8.0 + 25.0).max(88.0)
    } else {
        108.0_f32.max(pad_y * 2.0 + max_label_h + 10.0 + 34.21)
    };
    for (index, ((_, value_str), label_galley)) in items.iter().zip(&labels).enumerate() {
        let rect = Rect::from_min_size(
            Pos2::new(origin.x + index as f32 * (w + gap), origin.y),
            Vec2::new(w, card_h),
        );
        box_paint(ui, rect, radius, p.surface, Some(p.border));
        draw(ui, rect.min + Vec2::new(pad_x, pad_y), label_galley);
        let value = galley(
            ui,
            value_str,
            theme::sans(value_size, 600),
            p.text,
            -0.958,
            value_size * 1.25,
            None,
        );
        draw(
            ui,
            Pos2::new(rect.left() + pad_x, rect.bottom() - pad_y - value.size().y),
            &value,
        );
    }
    card_h
}

/// `.secondary-state` inside a `.universal-surface`: mark, title, detail and an
/// optional `.btn`. Returns whether the button was clicked.
pub(super) fn state_panel(
    ui: &Ui,
    theme: &Theme,
    rect: Rect,
    title: &str,
    detail: &str,
    button: Option<&str>,
) -> bool {
    let p = &theme.palette;
    box_paint(ui, rect, 18, p.surface, Some(p.border));
    state_content(ui, theme, rect, title, detail, button)
}

/// The `.secondary-state` content alone (vertically centred column, gap 12).
pub(super) fn state_content(
    ui: &Ui,
    theme: &Theme,
    rect: Rect,
    title: &str,
    detail: &str,
    button: Option<&str>,
) -> bool {
    let p = &theme.palette;
    let cx = rect.center().x;
    let max_text_w = (rect.width() - 48.0).max(120.0);
    let h3 = galley(
        ui,
        title,
        theme::display(15.0, 600),
        p.text,
        -0.33,
        21.0,
        Some(max_text_w),
    );
    let detail_galley = if detail.is_empty() {
        None
    } else {
        Some(galley(
            ui,
            detail,
            theme::sans(12.0, 400),
            p.text_secondary,
            0.0,
            18.5,
            Some(max_text_w),
        ))
    };
    let mut total_h = 36.0 + 12.0 + h3.size().y;
    if let Some(ref dg) = detail_galley {
        total_h += 8.0 + dg.size().y;
    }
    if button.is_some() {
        total_h += 14.0 + 40.0;
    }
    let mut y = (rect.center().y - total_h * 0.5).max(rect.top() + 16.0);
    let mark = Rect::from_min_size(Pos2::new(cx - 18.0, y), Vec2::splat(36.0));
    box_paint(ui, mark, 10, Color32::TRANSPARENT, Some(p.border));
    let dash = galley(
        ui,
        "—",
        theme::sans(13.0, 400),
        p.text_secondary,
        0.0,
        18.0,
        None,
    );
    draw_centered(ui, mark, &dash);
    y += 36.0 + 12.0;
    draw(ui, Pos2::new(cx - h3.size().x / 2.0, y), &h3);
    y += h3.size().y;
    if let Some(dg) = detail_galley {
        y += 8.0;
        draw(ui, Pos2::new(cx - dg.size().x / 2.0, y), &dg);
        y += dg.size().y;
    }
    if let Some(label) = button {
        y += 14.0;
        let button = secondary_btn(theme, label);
        let w = button.width(ui);
        let r = Rect::from_min_size(Pos2::new(cx - w / 2.0, y), Vec2::new(w, 40.0));
        return button.show(ui, r, ("state-button", title)).clicked();
    }
    false
}
