//! Small, theme-aware building blocks used by every screen.

use eframe::egui::{self, Color32, CornerRadius, Margin, Rect, RichText, Sense, Stroke, Ui, Vec2};

use crate::model::ToastKind;
use crate::theme::{display_family, Theme};

pub fn card<R>(ui: &mut Ui, theme: &Theme, add: impl FnOnce(&mut Ui) -> R) -> R {
    // React `.universal-surface`: surface fill, 1 px border, radius 18.
    egui::Frame::new()
        .fill(theme.palette.surface)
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

pub fn heading(ui: &mut Ui, theme: &Theme, text: &str) {
    ui.label(
        RichText::new(text)
            .size(20.0)
            .color(theme.palette.text)
            .family(display_family()),
    );
}

pub fn muted(ui: &mut Ui, theme: &Theme, text: &str) {
    ui.label(
        RichText::new(text)
            .size(12.5)
            .color(theme.palette.text_secondary),
    );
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
    // React `.signal-btn--primary`: 44 px, radius 12, 13 px / 700.
    let button = egui::Button::new(
        RichText::new(text)
            .font(crate::theme::sans(13.0, 700))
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
    .min_size(Vec2::new(0.0, 44.0));

    let mut response = ui.add_enabled(enabled, button);
    if enabled && response.hovered() {
        response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
    }
    response
}

pub fn secondary_button(ui: &mut Ui, theme: &Theme, text: &str) -> egui::Response {
    let button = egui::Button::new(RichText::new(text).size(13.0).color(theme.palette.text))
        .fill(theme.palette.control)
        .stroke(Stroke::new(1.0, theme.palette.border))
        .corner_radius(CornerRadius::same(11))
        .min_size(Vec2::new(0.0, 34.0));
    ui.add(button)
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

pub fn toast_color(theme: &Theme, kind: ToastKind) -> Color32 {
    match kind {
        ToastKind::Info => theme.palette.accent,
        ToastKind::Success => {
            if theme.dark {
                Color32::from_rgb(0x5d, 0xd9, 0xa1)
            } else {
                theme.palette.green
            }
        }
        ToastKind::Error => {
            if theme.dark {
                Color32::from_rgb(0xff, 0x7a, 0x7a)
            } else {
                theme.palette.red
            }
        }
    }
}

pub fn toast_icon_id(kind: ToastKind) -> &'static str {
    match kind {
        ToastKind::Info => "notif-info",
        ToastKind::Success => "notif-success",
        ToastKind::Error => "78970f4f",
    }
}

/// Shared `.universal-dialog` modal shell (`statistics.rs` / React `Dialog`):
/// 20 px radius card on a 60% black scrim, 18 px SemiBold header with × button,
/// hairline divider, and 20 px body padding.
pub fn universal_dialog(
    ctx: &egui::Context,
    id: &str,
    theme: &Theme,
    title: &str,
    max_width: f32,
    add_body: impl FnOnce(&mut Ui, &mut bool),
) -> bool {
    let width = (ctx.content_rect().width() - 32.0).clamp(260.0, max_width);
    let mut close = false;
    let modal = egui::Modal::new(egui::Id::unique(("nimbo-dialog", id)))
        .backdrop_color(Color32::from_black_alpha(153))
        .frame(
            egui::Frame::new()
                .fill(theme.palette.surface)
                .stroke(Stroke::new(1.0, theme.palette.border))
                .corner_radius(CornerRadius::same(20)),
        )
        .show(ctx, |ui| {
            ui.set_width(width);
            ui.set_max_width(width);
            ui.spacing_mut().item_spacing = Vec2::ZERO;
            egui::Frame::new()
                .inner_margin(Margin::symmetric(20, 16))
                .show(ui, |ui| {
                    ui.set_width(width - 40.0);
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(title)
                                .font(crate::theme::sans(18.0, 600))
                                .color(theme.palette.text),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let (x_rect, x_resp) =
                                ui.allocate_exact_size(Vec2::splat(36.0), Sense::click());
                            if x_resp.hovered() {
                                ui.painter().rect(
                                    x_rect,
                                    CornerRadius::same(10),
                                    theme.palette.surface_strong,
                                    Stroke::new(1.0, theme.palette.border),
                                    egui::StrokeKind::Inside,
                                );
                                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                            }
                            let x_galley = ui.painter().layout_no_wrap(
                                "×".into(),
                                crate::theme::sans(18.0, 500),
                                if x_resp.hovered() {
                                    theme.palette.text
                                } else {
                                    theme.palette.text_secondary
                                },
                            );
                            ui.painter().galley(
                                x_rect.center() - x_galley.size() / 2.0,
                                x_galley,
                                theme.palette.text,
                            );
                            if x_resp.clicked() {
                                close = true;
                            }
                        });
                    });
                });
            let (line_rect, _) = ui.allocate_exact_size(Vec2::new(width, 1.0), Sense::hover());
            ui.painter()
                .rect_filled(line_rect, CornerRadius::ZERO, theme.palette.border);
            egui::Frame::new()
                .inner_margin(Margin::same(20))
                .show(ui, |ui| {
                    ui.set_width(width - 40.0);
                    ui.spacing_mut().item_spacing = egui::vec2(10.0, 10.0);
                    add_body(ui, &mut close);
                });
        });
    if modal.should_close() {
        close = true;
    }
    close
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

/// Three-stop vertical gradient matching `themes/new-year.json` (`gradient[0..3]`).
pub fn paint_gradient_3(ui: &Ui, rect: Rect, stops: [Color32; 3]) {
    let mid_y = rect.top() + rect.height() * 0.45;
    let mut mesh = egui::Mesh::default();
    mesh.colored_vertex(rect.left_top(), stops[0]);
    mesh.colored_vertex(rect.right_top(), stops[0]);
    mesh.colored_vertex(egui::pos2(rect.left(), mid_y), stops[1]);
    mesh.colored_vertex(egui::pos2(rect.right(), mid_y), stops[1]);
    mesh.colored_vertex(rect.left_bottom(), stops[2]);
    mesh.colored_vertex(rect.right_bottom(), stops[2]);
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(1, 3, 2);
    mesh.add_triangle(2, 3, 4);
    mesh.add_triangle(3, 5, 4);
    ui.painter().add(egui::Shape::mesh(mesh));
}

/// Soft top-center ambient glow for the New Year backdrop (`styles.css` 50% 0 radial).
pub fn paint_top_glow(ui: &Ui, rect: Rect, accent: Color32) {
    let painter = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
    let center = egui::pos2(rect.center().x, rect.top());
    let rx = rect.width() * 0.54;
    let ry = rect.height() * 0.48;
    let mut mesh = egui::Mesh::default();
    mesh.colored_vertex(center, accent.gamma_multiply(0.11));
    let segments = 32;
    for step in 0..=segments {
        let angle = step as f32 / segments as f32 * std::f32::consts::PI;
        mesh.colored_vertex(
            egui::pos2(center.x + angle.cos() * rx, center.y + angle.sin() * ry),
            Color32::TRANSPARENT,
        );
    }
    for step in 0..segments {
        mesh.add_triangle(0, step + 1, step + 2);
    }
    painter.add(egui::Shape::mesh(mesh));
}

fn seasonal_noise(index: usize, salt: usize) -> f32 {
    let x = (index as f32 * 12.9898 + salt as f32 * 78.233).sin() * 43_758.547;
    x - x.floor()
}

fn snow_y_norm(index: usize, time: f32) -> f32 {
    let base_y = seasonal_noise(index, 22);
    let speed = 0.022 + seasonal_noise(index, 33) * 0.038;
    (base_y + time * speed).rem_euclid(1.0)
}

/// Deterministic smoothly falling delicate snowflakes with gentle horizontal sway.
pub fn paint_snow(ui: &Ui, rect: Rect, color: Color32, time: f32) {
    if rect.width() <= 0.0 || rect.height() <= 0.0 {
        return;
    }
    let painter = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
    let count = ((rect.width() * rect.height()) / 20_000.0)
        .round()
        .clamp(22.0, 44.0) as usize;
    let light_snow_tint = color.r() <= 160 || color.g() <= 160;
    for index in 0..count {
        let base_x = seasonal_noise(index, 11);
        let y_norm = snow_y_norm(index, time);
        let depth = seasonal_noise(index, 77);
        let sway_speed = 0.42 + seasonal_noise(index, 44) * 0.48;
        let sway_phase = seasonal_noise(index, 55) * std::f32::consts::TAU;
        let sway_amp = 4.0 + seasonal_noise(index, 66) * 9.0;
        let x =
            rect.left() + base_x * rect.width() + (time * sway_speed + sway_phase).sin() * sway_amp;
        let y = rect.top() + y_norm * rect.height();
        let radius = 0.85 + depth * 1.15;
        let alpha = if light_snow_tint {
            0.16 + seasonal_noise(index, 88) * 0.22
        } else {
            0.22 + seasonal_noise(index, 88) * 0.36
        };
        let pos = egui::pos2(x, y);
        if depth > 0.55 {
            painter.circle_filled(pos, radius * 2.1, color.gamma_multiply(alpha * 0.28));
        }
        painter.circle_filled(pos, radius, color.gamma_multiply(alpha));
    }

    // Foreground rotating 6-point crystal snowflakes.
    let crystal_count = ((rect.width() * rect.height()) / 75_000.0)
        .round()
        .clamp(8.0, 14.0) as usize;
    for idx in 0..crystal_count {
        let base_x = seasonal_noise(idx + 100, 13);
        let speed = 0.025 + seasonal_noise(idx + 100, 29) * 0.032;
        let y_norm = (seasonal_noise(idx + 100, 19) + time * speed).rem_euclid(1.0);
        let sway = (time * 0.65 + seasonal_noise(idx + 100, 37) * std::f32::consts::TAU).sin() * 14.0;
        let cx = rect.left() + base_x * rect.width() + sway;
        let cy = rect.top() + y_norm * rect.height();
        let r = 3.8 + seasonal_noise(idx + 100, 53) * 3.4;
        let spin = time * (0.28 + seasonal_noise(idx + 100, 59) * 0.38)
            + seasonal_noise(idx + 100, 61) * std::f32::consts::TAU;
        let alpha = if light_snow_tint { 0.24 } else { 0.38 };
        paint_crystal_snowflake(&painter, egui::pos2(cx, cy), r, spin, color.gamma_multiply(alpha));
    }
}

fn paint_crystal_snowflake(
    painter: &egui::Painter,
    center: egui::Pos2,
    radius: f32,
    rotation: f32,
    color: Color32,
) {
    let stroke = Stroke::new((radius * 0.17).clamp(0.8, 1.4), color);
    let barb_stroke = Stroke::new((radius * 0.13).clamp(0.7, 1.1), color);
    for arm in 0..6 {
        let a = rotation + arm as f32 * (std::f32::consts::PI / 3.0);
        let dx = a.cos();
        let dy = a.sin();
        let tip = egui::pos2(center.x + dx * radius, center.y + dy * radius);
        painter.line_segment([center, tip], stroke);
        let mid = egui::pos2(center.x + dx * radius * 0.60, center.y + dy * radius * 0.60);
        let barb = radius * 0.34;
        for side in [-0.58_f32, 0.58_f32] {
            let ba = a + side;
            painter.line_segment(
                [mid, egui::pos2(mid.x + ba.cos() * barb, mid.y + ba.sin() * barb)],
                barb_stroke,
            );
        }
    }
}

/// Layered festive winter pine trees along the bottom corners with frosted tips and tiny ornaments.
pub fn paint_pine_trees(ui: &Ui, rect: Rect, dark: bool, time: f32) {
    if rect.width() <= 0.0 || rect.height() <= 0.0 {
        return;
    }
    let painter = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
    let back = if dark {
        Color32::from_rgba_unmultiplied(0x15, 0x26, 0x1d, 155)
    } else {
        Color32::from_rgba_unmultiplied(0x1e, 0x4c, 0x35, 34)
    };
    let front = if dark {
        Color32::from_rgba_unmultiplied(0x1d, 0x33, 0x28, 180)
    } else {
        Color32::from_rgba_unmultiplied(0x17, 0x43, 0x2d, 48)
    };
    let cap = if dark {
        Color32::from_rgba_unmultiplied(0xf8, 0xf5, 0xee, 42)
    } else {
        Color32::from_rgba_unmultiplied(0xff, 0xff, 0xff, 115)
    };
    let ornaments = [
        Color32::from_rgb(0xf2, 0xc9, 0x6b),
        Color32::from_rgb(0xe5, 0x48, 0x4d),
        Color32::from_rgb(0x4a, 0xde, 0x80),
    ];
    let trees: [(f32, f32, f32); 4] = [
        (0.05, 112.0, 44.0),
        (0.12, 76.0, 31.0),
        (0.89, 82.0, 33.0),
        (0.95, 118.0, 46.0),
    ];
    for (idx, (x_norm, tree_h, half_w)) in trees.iter().enumerate() {
        let bx = rect.left() + rect.width() * *x_norm;
        let by = rect.bottom();
        let fill = if idx == 0 || idx == 3 { front } else { back };
        for tier in 0..3 {
            let t = tier as f32;
            let top = by - tree_h * (1.0 - t * 0.25);
            let bot = by - tree_h * (0.46 - t * 0.23);
            let hw = half_w * (0.48 + t * 0.28);
            painter.add(egui::Shape::convex_polygon(
                vec![
                    egui::pos2(bx, top),
                    egui::pos2(bx + hw, bot),
                    egui::pos2(bx - hw, bot),
                ],
                fill,
                Stroke::NONE,
            ));
            if tier == 0 {
                let cap_bot = top + (bot - top) * 0.36;
                painter.add(egui::Shape::convex_polygon(
                    vec![
                        egui::pos2(bx, top),
                        egui::pos2(bx + hw * 0.42, cap_bot),
                        egui::pos2(bx - hw * 0.42, cap_bot),
                    ],
                    cap,
                    Stroke::NONE,
                ));
            }
        }
        if idx == 0 || idx == 3 {
            let star = egui::pos2(bx, by - tree_h - 2.0);
            painter.circle_filled(star, 5.5, Color32::from_rgb(0xf2, 0xc9, 0x6b).gamma_multiply(0.28));
            painter.circle_filled(star, 2.2, Color32::from_rgb(0xf2, 0xc9, 0x6b).gamma_multiply(0.88));
            let pulse = 0.62 + 0.38 * ((time * 1.1 + idx as f32 * 1.5).sin() * 0.5 + 0.5);
            painter.circle_filled(
                egui::pos2(bx - half_w * 0.26, by - tree_h * 0.42),
                2.1,
                ornaments[idx % ornaments.len()].gamma_multiply(0.70 * pulse),
            );
            painter.circle_filled(
                egui::pos2(bx + half_w * 0.30, by - tree_h * 0.22),
                2.1,
                ornaments[(idx + 1) % ornaments.len()].gamma_multiply(0.65 * (1.2 - pulse * 0.4)),
            );
        }
    }
}

/// Cute tilted Santa hat perched on top of a brand emblem rect.
pub fn paint_santa_hat(ui: &Ui, mark: Rect) {
    let painter = ui.painter();
    let w = mark.width();
    let base_l = egui::pos2(mark.left() - w * 0.10, mark.top() + 3.0);
    let base_r = egui::pos2(mark.left() + w * 0.62, mark.top() - 2.0);
    let peak = egui::pos2(mark.left() + w * 0.16, mark.top() - 13.5);
    let tip = egui::pos2(mark.left() + w * 0.72, mark.top() - 10.0);
    // Crimson cap (two convex triangles to form a gentle curved droop)
    let crimson = Color32::from_rgb(0xdc, 0x35, 0x45);
    painter.add(egui::Shape::convex_polygon(
        vec![base_l, peak, base_r],
        crimson,
        Stroke::NONE,
    ));
    painter.add(egui::Shape::convex_polygon(
        vec![peak, tip, egui::pos2((base_r.x + tip.x) * 0.52, (base_r.y + tip.y) * 0.52)],
        crimson,
        Stroke::NONE,
    ));
    // Fluffy white brim
    let snow = Color32::from_rgb(0xf8, 0xf5, 0xee);
    painter.line_segment([base_l, base_r], Stroke::new(4.2, snow));
    painter.circle_filled(base_l, 2.2, snow);
    painter.circle_filled(base_r, 2.2, snow);
    // White pom-pom
    painter.circle_filled(tip, 3.0, snow);
}

fn paint_garland_bulb(
    painter: &egui::Painter,
    pos: egui::Pos2,
    color: Color32,
    radius: f32,
    seed: usize,
    time: f32,
) {
    let speed = 0.75 + seasonal_noise(seed, 3) * 0.65;
    let phase = seasonal_noise(seed, 4) * std::f32::consts::TAU;
    let pulse = 0.70 + 0.30 * ((time * speed + phase).sin() * 0.5 + 0.5);
    painter.circle_filled(pos, radius * 2.9, color.gamma_multiply(0.19 * pulse));
    painter.circle_filled(pos, radius, color.gamma_multiply(0.92 * pulse));
}

/// Delicate draped pine-cord garland with warm festive bulbs (gold, crimson, emerald, ivory).
pub fn paint_garland(ui: &Ui, rect: Rect, gold: Color32, crimson: Color32, time: f32) {
    if rect.width() <= 0.0 || rect.height() <= 0.0 {
        return;
    }
    let painter = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
    let arch_w = 104.0_f32;
    let arch_count = ((rect.width() / arch_w).ceil() as usize).max(1);
    let step_w = rect.width() / arch_count as f32;
    let top_y = rect.top() + 1.0;
    let sag = (rect.height() * 0.46).clamp(6.5, 11.0);
    let wire_color = Color32::from_rgba_unmultiplied(0x3e, 0x59, 0x4a, 165);
    let palette = [
        gold,
        crimson,
        Color32::from_rgb(0x4a, 0xde, 0x80),
        Color32::from_rgb(0xff, 0xf3, 0xd6),
    ];

    let samples = arch_count * 12;
    let mut wire_pts = Vec::with_capacity(samples + 1);
    for i in 0..=samples {
        let arch_pos = (i % 12) as f32 / 12.0;
        let f = if i == samples { 0.0 } else { arch_pos };
        let x = rect.left() + (i as f32 / samples as f32) * rect.width();
        let drop = (std::f32::consts::PI * f).sin() * sag;
        wire_pts.push(egui::pos2(x, top_y + drop));
    }
    painter.add(egui::Shape::line(wire_pts, Stroke::new(1.3, wire_color)));

    for k in 0..arch_count {
        for (slot, frac) in [(0usize, 0.25_f32), (1, 0.50), (2, 0.75)] {
            let bx = rect.left() + (k as f32 + frac) * step_w;
            let by = top_y + (std::f32::consts::PI * frac).sin() * sag + 1.2;
            let seed = k * 3 + slot;
            let r = if slot == 1 { 2.2 } else { 1.65 };
            paint_garland_bulb(&painter, egui::pos2(bx, by), palette[seed % palette.len()], r, seed, time);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::snow_y_norm;

    #[test]
    fn snow_drifts_slowly_without_frame_teleporting() {
        let dt = 0.033;
        for index in 0..64 {
            let y0 = snow_y_norm(index, 1.0);
            let y1 = snow_y_norm(index, 1.0 + dt);
            let delta = (y1 - y0).rem_euclid(1.0);
            assert!(
                delta > 0.0 && delta < 0.01,
                "flake {index} jumped by {delta} screen heights in {dt}s"
            );
        }
    }
}
