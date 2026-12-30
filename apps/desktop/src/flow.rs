//! Fluid overlays shared by the server picker and subscription controls.
use crate::{
    appearance::{self, Style},
    model::AppView,
    screens::profiles,
    theme::{self, Theme},
};
use egui::{pos2, vec2, Color32, Context, Id, Pos2, Rect, Response, Sense, Stroke, Ui, Vec2};
use serde::{Deserialize, Serialize};

#[derive(Default, Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Motion {
    #[default]
    Smooth,
    Bounce,
    Cascade,
    Off,
}

fn motion(app: &AppView, ctx: &Context) -> Motion {
    let a = appearance::get(ctx);
    if !app.settings.prefs.nav_icon_motion || a.motion == Motion::Off {
        return Motion::Off;
    }
    match a.style {
        Style::Glass => a.motion,
        Style::Material => Motion::Cascade,
        Style::Classic => Motion::Smooth,
    }
}

#[derive(Clone, Default)]
struct Spring {
    x: f32,
    v: f32,
}
impl Spring {
    fn update(&mut self, ctx: &Context, target: f32, preset: Motion) {
        let damping = if preset == Motion::Bounce { 0.56 } else { 0.82 };
        let mut dt = ctx.input(|i| i.stable_dt).clamp(0.001, 0.05);
        while dt > 0. {
            let step = dt.min(1. / 120.);
            self.v += (484. * (target - self.x) - 44. * damping * self.v) * step;
            self.x += self.v * step;
            dt -= step;
        }
        if preset == Motion::Off || ((self.x - target).abs() < 0.001 && self.v.abs() < 0.025) {
            self.x = target;
            self.v = 0.;
        } else {
            ctx.request_repaint();
        }
    }
}

fn tint(t: &Theme, opacity: f32) -> Color32 {
    let [r, g, b, _] = t.palette.surface_strong.to_srgba_unmultiplied();
    Color32::from_rgba_unmultiplied(r, g, b, (opacity * 255.).round() as u8)
}

fn modal(id: Id, rect: Rect, alpha: f32) -> egui::Modal {
    egui::Modal::new(id)
        .area(
            egui::Area::new(id)
                .order(egui::Order::Foreground)
                .fixed_pos(rect.min)
                .sense(Sense::hover())
                .constrain(false)
                .fade_in(false)
                .default_size(rect.size()),
        )
        .frame(egui::Frame::NONE)
        .backdrop_color(Color32::from_black_alpha((alpha * 255.) as u8))
}

// The radius varies continuously around the contact point of a round button
// and a growing rounded panel. Both surfaces share a single rim.
fn drop_outline(rect: Rect, anchor: Rect, progress: f32) -> Vec<Pos2> {
    let q = (std::f32::consts::PI * progress.clamp(0., 1.))
        .sin()
        .max(0.);
    let r = anchor.width().min(anchor.height()) * 0.5;
    let radius = r * (1. - 0.34 * q);
    let offset = 0.57 * r * q;
    let right = anchor.center().x > rect.center().x;
    let down = anchor.center().y <= rect.center().y;
    let corner = pos2(
        if right { rect.right() } else { rect.left() },
        if down { rect.top() } else { rect.bottom() },
    );
    let direction = vec2(if right { -1. } else { 1. }, if down { 1. } else { -1. });
    let origin = corner + direction * r;
    let center = corner + direction * radius;
    let half = (rect.size() - Vec2::splat(offset)) * 0.5;
    let round = (r * (1. + 0.22 * q)).min(half.min_elem());
    let k = (radius * 0.8 * q).max(0.01);
    let panel_center = rect.center() + direction * (offset * 0.5);
    // Distribute rays around the perimeter, keeping distant corners smooth.
    let mut points = Vec::with_capacity(160);
    let corners = [
        rect.left_top(),
        rect.right_top(),
        rect.right_bottom(),
        rect.left_bottom(),
        rect.left_top(),
    ];
    for edge in corners.windows(2) {
        for j in 0..40 {
            let ray = edge[0].lerp(edge[1], j as f32 / 40.) - origin;
            let (mut lo, mut hi) = (0., 1.);
            for _ in 0..12 {
                let mid = (lo + hi) * 0.5;
                let sample = origin + ray * mid;
                let d = (sample - panel_center).abs() - half + Vec2::splat(round);
                let a = d.max(Vec2::ZERO).length() + d.max_elem().min(0.) - round;
                let b = sample.distance(center) - radius;
                let neck = (k - (a - b).abs()).max(0.);
                if a.min(b) - neck * neck / (4. * k) < 0. {
                    lo = mid
                } else {
                    hi = mid
                }
            }
            points.push(origin + ray * lo);
        }
    }
    points
}

// Diffuse the already painted UI at a coarse resolution. No screen readback,
// file or platform-specific GPU callback is needed.
fn frost(ui: &Ui, rect: Rect, theme: &Theme, corner: f32, solid: f32) {
    if solid >= 0.999 {
        ui.painter().rect_filled(rect, 0, tint(theme, 1.));
        return;
    }
    const N: usize = 22;
    let ctx = ui.ctx();
    let layers = ctx.memory(|m| {
        m.layer_ids()
            .filter(|l| l.order < egui::Order::Foreground)
            .collect::<Vec<_>>()
    });
    let mut field = [[theme.palette.background; N]; N];
    let cell = rect.size() / N as f32;
    ctx.graphics(|g| {
        for layer in layers {
            let Some(list) = g.get(layer) else { continue };
            for entry in list.all_entries() {
                let egui::Shape::Rect(r) = &entry.shape else {
                    continue;
                };
                let bounds = r.rect.intersect(entry.clip_rect).intersect(rect);
                if !bounds.is_positive() || r.fill.a() == 0 {
                    continue;
                }
                let start = (bounds.min - rect.min) / cell;
                let end = (bounds.max - rect.min) / cell;
                for line in field
                    .iter_mut()
                    .take(end.y.ceil() as usize)
                    .skip(start.y as usize)
                {
                    for pixel in line
                        .iter_mut()
                        .take(end.x.ceil() as usize)
                        .skip(start.x as usize)
                    {
                        *pixel = pixel.blend(r.fill);
                    }
                }
            }
        }
    });
    let mut mesh = egui::Mesh::default();
    let base = tint(theme, 0.72 + solid * 0.28);
    // More rows near the lip prevent the corner from becoming a bevel.
    let mut heights: Vec<_> = (0..=N).map(|i| i as f32 / N as f32).collect();
    if corner > 0. {
        for step in 1..=12 {
            let v = corner * (1. - (step as f32 * std::f32::consts::FRAC_PI_2 / 12.).cos())
                / rect.height();
            heights.extend([v, 1. - v]);
        }
        heights.sort_by(f32::total_cmp);
        heights.dedup();
    }
    for (y, v) in heights.into_iter().enumerate() {
        let sample_row = (v * N as f32).round() as i32;
        let edge = (corner - rect.height() * v.min(1. - v)).max(0.);
        let inset = corner - (corner * corner - edge * edge).max(0.).sqrt();
        for x in 0..=N {
            let u = x as f32 / N as f32;
            let mut rgb = [0u32; 3];
            for dy in -2..2 {
                for dx in -2..2 {
                    let sample = field[(sample_row + dy).clamp(0, N as i32 - 1) as usize]
                        [(x as i32 + dx).clamp(0, N as i32 - 1) as usize];
                    for (ch, src) in rgb.iter_mut().zip(sample.to_array()) {
                        *ch += src as u32;
                    }
                }
            }
            let [r, g, b] = rgb.map(|c| (c / 16) as u8);
            let sheen = ((1. - u) * (1. - v)).powi(3) * 32. + u * v * 9.;
            let color = Color32::from_rgb(r, g, b)
                .blend(base)
                .blend(Color32::from_white_alpha((sheen * (1. - solid)) as u8));
            mesh.colored_vertex(
                pos2(
                    rect.left() + inset + u * (rect.width() - 2. * inset),
                    rect.top() + v * rect.height(),
                ),
                color,
            );
            if x != 0 && y != 0 {
                let i = (y * (N + 1) + x) as u32;
                let above = i - N as u32 - 1;
                mesh.add_triangle(above - 1, above, i);
                mesh.add_triangle(above - 1, i, i - 1);
            }
        }
    }
    ui.painter().add(mesh);
    ui.painter().rect_stroke(
        rect,
        corner,
        Stroke::new(1., Color32::from_white_alpha(62)),
        egui::StrokeKind::Inside,
    );
    ui.painter().hline(
        rect.left() + corner..=rect.right() - corner,
        rect.top() + 1.,
        Stroke::new(1., Color32::from_white_alpha(55)),
    );
}

#[derive(Default, Clone)]
struct Menu {
    spring: Spring,
    closing: bool,
    tracking: bool,
    moved: bool,
    frame: u64,
}

/// A press may turn into a continuous slide. A plain click leaves the menu open.
pub fn menu(
    ui: &Ui,
    app: &AppView,
    trigger: &Response,
    labels: &[&str],
    danger_last: bool,
) -> Option<usize> {
    let ctx = ui.ctx();
    let id = trigger.id.with("flow");
    let frame = ctx.cumulative_frame_nr();
    let mut state = ctx
        .data(|d| d.get_temp::<Menu>(id))
        .filter(|m| m.frame + 1 >= frame)
        .or_else(|| {
            let pressed = trigger.is_pointer_button_down_on();
            (pressed || trigger.clicked()).then(|| Menu {
                tracking: pressed,
                ..Default::default()
            })
        })?;
    state.frame = frame;
    let preset = motion(app, ctx);
    let glass = appearance::get(ctx).style == Style::Glass;
    let t = &app.theme;
    let p = t.palette;
    state
        .spring
        .update(ctx, if state.closing { 0. } else { 1. }, preset);
    let amount = state.spring.x.clamp(0., 1.07);
    let button = trigger.rect;
    let screen = ctx.content_rect().shrink(10.);
    let row = ((screen.height() - 16.) / labels.len() as f32).clamp(26., 44.);
    let size = vec2(256f32.min(screen.width()), row * labels.len() as f32 + 16.);
    let mut panel = Rect::from_min_size(button.right_top() - vec2(size.x, 0.), size);
    if preset == Motion::Cascade {
        panel = panel.translate(vec2(0., button.height() + 6.));
    }
    if panel.bottom() > screen.bottom() {
        panel = Rect::from_min_size(button.right_bottom() - size, size);
        if preset == Motion::Cascade {
            panel = panel.translate(vec2(0., -button.height() - 6.));
        }
    }
    panel = panel.translate(screen.clamp(panel.min) - panel.min);
    panel = panel.translate(screen.clamp(panel.max) - panel.max);
    let mut selected = None;
    let (pointer, down, origin) = ctx.input(|i| {
        (
            i.pointer.interact_pos(),
            i.pointer.primary_down(),
            i.pointer.press_origin(),
        )
    });
    if let (true, Some(pos), Some(start)) = (state.tracking, pointer, origin) {
        state.moved |= pos.distance(start) > 8.;
    }
    let released = state.tracking && !down;
    let m = modal(id, panel, 0.18 * amount).show(ctx, |ui| {
        ui.set_min_size(size);
        if preset != Motion::Cascade {
            let rect = Rect::from_min_max(
                button.min.lerp(panel.min, amount),
                button.max.lerp(panel.max, amount),
            );
            if glass && amount < 0.99 {
                let pts = drop_outline(rect, button, amount);
                // The neck may be concave. Fan out from the shared interior point.
                let mut mesh = egui::Mesh::default();
                let origin = pos2(
                    rect.right() - button.width() / 2.,
                    if button.center().y < rect.center().y {
                        rect.top() + button.height() / 2.
                    } else {
                        rect.bottom() - button.height() / 2.
                    },
                );
                mesh.colored_vertex(origin, tint(t, 0.93));
                for (i, &point) in pts.iter().enumerate() {
                    mesh.colored_vertex(point, tint(t, 0.93));
                    mesh.add_triangle(0, (i + 1) as u32, ((i + 1) % pts.len() + 1) as u32);
                }
                ui.painter().add(mesh);
                ui.painter().add(egui::Shape::closed_line(
                    pts,
                    Stroke::new(1., Color32::from_white_alpha(90)),
                ));
            } else if glass {
                frost(ui, rect, t, 22., 0.08);
            } else {
                ui.painter().rect(
                    rect,
                    18,
                    tint(t, 1.),
                    Stroke::new(1., p.border),
                    egui::StrokeKind::Inside,
                );
            }
            ui.set_clip_rect(rect.intersect(ui.clip_rect()));
        } else {
            // Cover the source control completely, including its rounded border.
            ui.painter().rect_filled(button, 12, p.accent);
            for axis in [0., std::f32::consts::FRAC_PI_2] {
                let angle = axis + amount * std::f32::consts::FRAC_PI_4;
                let v = Vec2::angled(angle) * 7.5;
                ui.painter().line_segment(
                    [button.center() - v, button.center() + v],
                    Stroke::new(1.7, p.on_accent()),
                );
            }
        }
        for (i, label) in labels.iter().enumerate() {
            let fade = if preset == Motion::Cascade {
                let order = if panel.center().y < button.center().y {
                    labels.len() - 1 - i
                } else {
                    i
                };
                ((amount - (order as f32 / labels.len() as f32) * 0.45) / 0.55).clamp(0., 1.)
            } else if state.closing {
                ((amount - 0.77) / 0.22).clamp(0., 1.)
            } else {
                ((amount - 0.32) / 0.68).clamp(0., 1.)
            };
            let (top, gap) = if preset == Motion::Cascade {
                (12., 8.)
            } else {
                (8., 2.)
            };
            let row_rect = Rect::from_min_size(
                panel.min + vec2(8., top + row * i as f32),
                vec2(size.x - 16., row - gap),
            );
            let hit = pointer
                .is_some_and(|p| row_rect.contains(p) && (!state.tracking || !button.contains(p)));
            if released && state.moved && hit {
                selected = Some(i)
            }
            if fade < 0.01 {
                continue;
            }
            let r = row_rect.translate(vec2(
                0.,
                (button.center().y - row_rect.center().y)
                    * (1. - fade)
                    * if preset == Motion::Cascade { 1. } else { 0.065 },
            ));
            let response = ui
                .interact(r, id.with(i), Sense::click())
                .on_hover_cursor(egui::CursorIcon::PointingHand);
            response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, *label));
            if !state.tracking && !state.closing && response.clicked() {
                selected = Some(i);
            }
            if preset == Motion::Cascade {
                ui.painter().rect_filled(r, 20, tint(t, fade));
            }
            if hit || response.has_focus() {
                ui.painter()
                    .rect_filled(r, 14, p.accent.gamma_multiply(0.16 * fade));
            }
            let ink = if danger_last && i == labels.len() - 1 {
                p.red
            } else {
                p.text
            };
            profiles::text(
                ui,
                r.left() + 14.,
                r.top(),
                r.height(),
                label,
                theme::sans(14., 600),
                ink.gamma_multiply(fade),
                0.,
                r.width() - 28.,
            );
        }
    });
    if m.should_close() || (released && state.moved) || selected.is_some() {
        state.closing = true;
        ctx.request_repaint();
    }
    state.tracking &= down;
    ctx.data_mut(|d| {
        if state.closing && state.spring.x <= 0.001 {
            d.remove::<Menu>(id);
        } else {
            d.insert_temp(id, state);
        }
    });
    selected
}

#[derive(Clone, Default)]
pub struct Sheet {
    spring: Spring,
    stop: f32,
    dragging: bool,
    closing: bool,
}
fn snap_height(x: f32, peek: f32, velocity: f32) -> f32 {
    if velocity < -760. {
        1.
    } else if velocity > 1450. || x < peek * 0.55 {
        0.
    } else if velocity > 620. {
        if x <= peek + 0.08 {
            0.
        } else if x <= 0.56 {
            peek
        } else {
            0.52
        }
    } else if x < (peek + 0.52) * 0.5 {
        peek
    } else if x < 0.76 {
        0.52
    } else {
        1.
    }
}
impl Sheet {
    pub fn show(
        &mut self,
        ctx: &Context,
        app: &AppView,
        title: &str,
        content: impl FnOnce(&mut Ui, &mut bool, bool),
    ) -> bool {
        let t = &app.theme;
        let p = t.palette;
        let screen = ctx.content_rect();
        let height = screen.height().max(1.);
        let peek = (176. / height).min(0.38);
        if !self.closing && self.stop == 0. {
            self.stop = 0.52;
        }
        if !self.dragging {
            self.spring.update(ctx, self.stop, motion(app, ctx));
        }
        let fraction = self.spring.x.clamp(0., 1.);
        let open = ((fraction - peek) / (1. - peek)).clamp(0., 1.);
        let inset = 10. * (1. - open);
        let width = (screen.width() - inset * 2.)
            .min(620. + (screen.width() - 620.).max(0.) * open.powi(3));
        let rect = Rect::from_center_size(
            pos2(
                screen.center().x,
                screen.bottom() - height * fraction * 0.5 - inset * 0.5,
            ),
            vec2(width, (height * fraction - inset).max(1.)),
        );
        let radius = (30. * (1. - open)).min(rect.height() * 0.5);
        let full = !self.dragging && self.stop == 1. && fraction >= 0.999;
        let mut close = false;
        let modal =
            modal(Id::unique("nimbo.flow.servers"), rect, 0.32 * fraction).show(ctx, |ui| {
                ui.set_min_size(rect.size());
                ui.set_max_size(rect.size());
                ui.set_clip_rect(rect.intersect(screen));
                frost(ui, rect, t, radius, open.powi(2));
                if self.closing {
                    ui.disable();
                }
                let grab = Rect::from_min_size(rect.min, vec2(rect.width() - 64., 64.));
                let handle = ui
                    .interact(grab, ui.scope_id().with("handle"), Sense::click_and_drag())
                    .on_hover_cursor(egui::CursorIcon::ResizeVertical);
                handle.widget_info(|| {
                    egui::WidgetInfo::labeled(
                        egui::Role::Button,
                        true,
                        app.lang.tr("Изменить высоту", "Resize"),
                    )
                });
                let center = pos2(rect.center().x, rect.top() + 14.);
                ui.painter().rect_filled(
                    Rect::from_center_size(center, vec2(54., 5.)),
                    3,
                    if handle.hovered() || self.dragging {
                        p.accent
                    } else {
                        p.text.gamma_multiply(0.34)
                    },
                );
                profiles::text(
                    ui,
                    rect.left() + 22.,
                    rect.top() + 25.,
                    34.,
                    title,
                    theme::sans(20., 700),
                    p.text,
                    0.,
                    rect.width() - 90.,
                );
                let cross =
                    Rect::from_min_size(rect.right_top() + vec2(-54., 18.), Vec2::splat(34.));
                let x = ui
                    .interact(cross, ui.scope_id().with("close"), Sense::click())
                    .on_hover_cursor(egui::CursorIcon::PointingHand);
                x.widget_info(|| {
                    egui::WidgetInfo::labeled(
                        egui::Role::Button,
                        true,
                        app.lang.tr("Закрыть", "Close"),
                    )
                });
                ui.painter().circle_filled(
                    cross.center(),
                    17.,
                    p.text.gamma_multiply(if x.hovered() { 0.16 } else { 0.07 }),
                );
                for a in [-1., 1.] {
                    let v = vec2(5., 5. * a);
                    ui.painter().line_segment(
                        [cross.center() - v, cross.center() + v],
                        Stroke::new(1.6, p.text),
                    );
                }
                close = x.clicked();
                if handle.clicked() {
                    self.stop = if self.stop == 1. {
                        peek
                    } else if self.stop < 0.5 {
                        0.52
                    } else {
                        1.
                    };
                    ctx.request_repaint();
                }
                if handle.dragged() {
                    self.dragging = true;
                    self.spring.v = 0.;
                    self.spring.x = (self.spring.x - handle.drag_delta().y / height).clamp(0., 1.);
                    ctx.request_repaint();
                }
                if handle.drag_stopped()
                    || self.dragging && !ctx.input(|i| i.pointer.primary_down())
                {
                    self.dragging = false;
                    let velocity = ctx.input(|i| i.pointer.velocity().y);
                    self.stop = snap_height(self.spring.x, peek, velocity);
                    close |= self.stop == 0.;
                    ctx.request_repaint();
                }
                if !self.dragging
                    && (!full || handle.hovered())
                    && ctx.input(|i| i.pointer.hover_pos().is_some_and(|p| rect.contains(p)))
                {
                    let delta = ctx.input(|i| {
                        i.raw
                            .events
                            .iter()
                            .filter_map(|event| match event {
                                egui::Event::MouseWheel { delta, .. } => Some(delta.y),
                                _ => None,
                            })
                            .sum::<f32>()
                    });
                    if delta.abs() > 0.1 {
                        self.stop = if delta < 0. {
                            if self.stop < 0.5 {
                                0.52
                            } else {
                                1.
                            }
                        } else if self.stop > 0.55 {
                            0.52
                        } else {
                            peek
                        };
                        ctx.request_repaint();
                    }
                }
                let body = Rect::from_min_max(rect.min + vec2(20., 70.), rect.max - vec2(20., 12.));
                if body.height() > 40. {
                    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(body));
                    child.set_clip_rect(body.intersect(screen));
                    child.spacing_mut().item_spacing = vec2(10., 10.);
                    content(&mut child, &mut close, full);
                }
            });
        if close || modal.should_close() {
            self.closing = true;
            self.dragging = false;
            self.stop = 0.;
            ctx.request_repaint();
        }
        self.closing && self.spring.x <= 0.001
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn drag_flick_and_dismiss() {
        assert_eq!(snap_height(0.25, 0.22, 0.), 0.22);
        assert_eq!(snap_height(0.46, 0.22, 0.), 0.52);
        assert_eq!(snap_height(0.32, 0.22, -840.), 1.);
        assert_eq!(snap_height(0.88, 0.22, 0.), 1.);
        assert_eq!(snap_height(0.16, 0.22, 1550.), 0.);
    }
}
