//! Local shell preferences, independent of the VPN configuration.
use crate::{
    i18n::Lang,
    model::Screen,
    theme::{self, Theme},
};
use egui::{vec2, Color32, Context, Id, Rect, RichText, Ui};
use serde::{Deserialize, Serialize};

#[derive(Default, Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Style {
    #[default]
    Classic,
    Glass,
    Material,
}
#[derive(Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Appearance {
    pub style: Style,
    pub motion: crate::flow::Motion,
    pinned: Vec<String>,
    hidden: Vec<String>,
}
fn id() -> Id {
    Id::unique("nimbo.desktop.appearance.1")
}
pub fn get(ctx: &Context) -> Appearance {
    ctx.data_mut(|d| d.get_persisted(id()).unwrap_or_default())
}
fn protected(screen: Screen) -> bool {
    matches!(screen, Screen::Home | Screen::Settings)
}
impl Appearance {
    pub fn save(&self, ctx: &Context) {
        ctx.data_mut(|d| d.insert_persisted(id(), self.clone()));
        ctx.request_repaint();
    }
    fn is_pinned(&self, s: Screen) -> bool {
        self.pinned.iter().any(|r| r == s.route())
    }
    fn hidden(&self, s: Screen) -> bool {
        !protected(s) && self.hidden.iter().any(|r| r == s.route())
    }
    fn pin(&mut self, s: Screen) {
        let on = self.is_pinned(s);
        self.pinned.retain(|r| r != s.route());
        self.hidden.retain(|r| r != s.route());
        if !on {
            self.pinned.push(s.route().into());
        }
    }
    fn toggle(&mut self, s: Screen) {
        if protected(s) {
            return;
        }
        self.pinned.retain(|r| r != s.route());
        if self.hidden(s) {
            self.hidden.retain(|r| r != s.route())
        } else {
            self.hidden.push(s.route().into())
        }
    }
    pub fn items(&self, l: Lang) -> Vec<(Screen, Option<&'static str>)> {
        let mut items = Vec::new();
        for key in &self.pinned {
            if let Some(s) = Screen::NAV.into_iter().find(|s| {
                s.route() == key && !self.hidden(*s) && !items.iter().any(|(x, _)| x == s)
            }) {
                items.push((s, items.is_empty().then_some(l.tr("ЗАКРЕПЛЕНО", "PINNED"))));
            }
        }
        let mut heading = None;
        for s in Screen::NAV {
            if let Some(t) = s.sidebar_group(l) {
                heading = Some(t)
            }
            if !self.hidden(s) && !self.is_pinned(s) {
                items.push((s, heading.take()));
            }
        }
        items
    }
    pub fn menu(&mut self, ui: &mut Ui, l: Lang, s: Screen) {
        let label = if self.is_pinned(s) {
            l.tr("Открепить", "Unpin")
        } else {
            l.tr("Закрепить наверху", "Pin to top")
        };
        if ui.button(label).clicked() {
            self.pin(s);
            self.save(ui.ctx());
            ui.close();
        }
        if !protected(s)
            && ui
                .button(l.tr("Скрыть из меню", "Hide from sidebar"))
                .clicked()
        {
            self.toggle(s);
            self.save(ui.ctx());
            ui.close();
        }
        if !self.hidden.is_empty()
            && ui
                .button(l.tr("Вернуть скрытые пункты", "Restore hidden items"))
                .clicked()
        {
            self.hidden.clear();
            self.save(ui.ctx());
            ui.close();
        }
    }
}

pub fn settings(ui: &mut Ui, t: &Theme, l: Lang) {
    let mut a = get(ui.ctx());
    let before = a.clone();
    egui::Frame::new()
        .fill(t.palette.surface)
        .stroke(egui::Stroke::new(1., t.palette.border))
        .corner_radius(18)
        .inner_margin(18)
        .show(ui, |ui| {
            ui.set_width((ui.available_width()).min(722.));
            ui.spacing_mut().item_spacing = vec2(10., 12.);
            ui.label(
                RichText::new(l.tr("Стиль интерфейса", "Interface style"))
                    .font(theme::sans(16., 700))
                    .color(t.palette.text),
            );
            style_choices(ui, &mut a, t, l);
            if a.style == Style::Glass {
                use crate::flow::Motion;
                ui.label(
                    RichText::new(l.tr("Движение стекла", "Glass motion"))
                        .font(theme::sans(14., 600))
                        .color(t.palette.text),
                );
                ui.horizontal_wrapped(|ui| {
                    for (mode, title) in [
                        (Motion::Smooth, l.tr("Плавно", "Smooth")),
                        (Motion::Bounce, l.tr("Пружина", "Spring")),
                        (Motion::Cascade, l.tr("Каскад", "Cascade")),
                        (Motion::Off, l.tr("Без анимации", "Off")),
                    ] {
                        if ui
                            .add(
                                egui::Button::new(title)
                                    .selected(a.motion == mode)
                                    .min_size(vec2(0., 34.)),
                            )
                            .clicked()
                        {
                            a.motion = mode;
                        }
                    }
                });
            }
            ui.separator();
            sidebar_editor(ui, l, &mut a, t);
        });
    ui.add_space(16.);
    if a != before {
        a.save(ui.ctx());
    }
}
fn sidebar_editor(ui: &mut Ui, l: Lang, a: &mut Appearance, t: &Theme) {
    let heading = RichText::new(l.tr("Боковое меню", "Sidebar")).font(theme::sans(15., 650));
    egui::CollapsingHeader::new(heading).show(ui, |ui| {
        let hint = l.tr(
            "Закреплённые разделы появятся вверху.",
            "Pinned sections appear first.",
        );
        ui.label(RichText::new(hint).color(t.palette.text_secondary));
        for s in Screen::NAV {
            ui.push_id(s.route(), |ui| {
                ui.horizontal_wrapped(|ui| {
                    let mut visible = !a.hidden(s);
                    if ui
                        .add_enabled(!protected(s), egui::Checkbox::new(&mut visible, s.label(l)))
                        .changed()
                    {
                        a.toggle(s);
                    }
                    let pinned = a.is_pinned(s);
                    let label = if pinned {
                        l.tr("Открепить", "Unpin")
                    } else {
                        l.tr("Закрепить", "Pin")
                    };
                    if ui
                        .add_enabled(visible, egui::Button::new(label).selected(pinned))
                        .clicked()
                    {
                        a.pin(s)
                    }
                })
            });
        }
        if ui.button(l.tr("Сбросить меню", "Reset sidebar")).clicked() {
            a.pinned.clear();
            a.hidden.clear();
        }
    });
}

fn blend(a: Color32, b: Color32, t: f32) -> Color32 {
    let c = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgb(c(a.r(), b.r()), c(a.g(), b.g()), c(a.b(), b.b()))
}
impl Style {
    pub fn apply(self, t: &mut Theme) {
        let p = &mut t.palette;
        match self {
            Self::Classic => {}
            Self::Glass => {
                p.surface = p.surface.gamma_multiply(0.65);
                p.surface_strong = blend(p.surface_strong, p.text, 0.06).gamma_multiply(0.77);
                p.control = blend(p.control, p.text, 0.045).gamma_multiply(0.7);
                p.border = p.text.gamma_multiply(0.19);
                p.soft = p.soft.gamma_multiply(0.77);
            }
            Self::Material => {
                p.background = blend(p.background, p.accent, 0.035);
                p.surface = blend(p.background, p.accent, if t.dark { 0.055 } else { 0.07 });
                p.surface_strong = blend(p.surface, p.accent, 0.105);
                p.control = blend(p.surface, p.accent, 0.065);
                p.soft = blend(p.control, p.accent, 0.07);
                p.border = blend(p.surface, p.accent, 0.14);
                t.gradient = [p.background; 3];
            }
        }
    }
    pub fn backdrop(self, ui: &Ui, r: Rect, t: &Theme) {
        if self != Self::Glass {
            return;
        }
        let p = t.palette;
        let pointer = ui.input(|i| i.pointer.hover_pos().unwrap_or(r.center()));
        let drift = (pointer - r.center()) * 0.024;
        for (x, y, rx, ry, amt) in [
            (0.23, 0.08, 0.6, 0.55, 0.27),
            (0.96, 0.54, 0.48, 0.83, 0.19),
            (0.16, 1.08, 0.6, 0.5, 0.21),
        ] {
            let origin = r.min + vec2(r.width() * x, r.height() * y) + drift;
            let mut m = egui::Mesh::default();
            m.colored_vertex(origin, p.accent.gamma_multiply(amt));
            for n in 0..=96 {
                let theta = n as f32 * std::f32::consts::TAU / 96.;
                m.colored_vertex(
                    origin + vec2(r.width() * rx * theta.cos(), r.height() * ry * theta.sin()),
                    Color32::TRANSPARENT,
                );
                if n > 0 {
                    m.add_triangle(0, n, n + 1)
                }
            }
            ui.painter().add(egui::Shape::mesh(m));
        }
    }
}
pub fn remember_source(ctx: &Context, theme: &Theme) {
    ctx.data_mut(|d| d.insert_temp(Id::unique("style-base"), theme.clone()));
}

fn style_choices(ui: &mut Ui, a: &mut Appearance, t: &Theme, l: Lang) {
    let source = ui
        .data_mut(|d| d.get_temp::<Theme>(Id::unique("style-base")))
        .unwrap_or_else(|| t.clone());
    let total = ui.available_width();
    let cols = if total >= 530. {
        3
    } else if total >= 340. {
        2
    } else {
        1
    };
    let gap = 12.;
    let w = (total - (cols - 1) as f32 * gap) / cols as f32;
    let h = (w * 0.52).min(146.) + 48.;
    let (area, _) = ui.allocate_exact_size(
        vec2(
            total,
            if cols == 3 {
                h
            } else if cols == 2 {
                h * 2. + gap
            } else {
                3. * h + 2. * gap
            },
        ),
        egui::Sense::hover(),
    );
    for (i, (v, title)) in [
        (Style::Classic, "Nimbo"),
        (Style::Glass, l.tr("Жидкое стекло", "Liquid Glass")),
        (Style::Material, "Material 3"),
    ]
    .into_iter()
    .enumerate()
    {
        let r = Rect::from_min_size(
            area.min + vec2((i % cols) as f32 * (w + gap), (i / cols) as f32 * (h + gap)),
            vec2(w, h),
        );
        let choice = ui
            .interact(
                r,
                ui.scope_id().with(("style-choice", i)),
                egui::Sense::click(),
            )
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        if choice.clicked() {
            a.style = v;
        }
        let selected = a.style == v;
        choice
            .widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, selected, title));
        let p = t.palette;
        let border = if selected {
            p.accent
        } else if choice.hovered() {
            p.text_secondary
        } else {
            p.border
        };
        let painter = ui.painter();
        painter.rect(
            r,
            14,
            if selected {
                p.accent.gamma_multiply(0.08)
            } else {
                p.control
            },
            egui::Stroke::new(if selected { 1.6 } else { 1. }, border),
            egui::StrokeKind::Inside,
        );
        let mini = Rect::from_min_max(r.min + vec2(8., 8.), r.max - vec2(8., 40.));
        preview(ui, mini, v, &source);
        let mid = r.bottom() - 20.;
        painter.text(
            egui::pos2(r.left() + 12., mid),
            egui::Align2::LEFT_CENTER,
            title,
            theme::sans(if w < 190. { 12. } else { 13. }, 650),
            p.text,
        );
        let center = egui::pos2(r.right() - 20., mid);
        if selected {
            painter.circle_filled(center, 9., p.accent);
            painter.add(egui::Shape::line(
                vec![
                    center + vec2(-4., 0.),
                    center + vec2(-1., 3.),
                    center + vec2(4., -3.),
                ],
                egui::Stroke::new(1.7, p.on_accent()),
            ));
        } else {
            painter.circle_stroke(center, 8., egui::Stroke::new(1., p.text_secondary));
        }
    }
}
fn preview(ui: &Ui, r: Rect, style: Style, source: &Theme) {
    let paint = ui.painter_at(r);
    let mut theme = source.clone();
    style.apply(&mut theme);
    let p = theme.palette;
    let material = style == Style::Material;
    let glass = style == Style::Glass;
    let k = r.width() / 220.;
    let v = |x: f32, y: f32| r.min + vec2(x * r.width() / 220., y * r.height() / 118.);
    let box_at = |x, y, w, h| Rect::from_min_max(v(x, y), v(x + w, y + h));
    paint.rect_filled(r, 9, p.background);
    if glass {
        for (x, y, rad) in [(58., 20., 76.), (180., 95., 88.)] {
            for j in (1..=28).rev() {
                paint.circle_filled(
                    v(x, y),
                    rad * k * j as f32 / 28.,
                    p.accent.gamma_multiply(0.032),
                );
            }
        }
    }
    let pane = |rect: Rect, radius: u8, color| {
        paint.rect(
            rect,
            radius,
            color,
            egui::Stroke::new(if material { 0. } else { 0.85 }, p.border),
            egui::StrokeKind::Inside,
        );
    };
    pane(
        box_at(5., 5., 44., 108.),
        if material { 12 } else { 6 },
        p.surface,
    );
    paint.circle_filled(v(15., 16.), 4. * k, p.text);
    paint.rect_filled(box_at(22., 14., 19., 4.), 2, p.text);
    for j in 0..5 {
        let y = 31. + j as f32 * 15.;
        if j == 0 {
            paint.rect_filled(
                box_at(8., y - 6., 38., 12.),
                if material { 9 } else { 3 },
                p.accent.gamma_multiply(0.24),
            );
        }
        let ink = if j == 0 { p.accent } else { p.text_secondary };
        paint.circle_filled(v(15., y), 2. * k, ink);
        paint.rect_filled(box_at(21., y - 1.5, 17. + (j % 2) as f32 * 4., 3.), 2, ink);
    }
    paint.rect_filled(box_at(55., 10., 46., 5.), 3, p.text);
    for x in [195., 208.] {
        paint.circle_stroke(v(x, 12.), 3.8 * k, egui::Stroke::new(1., p.text_secondary));
    }
    let round = if material {
        13
    } else if glass {
        9
    } else {
        5
    };
    pane(box_at(55., 23., 159., 54.), round, p.surface);
    paint.rect_filled(box_at(63., 32., 29., 3.), 2, p.text_secondary);
    paint.rect_filled(box_at(63., 41., 51., 6.), 2, p.text);
    paint.rect_filled(
        box_at(63., 55., 62., 13.),
        if material { 8 } else { 4 },
        p.accent,
    );
    paint.rect_filled(box_at(78., 60., 31., 3.), 2, p.on_accent());
    let globe = paint.with_clip_rect(box_at(132., 26., 80., 50.).intersect(ui.clip_rect()));
    for j in 0..12 {
        let radius = 7. + j as f32 * 2.9;
        for i in 0..32 {
            let angle = (i as f32 / 32. + j as f32 * 0.004) * std::f32::consts::PI;
            globe.circle_filled(
                v(171. + angle.cos() * radius, 69. - angle.sin() * radius),
                0.75 * k,
                p.text.gamma_multiply(0.56),
            );
        }
    }
    globe.circle_filled(v(174., 47.), 3.3 * k, p.accent);
    for x in [55., 137.] {
        pane(box_at(x, 83., 77., 30.), round, p.surface);
        paint.rect_filled(box_at(x + 8., 91., 25., 3.), 2, p.text_secondary);
        paint.rect_filled(box_at(x + 8., 99., 36., 5.), 3, p.text);
        for j in 0..3 {
            let n = j as f32;
            paint.rect_filled(
                box_at(x + 55. + n * 5., 101. - 3. * n, 3., 4. + 3. * n),
                2,
                p.accent,
            );
        }
    }
    paint.rect_stroke(
        r,
        9,
        egui::Stroke::new(1., p.border),
        egui::StrokeKind::Inside,
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn nav_preferences() {
        let mut a = Appearance::default();
        a.toggle(Screen::Home);
        a.toggle(Screen::Settings);
        a.pin(Screen::Gaming);
        a.toggle(Screen::Zapret);
        let items = a.items(Lang::Ru);
        assert_eq!(items.len(), 10);
        assert_eq!(items[0].0, Screen::Gaming);
        assert!(items
            .iter()
            .any(|(s, label)| *s == Screen::Routing && label.is_some()));
        a.toggle(Screen::Gaming);
        assert!(!a.is_pinned(Screen::Gaming));
        let ctx = Context::default();
        a.style = Style::Glass;
        a.save(&ctx);
        assert!(a == get(&ctx));
    }
}
