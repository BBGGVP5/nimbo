//! Glass highlights stay in the same paint slot as their surface. In particular
//! they never cover text, child controls, the map or another window.
use crate::{flow::Motion, model::AppView};
use egui::{pos2, Color32, Context, Mesh, Pos2, Rect, Shape, Vec2};

fn active_id() -> egui::Id {
    egui::Id::unique("nimbo.glass.active")
}

/// Keep the same style for the entire frame, even when the user changes it in Settings.
pub fn begin(ctx: &Context, style: crate::appearance::Style) {
    ctx.data_mut(|d| d.insert_temp(active_id(), style == crate::appearance::Style::Glass));
}

pub fn active(ui: &egui::Ui) -> bool {
    ui.ctx()
        .data(|d| d.get_temp::<bool>(active_id()).unwrap_or_default())
}

struct Light {
    pointer: Option<Pos2>,
    press: f32,
    dark: bool,
    base: Color32,
    accent: Color32,
}

pub fn finish(ctx: &Context, app: &AppView, motion: Motion) {
    let moving = app.settings.prefs.nav_icon_motion && motion != Motion::Off;
    let (pointer, down) = ctx.input(|i| (i.pointer.hover_pos(), i.pointer.primary_down()));
    let light = Light {
        pointer: if moving { pointer } else { None },
        press: if moving {
            ctx.animate_bool_with_time(
                egui::Id::unique("glass.press"),
                down,
                match motion {
                    Motion::Bounce => 0.08,
                    Motion::Cascade => 0.18,
                    _ => 0.13,
                },
            )
        } else {
            0.
        },
        dark: app.theme.dark,
        base: app.theme.palette.surface,
        accent: app.theme.palette.accent,
    };
    let layers = ctx.memory(|m| {
        m.layer_ids()
            .filter(|l| l.order <= egui::Order::Foreground)
            .collect::<Vec<_>>()
    });
    ctx.graphics_mut(|graphics| {
        for layer in layers {
            let Some(list) = graphics.get_mut(layer) else {
                continue;
            };
            for index in 0..list.next_idx().0 {
                list.mutate_shape(egui::layers::ShapeIdx(index), |entry| {
                    let shape = &mut entry.shape;
                    let (rect, radius, fill) = match shape {
                        Shape::Rect(r)
                            if r.brush.is_none() && r.blur_width == 0. && r.angle == 0. =>
                        {
                            let radius = r.corner_radius;
                            let nav = r.fill == light.base
                                && (r.rect.height() > 350. || r.rect.width() > 320.);
                            if (radius.nw < 4 && !nav)
                                || radius.nw != radius.se
                                || radius.nw != radius.ne
                                || radius.nw != radius.sw
                                || (r.fill.a() == 0
                                    && (r.stroke.width == 0. || r.stroke.color.a() == 0))
                            {
                                return;
                            }
                            (r.rect, radius.nw as f32, r.fill)
                        }
                        Shape::Circle(c)
                            if c.radius >= 9.
                                && c.radius <= 32.
                                && [
                                    app.theme.palette.control,
                                    light.base,
                                    app.theme.palette.surface_strong,
                                    light.accent,
                                ]
                                .contains(&c.fill) =>
                        {
                            (
                                Rect::from_center_size(c.center, Vec2::splat(c.radius * 2.)),
                                c.radius,
                                c.fill,
                            )
                        }
                        _ => return,
                    };
                    if rect.height() < 18.
                        || rect.width() < 18.
                        || !rect.intersects(entry.clip_rect)
                    {
                        return;
                    }
                    let mesh = lens(rect, radius, fill, &light);
                    let original = std::mem::replace(shape, Shape::Noop);
                    *shape = Shape::Vec(vec![original, Shape::mesh(mesh)]);
                });
            }
        }
    });
}

// A thin specular rim, an inner bevel and a diffuse face. Sampling around
// the four arcs avoids square corners, even on a fully circular switch thumb.
fn lens(rect: Rect, radius: f32, fill: Color32, light: &Light) -> Mesh {
    let short = rect.size().min_elem();
    let radius = radius.min(short / 2.);
    let face = rect.height() < 84. && rect.width() < 640.;
    let primary = fill == light.accent && fill.a() > 200;
    let focus = light.pointer.filter(|p| rect.contains(*p) && face);
    let touch = focus.map_or(0., |_| light.press);
    let angle = light.pointer.map_or(-0.9, |p| {
        -0.9 + ((p.x - rect.center().x) / 560.).clamp(-0.65, 0.65)
    });
    let sun = Vec2::angled(angle);
    let depth = if primary {
        1.15
    } else if face {
        1.0
    } else {
        0.6
    };
    let mut mesh = Mesh::default();
    let steps = if radius > 9. { 9 } else { 5 };
    let segments = (steps + 1) * 4;
    mesh.reserve_vertices((segments * 3 + 1) as usize);
    mesh.reserve_triangles((segments * 5) as usize);
    let center = focus.map_or(rect.center(), |pos| rect.center().lerp(pos, 0.67));
    mesh.colored_vertex(
        center,
        Color32::from_white_alpha(if focus.is_some() {
            (25. + 25. * touch) as u8
        } else {
            (7. * depth) as u8
        }),
    );
    for n in 0..segments {
        let quadrant = n / (steps + 1);
        let step = n % (steps + 1);
        let normal = Vec2::angled(
            (quadrant as f32 + step as f32 / steps as f32) * std::f32::consts::FRAC_PI_2,
        );
        let origin = pos2(
            if quadrant == 0 || quadrant == 3 {
                rect.right() - radius
            } else {
                rect.left() + radius
            },
            if quadrant < 2 {
                rect.bottom() - radius
            } else {
                rect.top() + radius
            },
        );
        let alignment = normal.dot(sun);
        let peak = alignment.max(0.).powi(3) + 0.50 * (-alignment).max(0.).powi(5);
        let rim = ((if light.dark { 18. } else { 54. }) + 152. * peak + 48. * touch) * depth;
        let edge = origin + normal * radius;
        let inward = |width: f32| {
            let r = rect.shrink(width);
            r.clamp(edge - normal * width.min(radius))
        };
        let face_color = if normal.y > 0.0 {
            Color32::from_black_alpha(
                ((if primary {
                    40.
                } else if light.dark {
                    12.
                } else {
                    21.
                }) * normal.y
                    * depth) as u8,
            )
        } else {
            Color32::from_white_alpha(
                ((if light.dark { 28. } else { 86. }) * depth * (-normal.y)) as u8,
            )
        };
        let shine = Color32::from_white_alpha(rim.min(255.) as u8);
        mesh.colored_vertex(edge, shine);
        mesh.colored_vertex(inward(1.35), face_color);
        let inner = inward(4.5);
        let y = (rect.bottom() - inner.y) / rect.height();
        mesh.colored_vertex(inner, Color32::from_white_alpha((14. * depth * y) as u8));
        let i = 1 + n * 3;
        let j = 1 + ((n + 1) % segments) * 3;
        mesh.add_triangle(i, j, i + 1);
        mesh.add_triangle(i + 1, j, j + 1);
        mesh.add_triangle(i + 1, j + 1, i + 2);
        mesh.add_triangle(i + 2, j + 1, j + 2);
        mesh.add_triangle(i + 2, j + 2, 0);
    }
    mesh
}
