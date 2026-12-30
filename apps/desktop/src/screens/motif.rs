//! Small, non-interactive section illustrations. Only the free space in the toolbar is used.
use crate::model::{AppView, Screen};
use eframe::egui::{self, Color32, Rect, Stroke, Ui};
use std::f32::consts::TAU;

pub(crate) fn paint(ui: &Ui, app: &AppView, space: Rect) {
    if space.width() < 124.
        || !ui.is_rect_visible(space)
        || matches!(app.screen, Screen::Home | Screen::Gaming | Screen::Zapret)
    {
        return;
    }
    let p = app.theme.palette;
    let ink = p.accent;
    let cool = p.green;
    let faint = p.text_secondary.gamma_multiply(0.31);
    let pen = ui.painter().with_clip_rect(space.intersect(ui.clip_rect()));
    let w = (space.width() - 24.).min(290.);
    let at = |x: f32, y: f32| space.center() + egui::vec2(w * x, y);
    let mut time = 0.;
    if !cfg!(test) && app.settings.prefs.nav_icon_motion && ui.input(|i| i.focused) {
        // Settle after one short entrance. No perpetual redraw for idle windows.
        let key = ui.scope_id().with("section-enter");
        let now = ui.input(|i| i.time);
        let start = ui.data_mut(|d| {
            let item = d.get_temp_mut_or_insert_with(key, || (app.screen, now));
            if item.0 != app.screen {
                *item = (app.screen, now);
            }
            item.1
        });
        let f = ((now - start) as f32 / 1.65).clamp(0., 1.);
        if f < 1. {
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(32));
            time = -(1. - f).powi(2);
        }
    }
    let dot = |x, y, color: Color32| {
        let c = at(x, y);
        pen.circle_filled(c, 7., color.gamma_multiply(0.14));
        pen.circle_filled(c, 3., color);
    };
    match app.screen {
        Screen::Profiles | Screen::Servers | Screen::Statistics | Screen::Mihomo => {
            let count = (w / 5.) as usize;
            for i in 0..=count {
                let x = i as f32 / count as f32 - 0.5;
                let wave =
                    ((x * 16. - time * TAU).cos() + (x * 37. + time * TAU).sin() * 0.46).abs();
                let h = 1. + (1. - x.abs() * 2.).sqrt() * (3. + wave * 8.);
                let color = if x < time * 0.8 + 0.13 { ink } else { cool };
                if app.screen == Screen::Statistics {
                    pen.line_segment(
                        [at(x, 14.), at(x, 14. - 2. * h)],
                        Stroke::new(2.5, color.gamma_multiply(0.8)),
                    );
                } else {
                    for j in -((h / 4.) as i32)..=(h / 4.) as i32 {
                        pen.circle_filled(at(x, j as f32 * 4.), 1.4, color);
                    }
                }
            }
        }
        Screen::Widgets | Screen::Modules | Screen::Applications => {
            for i in -4i32..=4 {
                for j in [-1., 1.] {
                    let x = i as f32 * 0.1;
                    let k = (TAU * (time + x + j * 0.12)).cos();
                    let tile =
                        Rect::from_center_size(at(x, j * 8.), egui::Vec2::splat(8. + 3. * k));
                    let color = if k > 0.35 {
                        ink
                    } else if k < -0.5 {
                        cool
                    } else {
                        faint
                    };
                    pen.rect_filled(tile, 3, color.gamma_multiply(1. - 0.1 * i.abs() as f32));
                }
            }
        }
        Screen::Settings => {
            for i in -1..=1 {
                let y = i as f32 * 12.;
                pen.line_segment([at(-0.45, y), at(0.45, y)], Stroke::new(1.4, faint));
                dot(
                    (i as f32 * 2.35 + 0.9 + time * TAU).sin() * 0.32,
                    y,
                    if i == 0 { cool } else { ink },
                );
            }
        }
        Screen::Notifications | Screen::About => {
            for i in 1..=5 {
                let r = i as f32 * 7. + time * 6.;
                pen.circle_stroke(
                    at(0., 0.),
                    r,
                    Stroke::new(1.4, ink.gamma_multiply(1. - i as f32 * 0.17)),
                );
            }
            dot(0., 0., cool);
        }
        Screen::Sync | Screen::Routing => {
            for sign in [-1., 1.] {
                let path = |t: f32| ((t - 0.5) * 0.9, (TAU * t * 0.5).sin() * sign * 13.);
                let points = (0..=48)
                    .map(|i| {
                        let (x, y) = path(i as f32 / 48.);
                        at(x, y)
                    })
                    .collect();
                pen.add(egui::Shape::line(points, Stroke::new(1.5, faint)));
                let (x, y) = path((0.5 + sign * (time + 0.2)).rem_euclid(1.));
                dot(x, y, if sign > 0. { ink } else { cool });
            }
            for x in [-0.45, 0.45] {
                dot(x, 0., ink);
            }
        }
        Screen::Home | Screen::Gaming | Screen::Zapret => {}
    }
}
