//! Small, theme-aware building blocks used by every screen.

use eframe::egui::{self, Color32, CornerRadius, Margin, Rect, RichText, Sense, Stroke, Ui, Vec2};

use crate::model::ToastKind;
use crate::theme::{display_family, Theme};

/// Corner brackets point outwards when expanding, inwards when restoring.
pub fn expand_button(ui: &mut Ui, theme: &Theme, expanded: bool, label: &str) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(34.0), Sense::click());
    let response = response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(label);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label));
    let p = theme.palette;
    if response.hovered() || expanded {
        ui.painter()
            .rect_filled(rect, CornerRadius::same(9), p.surface_strong);
    }
    let stroke = Stroke::new(
        1.7,
        if response.hovered() {
            p.text
        } else {
            p.text_secondary
        },
    );
    for x in [-1.0, 1.0] {
        for y in [-1.0, 1.0] {
            let corner = rect.center() + egui::vec2(x, y) * if expanded { 2.5 } else { 7.0 };
            let length = if expanded { 5.0 } else { -5.0 };
            ui.painter()
                .line_segment([corner, corner + egui::vec2(x * length, 0.0)], stroke);
            ui.painter()
                .line_segment([corner, corner + egui::vec2(0.0, y * length)], stroke);
        }
    }
    response
}

pub fn card<R>(ui: &mut Ui, theme: &Theme, add: impl FnOnce(&mut Ui) -> R) -> R {
    // React `.universal-surface`: surface fill, 1 px border, radius 18.
    let resp = egui::Frame::new()
        .fill(theme.palette.surface)
        .stroke(Stroke::new(1.0, theme.palette.border))
        .corner_radius(CornerRadius::same(18))
        .inner_margin(Margin::same(18))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            add(ui)
        });
    paint_brushable_snow_cap(ui, theme, resp.response.id, resp.response.rect, 18.0);
    resp.inner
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
        crate::glass::highlight(ui, &response, theme, 12);
        response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
    }
    paint_brushable_snow_cap(ui, theme, response.id, response.rect, 12.0);
    response
}

pub fn secondary_button(ui: &mut Ui, theme: &Theme, text: &str) -> egui::Response {
    let button = egui::Button::new(RichText::new(text).size(13.0).color(theme.palette.text))
        .fill(theme.palette.control)
        .stroke(Stroke::new(1.0, theme.palette.border))
        .corner_radius(CornerRadius::same(11))
        .min_size(Vec2::new(0.0, 34.0));
    let response = ui.add(button);
    crate::glass::highlight(ui, &response, theme, 11);
    paint_brushable_snow_cap(ui, theme, response.id, response.rect, 11.0);
    response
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
    let width = (ctx.content_rect().width() - 32.0).clamp(260.0, max_width.max(260.0));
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
    let speed = 0.048 + seasonal_noise(index, 33) * 0.072;
    (base_y + time * speed).rem_euclid(1.0)
}

/// Deterministic brisk snowfall with soft bokeh flakes, rotating 6-point crystals,
/// and subtle cursor wind deflection.
pub fn paint_snow(ui: &Ui, rect: Rect, color: Color32, time: f32) {
    if rect.width() <= 0.0 || rect.height() <= 0.0 {
        return;
    }
    let painter = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
    let pointer = ui.ctx().pointer_latest_pos();
    let count = ((rect.width() * rect.height()) / 9_000.0)
        .round()
        .clamp(48.0, 108.0) as usize;
    let light_snow_tint = color.r() <= 160 || color.g() <= 160;
    for index in 0..count {
        let base_x = seasonal_noise(index, 11);
        let y_norm = snow_y_norm(index, time);
        let depth = seasonal_noise(index, 77);
        let sway_speed = 0.62 + seasonal_noise(index, 44) * 0.68;
        let sway_phase = seasonal_noise(index, 55) * std::f32::consts::TAU;
        let sway_amp = 5.0 + seasonal_noise(index, 66) * 11.0;
        let mut x =
            rect.left() + base_x * rect.width() + (time * sway_speed + sway_phase).sin() * sway_amp;
        let mut y = rect.top() + y_norm * rect.height();
        if let Some(p) = pointer {
            let d = egui::vec2(x - p.x, y - p.y);
            let dist = d.length();
            if dist > 1.0 && dist < 76.0 {
                let push = (1.0 - dist / 76.0).powi(2) * 18.0;
                x += (d.x / dist) * push;
                y += (d.y / dist) * push * 0.5;
            }
        }
        let radius = 0.95 + depth * 1.35;
        let alpha = if light_snow_tint {
            0.20 + seasonal_noise(index, 88) * 0.24
        } else {
            0.26 + seasonal_noise(index, 88) * 0.42
        };
        let pos = egui::pos2(x, y);
        if depth > 0.52 {
            painter.circle_filled(pos, radius * 2.15, color.gamma_multiply(alpha * 0.28));
        }
        painter.circle_filled(pos, radius, color.gamma_multiply(alpha));
    }

    // Foreground rotating 6-point crystal snowflakes.
    let crystal_count = ((rect.width() * rect.height()) / 36_000.0)
        .round()
        .clamp(16.0, 28.0) as usize;
    for idx in 0..crystal_count {
        let base_x = seasonal_noise(idx + 100, 13);
        let speed = 0.056 + seasonal_noise(idx + 100, 29) * 0.068;
        let y_norm = (seasonal_noise(idx + 100, 19) + time * speed).rem_euclid(1.0);
        let sway =
            (time * 0.92 + seasonal_noise(idx + 100, 37) * std::f32::consts::TAU).sin() * 16.0;
        let cx = rect.left() + base_x * rect.width() + sway;
        let cy = rect.top() + y_norm * rect.height();
        let r = 4.0 + seasonal_noise(idx + 100, 53) * 3.6;
        let spin = time * (0.45 + seasonal_noise(idx + 100, 59) * 0.52)
            + seasonal_noise(idx + 100, 61) * std::f32::consts::TAU;
        let alpha = if light_snow_tint { 0.28 } else { 0.44 };
        paint_crystal_snowflake(
            &painter,
            egui::pos2(cx, cy),
            r,
            spin,
            color.gamma_multiply(alpha),
        );
    }
}

const SNOW_CAP_SEGS: usize = 28;
const SNOW_CAP_COLS: usize = SNOW_CAP_SEGS + 1;
const SNOW_PUFF_SLOTS: usize = 20;

#[derive(Clone, Copy, Default)]
struct SnowPuffParticle {
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    age: f32,
    life: f32,
    radius: f32,
}

#[derive(Clone, Copy)]
struct SnowCapState {
    buckets: [f32; SNOW_CAP_COLS],
    last_time: f64,
    last_brush_time: f64,
    last_pointer: Option<egui::Pos2>,
    particles: [SnowPuffParticle; SNOW_PUFF_SLOTS],
    next_particle: usize,
}

impl Default for SnowCapState {
    fn default() -> Self {
        Self {
            buckets: [1.0; SNOW_CAP_COLS],
            last_time: 0.0,
            last_brush_time: -10.0,
            last_pointer: None,
            particles: [SnowPuffParticle::default(); SNOW_PUFF_SLOTS],
            next_particle: 0,
        }
    }
}

/// Locally wipes snow buckets swept by `[from_x, to_x]` within `radius_px`, returning
/// the total amount of snow removed (so particles only spawn where snow actually existed).
fn brush_snow_buckets(
    buckets: &mut [f32; SNOW_CAP_COLS],
    x0: f32,
    x1: f32,
    from_x: f32,
    to_x: f32,
    radius_px: f32,
    strength: f32,
) -> f32 {
    let span = (x1 - x0).max(1.0);
    let seg_min = from_x.min(to_x);
    let seg_max = from_x.max(to_x);
    let mut cleared_total = 0.0_f32;
    for (i, slot) in buckets.iter_mut().enumerate() {
        let vx = x0 + span * (i as f32 / SNOW_CAP_SEGS as f32);
        let dist = if vx < seg_min {
            seg_min - vx
        } else if vx > seg_max {
            vx - seg_max
        } else {
            0.0
        };
        if dist < radius_px && *slot > 0.001 {
            let falloff = (1.0 - dist / radius_px).powf(1.45);
            let drop = (*slot * falloff * strength).min(*slot);
            *slot = (*slot - drop).max(0.0);
            cleared_total += drop;
        }
    }
    cleared_total
}

/// Interactive snow drift cap along the top rim of buttons & cards in New Year theme.
/// Moving the cursor across the top rim gradually brushes away only the snow along the
/// cursor path with localized sparkling flakes, and cleared spots slowly refill over ~18s.
pub fn paint_brushable_snow_cap(
    ui: &Ui,
    theme: &Theme,
    id: egui::Id,
    rect: Rect,
    corner_radius: f32,
) {
    if !theme.seasonal || rect.width() < 46.0 || rect.height() < 22.0 {
        return;
    }
    let inset = (corner_radius * 0.55).clamp(5.0, 14.0);
    let x0 = rect.left() + inset;
    let x1 = rect.right() - inset;
    if x1 <= x0 + 16.0 {
        return;
    }

    let state_id = id.with("nimbo-snow-cap-v2");
    let now = ui.input(|i| i.time);
    let pointer = ui.ctx().pointer_latest_pos();
    let clicked_here =
        pointer.is_some_and(|p| rect.contains(p)) && ui.input(|i| i.pointer.primary_pressed());

    let mut st: SnowCapState = ui.data(|d| d.get_temp(state_id)).unwrap_or_default();
    let dt = if st.last_time > 0.0 {
        (now - st.last_time).clamp(0.0, 0.1) as f32
    } else {
        0.0
    };
    st.last_time = now;

    // Advance active particles
    let mut has_active_particles = false;
    if dt > 0.0 {
        for pt in &mut st.particles {
            if pt.life > 0.0 {
                pt.age += dt;
                if pt.age >= pt.life {
                    pt.life = 0.0;
                } else {
                    pt.x += pt.vx * dt;
                    pt.y += pt.vy * dt;
                    pt.vy += 170.0 * dt;
                    pt.vx *= (1.0 - 1.4 * dt).max(0.0);
                    has_active_particles = true;
                }
            }
        }
    } else {
        has_active_particles = st.particles.iter().any(|pt| pt.life > 0.0);
    }

    let spawn_flakes =
        |st: &mut SnowCapState, origin_x: f32, origin_y: f32, dir_x: f32, count: usize| {
            for k in 0..count {
                let slot = st.next_particle % SNOW_PUFF_SLOTS;
                st.next_particle = st.next_particle.wrapping_add(1);
                let n1 = seasonal_noise(slot + k * 7, 17);
                let n2 = seasonal_noise(slot + k * 11, 23);
                let n3 = seasonal_noise(slot + k * 13, 31);
                let ang = (n1 - 0.5) * 2.2 - std::f32::consts::FRAC_PI_2;
                let spd = 22.0 + n2 * 40.0;
                st.particles[slot] = SnowPuffParticle {
                    x: origin_x + (n3 - 0.5) * 10.0,
                    y: origin_y,
                    vx: ang.cos() * spd + dir_x * 4.2,
                    vy: ang.sin() * spd * 0.65 - 10.0,
                    age: 0.0,
                    life: 0.45 + n2 * 0.30,
                    radius: 1.3 + n3 * 1.7,
                };
            }
        };

    // Top snow rim hit zone (purely passive — never intercepts clicks or drags)
    let brush_zone = Rect::from_min_max(
        egui::pos2(rect.left() - 4.0, rect.top() - 9.0),
        egui::pos2(rect.right() + 4.0, (rect.top() + 20.0).min(rect.bottom())),
    );
    let mut brushed = false;
    if let Some(p) = pointer {
        if clicked_here {
            let cleared = brush_snow_buckets(&mut st.buckets, x0, x1, p.x, p.x, 22.0, 0.78);
            if cleared > 0.06 {
                spawn_flakes(&mut st, p.x.clamp(x0, x1), rect.top() + 1.0, 0.0, 5);
                st.last_brush_time = now;
                brushed = true;
                has_active_particles = true;
            }
        }
        if brush_zone.contains(p) {
            if let Some(prev) = st.last_pointer {
                let delta = p - prev;
                let dist = delta.length();
                if dist > 1.5 {
                    let strength = (dist / 14.0).clamp(0.30, 0.92);
                    let cleared =
                        brush_snow_buckets(&mut st.buckets, x0, x1, prev.x, p.x, 22.0, strength);
                    if cleared > 0.04 {
                        let count = (2 + (cleared * 2.5) as usize).min(5);
                        spawn_flakes(
                            &mut st,
                            p.x.clamp(x0, x1),
                            rect.top() + 1.0,
                            delta.x.clamp(-24.0, 24.0),
                            count,
                        );
                        st.last_brush_time = now;
                        brushed = true;
                        has_active_particles = true;
                    }
                }
            }
            st.last_pointer = Some(p);
        } else {
            st.last_pointer = None;
        }
    } else {
        st.last_pointer = None;
    }

    // Gently re-accumulate only cleared buckets after a brief pause
    let idle_age = (now - st.last_brush_time) as f32;
    let mut any_depleted = false;
    if !brushed && idle_age > 2.4 && dt > 0.0 {
        for slot in &mut st.buckets {
            if *slot < 1.0 {
                *slot = (*slot + dt * 0.056).min(1.0);
                if *slot < 1.0 {
                    any_depleted = true;
                }
            }
        }
    } else {
        any_depleted = st.buckets.iter().any(|&v| v < 0.999);
    }

    if brushed || any_depleted || has_active_particles {
        ui.ctx().request_repaint();
    }
    ui.data_mut(|d| d.insert_temp(state_id, st));

    let painter = ui.painter();
    let snow_fill = if theme.dark {
        Color32::from_rgba_unmultiplied(0xf7, 0xfa, 0xff, 224)
    } else {
        Color32::from_rgba_unmultiplied(0xdf, 0xec, 0xfc, 232)
    };
    let snow_edge = if theme.dark {
        Color32::from_rgba_unmultiplied(0xc9, 0xdf, 0xf8, 120)
    } else {
        Color32::from_rgba_unmultiplied(0x9b, 0xbd, 0xe4, 155)
    };

    if st.buckets.iter().any(|&v| v > 0.02) {
        let span = x1 - x0;
        let seed = (rect.left().round() as usize).wrapping_mul(31) ^ (rect.top().round() as usize);
        let phase = seasonal_noise(seed, 5) * std::f32::consts::TAU;
        let mut mesh = egui::Mesh::default();
        for i in 0..SNOW_CAP_COLS {
            let t = i as f32 / SNOW_CAP_SEGS as f32;
            let x = x0 + span * t;
            // Light 3-tap smoothing so wiped transitions stay soft and pillowy
            let left = st.buckets[i.saturating_sub(1)];
            let mid = st.buckets[i];
            let right = st.buckets[(i + 1).min(SNOW_CAP_SEGS)];
            let local_amt = (left * 0.2 + mid * 0.6 + right * 0.2).clamp(0.0, 1.0);
            let alpha = local_amt.sqrt().clamp(0.0, 1.0);
            let taper = (t * std::f32::consts::PI).sin().max(0.0).powf(0.42);
            let mound = 0.56 + 0.44 * (t * std::f32::consts::PI * 3.0 + phase).sin().abs();
            let drip = 0.42 + 0.58 * (t * std::f32::consts::PI * 5.0 + phase * 1.3).cos().abs();
            let top_y = rect.top() + 0.5 - (5.6 * local_amt * taper * mound);
            let bot_y = rect.top() + 0.8 + (2.6 * local_amt * taper * drip);
            mesh.colored_vertex(egui::pos2(x, top_y), snow_fill.gamma_multiply(alpha));
            mesh.colored_vertex(egui::pos2(x, bot_y), snow_edge.gamma_multiply(alpha));
        }
        for i in 0..SNOW_CAP_SEGS as u32 {
            let v = i * 2;
            mesh.add_triangle(v, v + 2, v + 1);
            mesh.add_triangle(v + 1, v + 2, v + 3);
        }
        painter.add(egui::Shape::mesh(mesh));
    }

    // Sparkling scatter particles flying off the brushed spots
    for pt in &st.particles {
        if pt.life > 0.0 {
            let frac = (pt.age / pt.life).clamp(0.0, 1.0);
            let fade = (1.0 - frac).powf(1.4);
            let pr = pt.radius * (1.0 - frac * 0.45);
            painter.circle_filled(egui::pos2(pt.x, pt.y), pr, snow_fill.gamma_multiply(fade));
        }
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
                [
                    mid,
                    egui::pos2(mid.x + ba.cos() * barb, mid.y + ba.sin() * barb),
                ],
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
            painter.circle_filled(
                star,
                5.5,
                Color32::from_rgb(0xf2, 0xc9, 0x6b).gamma_multiply(0.28),
            );
            painter.circle_filled(
                star,
                2.2,
                Color32::from_rgb(0xf2, 0xc9, 0x6b).gamma_multiply(0.88),
            );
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
        vec![
            peak,
            tip,
            egui::pos2((base_r.x + tip.x) * 0.52, (base_r.y + tip.y) * 0.52),
        ],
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
            paint_garland_bulb(
                &painter,
                egui::pos2(bx, by),
                palette[seed % palette.len()],
                r,
                seed,
                time,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{brush_snow_buckets, snow_y_norm, SNOW_CAP_COLS};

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

    #[test]
    fn brushing_snow_cap_clears_only_local_path() {
        let mut buckets = [1.0_f32; SNOW_CAP_COLS];
        let cleared = brush_snow_buckets(&mut buckets, 0.0, 280.0, 20.0, 50.0, 22.0, 0.85);
        assert!(cleared > 0.5, "expected snow cleared along swept segment");
        assert!(buckets[3] < 0.25, "swept region should be cleared");
        assert!(
            (buckets[SNOW_CAP_COLS - 1] - 1.0).abs() < 1e-5,
            "untouched right side must keep its full snowdrift"
        );
        assert!(
            (buckets[SNOW_CAP_COLS / 2] - 1.0).abs() < 1e-5,
            "untouched center must keep its full snowdrift"
        );
    }
}
