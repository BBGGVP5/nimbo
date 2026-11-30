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
        .show(ui, add)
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
                    let text = RichText::new(*label).size(12.5).color(if active {
                        theme.palette.on_accent()
                    } else {
                        theme.palette.text_secondary
                    });
                    let button = egui::Button::new(text)
                        .fill(if active {
                            theme.palette.accent
                        } else {
                            Color32::TRANSPARENT
                        })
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
