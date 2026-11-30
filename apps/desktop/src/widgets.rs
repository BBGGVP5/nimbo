//! Small, theme-aware building blocks used by every screen.

use eframe::egui::{self, Align, Color32, CornerRadius, Layout, Margin, Rect, RichText, Sense, Stroke, Ui, Vec2};

use crate::model::ToastKind;
use crate::theme::{display_family, Theme};

pub fn card<R>(
    ui: &mut Ui,
    theme: &Theme,
    add: impl FnOnce(&mut Ui) -> R,
) -> R {
    egui::Frame::new()
        .fill(theme.palette.surface_strong)
        .stroke(Stroke::new(1.0, theme.palette.border))
        .corner_radius(CornerRadius::same(18))
        .inner_margin(Margin::same(18))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            add(ui)
        })
        .inner
}

pub fn card_tinted<R>(
    ui: &mut Ui,
    theme: &Theme,
    tint: Color32,
    add: impl FnOnce(&mut Ui) -> R,
) -> R {
    let mut fill = tint;
    fill = Color32::from_rgba_unmultiplied(
        fill.r(),
        fill.g(),
        fill.b(),
        if theme.dark { 38 } else { 26 },
    );
    egui::Frame::new()
        .fill(fill)
        .stroke(Stroke::new(1.0, tint.gamma_multiply(0.55)))
        .corner_radius(CornerRadius::same(16))
        .inner_margin(Margin::same(14))
        .show(ui, add)
        .inner
}

pub fn section_title(ui: &mut Ui, theme: &Theme, text: &str) {
    ui.label(
        RichText::new(text.to_uppercase())
            .size(11.0)
            .strong()
            .color(theme.palette.text_secondary)
            .family(display_family()),
    );
}

/// Sentence-case label used above grouped settings cards.
pub fn group_label(ui: &mut Ui, theme: &Theme, text: &str) {
    ui.label(
        RichText::new(text)
            .size(13.5)
            .color(theme.palette.text_secondary),
    );
}

pub fn heading(ui: &mut Ui, theme: &Theme, text: &str) {
    ui.label(
        RichText::new(text)
            .size(20.0)
            .color(theme.palette.text)
            .family(display_family()),
    );
}

pub fn muted(ui: &mut Ui, theme: &Theme, text: &str) {
    ui.label(RichText::new(text).size(12.5).color(theme.palette.text_secondary));
}

pub fn pill(ui: &mut Ui, theme: &Theme, text: &str, color: Color32) {
    let font = egui::FontId::new(11.5, egui::FontFamily::Proportional);
    let galley = ui.painter().layout_no_wrap(text.to_owned(), font, color);
    let size = Vec2::new(galley.size().x + 16.0, 21.0);
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    ui.painter().rect_filled(
        rect,
        CornerRadius::same(11),
        Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 34),
    );
    ui.painter().rect_stroke(
        rect,
        CornerRadius::same(11),
        Stroke::new(1.0, color.gamma_multiply(0.5)),
        egui::StrokeKind::Inside,
    );
    let pos = rect.center() - galley.size() / 2.0;
    ui.painter().galley(pos, galley, color);
    let _ = theme;
}

pub fn primary_button(ui: &mut Ui, theme: &Theme, text: &str, enabled: bool) -> egui::Response {
    let button = egui::Button::new(
        RichText::new(text)
            .size(14.0)
            .strong()
            .color(if enabled {
                theme.palette.on_accent()
            } else {
                theme.palette.text_secondary
            }),
    )
    .fill(if enabled {
        theme.palette.accent
    } else {
        theme.palette.control
    })
    .stroke(Stroke::new(
        1.0,
        if enabled {
            theme.palette.accent
        } else {
            theme.palette.border
        },
    ))
    .corner_radius(CornerRadius::same(12))
    .min_size(Vec2::new(0.0, 38.0));

    let mut response = ui.add_enabled(enabled, button);
    if enabled && response.hovered() {
        response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
    }
    response
}

pub fn secondary_button(ui: &mut Ui, theme: &Theme, text: &str) -> egui::Response {
    let button = egui::Button::new(
        RichText::new(text)
            .size(13.0)
            .color(theme.palette.text),
    )
    .fill(theme.palette.control)
    .stroke(Stroke::new(1.0, theme.palette.border))
    .corner_radius(CornerRadius::same(11))
    .min_size(Vec2::new(0.0, 34.0));
    ui.add(button)
}

pub fn danger_button(ui: &mut Ui, theme: &Theme, text: &str) -> egui::Response {
    let button = egui::Button::new(RichText::new(text).size(13.0).color(theme.palette.red))
        .fill(Color32::from_rgba_unmultiplied(
            theme.palette.red.r(),
            theme.palette.red.g(),
            theme.palette.red.b(),
            26,
        ))
        .stroke(Stroke::new(1.0, theme.palette.red.gamma_multiply(0.6)))
        .corner_radius(CornerRadius::same(11))
        .min_size(Vec2::new(0.0, 32.0));
    ui.add(button)
}

/// An iOS-style switch. Returns whether the value changed this frame.
pub fn switch(ui: &mut Ui, theme: &Theme, value: &mut bool) -> bool {
    let desired = Vec2::new(42.0, 24.0);
    let (rect, mut response) = ui.allocate_exact_size(desired, Sense::click());
    response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
    if response.clicked() {
        *value = !*value;
        response.mark_changed();
    }
    let t = ui
        .ctx()
        .animate_bool_with_time(response.id, *value, 0.14);
    let track = if *value {
        theme.palette.accent
    } else {
        theme.palette.soft
    };
    let track = lerp_color(theme.palette.soft, track, t);
    let track = track.gamma_multiply(if response.hovered() { 1.08 } else { 1.0 });
    let radius = rect.height() / 2.0;
    ui.painter().rect_filled(rect, CornerRadius::same(radius as u8), track);
    let knob_x = egui::lerp(
        (rect.left() + radius)..=(rect.right() - radius),
        t,
    );
    let knob = egui::pos2(knob_x, rect.center().y);
    ui.painter()
        .circle_filled(knob, radius - 3.0, theme.palette.surface_strong);
    ui.painter().circle_stroke(
        knob,
        radius - 3.0,
        Stroke::new(1.0, Color32::from_black_alpha(24)),
    );
    response.changed()
}

pub fn toggle_row(
    ui: &mut Ui,
    theme: &Theme,
    title: &str,
    subtitle: &str,
    value: &mut bool,
) -> bool {
    let mut changed = false;
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            ui.label(RichText::new(title).size(13.5).color(theme.palette.text));
            if !subtitle.is_empty() {
                muted(ui, theme, subtitle);
            }
        });
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            changed = switch(ui, theme, value);
        });
    });
    changed
}

pub fn segmented<T: Copy + PartialEq>(
    ui: &mut Ui,
    theme: &Theme,
    id: &str,
    options: &[(T, &str)],
    selected: T,
) -> Option<T> {
    let mut picked = None;
    egui::Frame::new()
        .fill(theme.palette.control)
        .stroke(Stroke::new(1.0, theme.palette.border))
        .corner_radius(CornerRadius::same(12))
        .inner_margin(Margin::same(3))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                for (value, label) in options {
                    let active = *value == selected;
                    let active_fill = theme.palette.text;
                    let text = RichText::new(*label).size(12.5).color(if active {
                        theme.palette.on(active_fill)
                    } else {
                        theme.palette.text_secondary
                    });
                    let button = egui::Button::new(text)
                        .fill(if active { active_fill } else { Color32::TRANSPARENT })
                        .stroke(Stroke::NONE)
                        .corner_radius(CornerRadius::same(9))
                        .min_size(Vec2::new(0.0, 28.0));
                    if ui
                        .push_id((id, *label), |ui| ui.add(button))
                        .inner
                        .clicked()
                        && !active
                    {
                        picked = Some(*value);
                    }
                }
            });
        });
    picked
}

pub fn empty_state(ui: &mut Ui, theme: &Theme, title: &str, subtitle: &str) {
    ui.vertical_centered(|ui| {
        ui.add_space(26.0);
        ui.label(
            RichText::new(title)
                .size(16.0)
                .color(theme.palette.text)
                .family(display_family()),
        );
        ui.add_space(4.0);
        ui.label(
            RichText::new(subtitle)
                .size(12.5)
                .color(theme.palette.text_secondary),
        );
        ui.add_space(26.0);
    });
}

pub fn divider(ui: &mut Ui, theme: &Theme) {
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 1.0), Sense::hover());
    ui.painter().rect_filled(
        rect,
        CornerRadius::ZERO,
        theme.palette.border.gamma_multiply(0.7),
    );
}

pub fn dot(ui: &mut Ui, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(8.0), Sense::hover());
    ui.painter().circle_filled(rect.center(), 4.0, color);
}

pub fn toast_color(theme: &Theme, kind: ToastKind) -> Color32 {
    match kind {
        ToastKind::Info => theme.palette.accent,
        ToastKind::Success => theme.palette.green,
        ToastKind::Error => theme.palette.red,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Glyph {
    Plus,
    ChevronDown,
    ChevronRight,
    Refresh,
    Info,
    Star,
    Trash,
    Folder,
    Search,
    Ping,
    Power,
    Close,
    ArrowUp,
    ArrowDown,
    Filter,
    Pencil,
    Copy,
}

/// Square bordered icon button, 40×40, matching the desktop toolbar style.
pub fn icon_button(ui: &mut Ui, theme: &Theme, glyph: Glyph, tooltip: &str) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(40.0), Sense::click());
    let response = response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(tooltip);
    let fill = if response.hovered() {
        theme.palette.soft
    } else {
        theme.palette.control
    };
    ui.painter().rect_filled(rect, CornerRadius::same(12), fill);
    ui.painter().rect_stroke(
        rect,
        CornerRadius::same(12),
        Stroke::new(1.0, theme.palette.border),
        egui::StrokeKind::Inside,
    );
    paint_glyph(ui.painter(), rect.center(), glyph, theme.palette.text);
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::accesskit::Role::Button, true, tooltip)
    });
    response
}

/// Filled white icon button used for the primary toolbar action.
pub fn primary_icon_button(
    ui: &mut Ui,
    theme: &Theme,
    glyph: Glyph,
    tooltip: &str,
) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(40.0), Sense::click());
    let response = response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(tooltip);
    let fill = if response.hovered() {
        theme.palette.text.gamma_multiply(0.86)
    } else {
        theme.palette.text
    };
    ui.painter().rect_filled(rect, CornerRadius::same(12), fill);
    paint_glyph(ui.painter(), rect.center(), glyph, theme.palette.on(fill));
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::accesskit::Role::Button, true, tooltip)
    });
    response
}

/// Icon-only button without the border, for dense rows.
pub fn ghost_icon_button(ui: &mut Ui, theme: &Theme, glyph: Glyph, tooltip: &str) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(32.0), Sense::click());
    let response = response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(tooltip);
    if response.hovered() {
        ui.painter()
            .rect_filled(rect, CornerRadius::same(9), theme.palette.control);
    }
    paint_glyph(ui.painter(), rect.center(), glyph, theme.palette.text_secondary);
    response
}

pub fn primary_white_button(ui: &mut Ui, theme: &Theme, text: &str) -> egui::Response {
    let fill = if theme.dark {
        Color32::from_rgb(236, 236, 240)
    } else {
        theme.palette.text
    };
    let text_color = theme.palette.on(fill);
    let button = egui::Button::new(RichText::new(text).size(14.0).strong().color(text_color))
        .fill(fill)
        .stroke(Stroke::NONE)
        .corner_radius(CornerRadius::same(14))
        .min_size(Vec2::new(0.0, 44.0));
    let mut response = ui.add(button);
    if response.hovered() {
        response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
    }
    response
}

pub fn search_field(ui: &mut Ui, theme: &Theme, text: &mut String, hint: &str) -> egui::Response {
    egui::Frame::new()
        .fill(theme.palette.control)
        .stroke(Stroke::new(1.0, theme.palette.border))
        .corner_radius(CornerRadius::same(14))
        .inner_margin(Margin::symmetric(14, 10))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                let (rect, _) = ui.allocate_exact_size(Vec2::splat(18.0), Sense::hover());
                paint_glyph(
                    ui.painter(),
                    rect.center(),
                    Glyph::Search,
                    theme.palette.text_secondary,
                );
                ui.add(
                    egui::TextEdit::singleline(text)
                        .hint_text(RichText::new(hint).size(13.5))
                        .frame(egui::Frame::NONE)
                        .desired_width(ui.available_width()),
                )
            })
            .inner
        })
        .inner
}

pub fn chip(ui: &mut Ui, theme: &Theme, text: &str) -> egui::Response {
    egui::Frame::new()
        .fill(theme.palette.control.gamma_multiply(0.8))
        .stroke(Stroke::new(1.0, theme.palette.border))
        .corner_radius(CornerRadius::same(7))
        .inner_margin(Margin::symmetric(8, 4))
        .show(ui, |ui| {
            ui.label(
                RichText::new(text)
                    .size(11.0)
                    .color(theme.palette.text_secondary),
            )
        })
        .inner
}

pub fn stat_card(ui: &mut Ui, theme: &Theme, label: &str, value: &str) {
    egui::Frame::new()
        .fill(theme.palette.surface_strong)
        .stroke(Stroke::new(1.0, theme.palette.border))
        .corner_radius(CornerRadius::same(16))
        .inner_margin(Margin::same(20))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.set_min_height(76.0);
            ui.label(
                RichText::new(label)
                    .size(12.0)
                    .color(theme.palette.text_secondary),
            );
            ui.add_space(8.0);
            ui.label(
                RichText::new(value)
                    .size(30.0)
                    .color(theme.palette.text)
                    .family(display_family()),
            );
        });
}

pub fn paint_glyph(painter: &egui::Painter, center: egui::Pos2, glyph: Glyph, color: Color32) {
    let stroke = Stroke::new(1.5, color);
    match glyph {
        Glyph::Plus => {
            painter.line_segment(
                [center + Vec2::new(-5.0, 0.0), center + Vec2::new(5.0, 0.0)],
                stroke,
            );
            painter.line_segment(
                [center + Vec2::new(0.0, -5.0), center + Vec2::new(0.0, 5.0)],
                stroke,
            );
        }
        Glyph::ChevronDown => {
            painter.add(egui::Shape::line(
                vec![
                    center + Vec2::new(-4.5, -2.0),
                    center + Vec2::new(0.0, 2.5),
                    center + Vec2::new(4.5, -2.0),
                ],
                stroke,
            ));
        }
        Glyph::ChevronRight => {
            painter.add(egui::Shape::line(
                vec![
                    center + Vec2::new(-2.0, -4.5),
                    center + Vec2::new(2.5, 0.0),
                    center + Vec2::new(-2.0, 4.5),
                ],
                stroke,
            ));
        }
        Glyph::Refresh => {
            let radius = 6.0;
            let start = -std::f32::consts::FRAC_PI_2 + 0.7;
            let end = start + std::f32::consts::TAU * 0.8;
            let mut points = Vec::new();
            for step in 0..=20 {
                let angle = start + (end - start) * step as f32 / 20.0;
                points.push(center + Vec2::new(angle.cos(), angle.sin()) * radius);
            }
            painter.add(egui::Shape::line(points, stroke));
            let tip = center + Vec2::new(start.cos(), start.sin()) * radius;
            painter.add(egui::Shape::convex_polygon(
                vec![
                    tip + Vec2::new(2.6, 2.6),
                    tip + Vec2::new(-2.2, 2.2),
                    tip + Vec2::new(1.0, -2.0),
                ],
                color,
                Stroke::NONE,
            ));
        }
        Glyph::Info => {
            painter.circle_stroke(center, 6.5, stroke);
            painter.circle_filled(center + Vec2::new(0.0, -3.4), 1.0, color);
            painter.line_segment(
                [center + Vec2::new(0.0, -1.0), center + Vec2::new(0.0, 4.0)],
                stroke,
            );
        }
        Glyph::Star => {
            let mut points = Vec::new();
            for index in 0..10 {
                let angle = -std::f32::consts::FRAC_PI_2
                    + std::f32::consts::TAU * index as f32 / 10.0;
                let radius = if index % 2 == 0 { 6.5 } else { 2.9 };
                points.push(center + Vec2::new(angle.cos(), angle.sin()) * radius);
            }
            painter.add(egui::Shape::closed_line(points, stroke));
        }
        Glyph::Trash => {
            painter.rect_stroke(
                Rect::from_center_size(center + Vec2::new(0.0, 1.5), Vec2::new(8.0, 9.0)),
                CornerRadius::same(1),
                stroke,
                egui::StrokeKind::Inside,
            );
            painter.line_segment(
                [
                    center + Vec2::new(-6.0, -3.5),
                    center + Vec2::new(6.0, -3.5),
                ],
                stroke,
            );
            painter.line_segment(
                [
                    center + Vec2::new(-2.0, -6.0),
                    center + Vec2::new(2.0, -6.0),
                ],
                stroke,
            );
        }
        Glyph::Folder => {
            painter.add(egui::Shape::line(
                vec![
                    center + Vec2::new(-7.0, 4.5),
                    center + Vec2::new(-7.0, -4.5),
                    center + Vec2::new(-1.5, -4.5),
                    center + Vec2::new(0.5, -2.0),
                    center + Vec2::new(7.0, -2.0),
                    center + Vec2::new(7.0, 4.5),
                    center + Vec2::new(-7.0, 4.5),
                ],
                stroke,
            ));
        }
        Glyph::Search => {
            painter.circle_stroke(center + Vec2::new(-1.5, -1.5), 5.0, stroke);
            painter.line_segment(
                [
                    center + Vec2::new(2.2, 2.2),
                    center + Vec2::new(6.5, 6.5),
                ],
                stroke,
            );
        }
        Glyph::Ping => {
            painter.add(egui::Shape::line(
                vec![
                    center + Vec2::new(-7.0, 0.0),
                    center + Vec2::new(-3.0, 0.0),
                    center + Vec2::new(-1.0, -5.0),
                    center + Vec2::new(1.5, 5.0),
                    center + Vec2::new(3.5, 0.0),
                    center + Vec2::new(7.0, 0.0),
                ],
                stroke,
            ));
        }
        Glyph::Power => {
            painter.circle_stroke(center, 6.0, stroke);
            painter.line_segment(
                [
                    center + Vec2::new(0.0, -8.0),
                    center + Vec2::new(0.0, -1.0),
                ],
                stroke,
            );
        }
        Glyph::Close => {
            painter.line_segment(
                [
                    center + Vec2::new(-4.5, -4.5),
                    center + Vec2::new(4.5, 4.5),
                ],
                stroke,
            );
            painter.line_segment(
                [
                    center + Vec2::new(4.5, -4.5),
                    center + Vec2::new(-4.5, 4.5),
                ],
                stroke,
            );
        }
        Glyph::ArrowUp => {
            painter.line_segment(
                [
                    center + Vec2::new(0.0, 6.0),
                    center + Vec2::new(0.0, -6.0),
                ],
                stroke,
            );
            painter.add(egui::Shape::convex_polygon(
                vec![
                    center + Vec2::new(-4.0, -2.0),
                    center + Vec2::new(0.0, -6.5),
                    center + Vec2::new(4.0, -2.0),
                ],
                color,
                Stroke::NONE,
            ));
        }
        Glyph::ArrowDown => {
            painter.line_segment(
                [
                    center + Vec2::new(0.0, -6.0),
                    center + Vec2::new(0.0, 6.0),
                ],
                stroke,
            );
            painter.add(egui::Shape::convex_polygon(
                vec![
                    center + Vec2::new(-4.0, 2.0),
                    center + Vec2::new(0.0, 6.5),
                    center + Vec2::new(4.0, 2.0),
                ],
                color,
                Stroke::NONE,
            ));
        }
        Glyph::Filter => {
            painter.add(egui::Shape::line(
                vec![
                    center + Vec2::new(-6.5, -4.0),
                    center + Vec2::new(6.5, -4.0),
                    center + Vec2::new(1.5, 0.5),
                    center + Vec2::new(1.5, 5.0),
                    center + Vec2::new(-1.5, 3.0),
                    center + Vec2::new(-1.5, 0.5),
                ],
                stroke,
            ));
        }
        Glyph::Pencil => {
            painter.add(egui::Shape::line(
                vec![
                    center + Vec2::new(-5.0, 5.0),
                    center + Vec2::new(-3.5, 1.5),
                    center + Vec2::new(3.5, -5.5),
                    center + Vec2::new(5.5, -3.5),
                    center + Vec2::new(-1.5, 3.5),
                    center + Vec2::new(-5.0, 5.0),
                ],
                stroke,
            ));
        }
        Glyph::Copy => {
            painter.rect_stroke(
                Rect::from_min_size(
                    center + Vec2::new(-6.0, -6.0),
                    Vec2::new(8.0, 8.0),
                ),
                CornerRadius::same(1),
                stroke,
                egui::StrokeKind::Inside,
            );
            painter.rect_stroke(
                Rect::from_min_size(
                    center + Vec2::new(-2.0, -2.0),
                    Vec2::new(8.0, 8.0),
                ),
                CornerRadius::same(1),
                stroke,
                egui::StrokeKind::Inside,
            );
        }
    }
}

pub fn lerp_color(from: Color32, to: Color32, t: f32) -> Color32 {
    let channel = |a: u8, b: u8| (a as f32 + (b as f32 - a as f32) * t).round() as u8;
    Color32::from_rgba_unmultiplied(
        channel(from.r(), to.r()),
        channel(from.g(), to.g()),
        channel(from.b(), to.b()),
        channel(from.a(), to.a()),
    )
}

/// A vertical gradient painted straight onto the current layer.
pub fn paint_gradient(ui: &Ui, rect: Rect, top: Color32, bottom: Color32) {
    let mut mesh = egui::Mesh::default();
    mesh.colored_vertex(rect.left_top(), top);
    mesh.colored_vertex(rect.right_top(), top);
    mesh.colored_vertex(rect.left_bottom(), bottom);
    mesh.colored_vertex(rect.right_bottom(), bottom);
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(1, 3, 2);
    ui.painter().add(egui::Shape::mesh(mesh));
}

/// Deterministic snowflakes for the New Year layer. Positions are derived from
/// the index, so snapshots do not depend on a random source.
pub fn paint_snow(ui: &Ui, rect: Rect, color: Color32, time: f32) {
    let painter = ui.painter();
    let cols = 34;
    for index in 0..cols {
        let seed = index as f32 * 37.0;
        let x = rect.left() + ((seed * 13.37) % rect.width());
        let drift = ((seed + time * 12.0) % 1.0) * rect.height();
        let y = rect.top() + (seed * 7.13 + drift) % rect.height();
        let radius = 1.0 + (seed % 2.0);
        painter.circle_filled(
            egui::pos2(x, y),
            radius,
            color.gamma_multiply(0.35 + (seed % 5.0) * 0.1),
        );
    }
}

/// Thin garland line with evenly spaced "bulbs".
pub fn paint_garland(ui: &Ui, rect: Rect, accent: Color32, time: f32) {
    let painter = ui.painter();
    let y = rect.top() + 6.0;
    let mut points = Vec::new();
    let steps = 60;
    for step in 0..=steps {
        let t = step as f32 / steps as f32;
        let x = rect.left() + rect.width() * t;
        let sag = (t * std::f32::consts::PI).sin() * 10.0;
        points.push(egui::pos2(x, y + sag));
    }
    painter.add(egui::Shape::line(
        points.clone(),
        Stroke::new(1.5, accent.gamma_multiply(0.55)),
    ));
    for (index, point) in points.iter().enumerate() {
        if index % 5 != 0 {
            continue;
        }
        let pulse = 0.55 + 0.45 * ((time * 1.6 + index as f32).sin() * 0.5 + 0.5);
        painter.circle_filled(*point, 2.6, accent.gamma_multiply(pulse));
    }
}
