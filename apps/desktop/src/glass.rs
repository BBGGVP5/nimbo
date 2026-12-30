//! Glass highlights stay in the same paint slot as their surface. In particular
//! they never cover text, child controls, the map or another window.
use crate::{flow::Motion, model::AppView};
use egui::{Context, Rect, Stroke, StrokeKind, Ui};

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

/// Draw a single edge behind the entire rail. No postprocessing pass over
/// arbitrary rectangles: flags, list items, plots and icons keep their own paint.
pub fn sidebar(ui: &Ui, pane: Rect, view: &AppView) {
    let p = view.theme.palette;
    let motion = crate::appearance::get(ui.ctx()).motion;
    let moving = view.settings.prefs.nav_icon_motion && motion != Motion::Off;
    let hovered = ui.input(|i| i.pointer.hover_pos().is_some_and(|pos| pane.contains(pos)));
    let focus = if moving {
        ui.ctx().animate_bool_with_time(
            ui.scope_id().with("sidebar-glass"),
            hovered,
            match motion {
                Motion::Bounce => 0.1,
                Motion::Cascade => 0.24,
                _ => 0.16,
            },
        )
    } else {
        0.
    };
    ui.painter().rect(
        pane,
        22,
        p.surface.gamma_multiply(0.7 + 0.1 * focus),
        Stroke::new(1., p.text.gamma_multiply(0.075 + 0.035 * focus)),
        StrokeKind::Inside,
    );
}

/// Reflect interaction at the edge, never over the button label.
pub fn highlight(ui: &Ui, response: &egui::Response, theme: &crate::theme::Theme, radius: u8) {
    if !response.hovered() || !active(ui) {
        return;
    }
    let strength = if response.is_pointer_button_down_on() {
        0.34
    } else {
        0.18
    };
    ui.painter().rect_stroke(
        response.rect,
        radius,
        Stroke::new(1., theme.palette.text.gamma_multiply(strength)),
        StrokeKind::Inside,
    );
}
