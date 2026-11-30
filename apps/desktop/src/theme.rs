//! Design tokens for the native shell.
//!
//! The New Year pack is the same `themes/new-year.json` used by Android, iOS and
//! the React desktop shell; see `docs/themes.md` for the role mapping.

use std::sync::OnceLock;

use eframe::egui::{self, Color32, CornerRadius, Stroke};
use nimbo_desktop_core::state::ThemeMode;
use serde::Deserialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Palette {
    pub background: Color32,
    pub background_deep: Color32,
    pub surface: Color32,
    pub surface_strong: Color32,
    pub control: Color32,
    pub soft: Color32,
    pub border: Color32,
    pub text: Color32,
    pub text_secondary: Color32,
    pub accent: Color32,
    pub accent_ice: Color32,
    pub green: Color32,
    pub amber: Color32,
    pub red: Color32,
}

impl Palette {
    /// Text color that stays readable on top of `background`.
    ///
    /// Picks dark ink or white by whichever gives the higher contrast ratio,
    /// so fills like the light blue accent or the green connected state keep
    /// their labels legible in both themes.
    pub fn on(&self, background: Color32) -> Color32 {
        let lum = luminance(background);
        let on_ink = (lum + 0.05) / 0.05;
        let on_white = 1.05 / (lum + 0.05);
        if on_ink >= on_white {
            Color32::from_rgb(12, 14, 20)
        } else {
            Color32::WHITE
        }
    }

    pub fn on_accent(&self) -> Color32 {
        self.on(self.accent)
    }
}

#[derive(Debug, Clone)]
pub struct Theme {
    pub dark: bool,
    pub seasonal: bool,
    pub palette: Palette,
    pub gradient: [Color32; 3],
    pub garland: Color32,
    pub snow: Color32,
}

#[derive(Debug, Clone, Copy)]
pub struct ThemeOptions {
    pub mode: ThemeMode,
    pub seasonal: bool,
    pub accent: Option<Color32>,
    pub system_dark: bool,
}

pub fn resolve(options: ThemeOptions) -> Theme {
    let dark = match options.mode {
        ThemeMode::Dark | ThemeMode::Black => true,
        ThemeMode::Light => false,
        ThemeMode::System => options.system_dark,
    };
    let black = matches!(options.mode, ThemeMode::Black);

    if options.seasonal {
        let pack = new_year_pack();
        let roles = if dark { &pack.dark } else { &pack.light };
        let mut palette = roles.palette();
        if let Some(accent) = options.accent {
            palette.accent = accent;
        }
        if black {
            palette.background = Color32::BLACK;
            palette.background_deep = Color32::BLACK;
        }
        let gradient = if dark {
            pack.gradient.dark.clone()
        } else {
            pack.gradient.light.clone()
        };
        return Theme {
            dark,
            seasonal: true,
            palette,
            gradient: gradient.map(parse_or),
            garland: parse_or(pack.decoration.garland.clone()),
            snow: parse_or(pack.decoration.snow.clone()),
        };
    }

    let mut palette = if dark { dark_palette() } else { light_palette() };
    if black {
        palette.background = Color32::BLACK;
        palette.background_deep = Color32::BLACK;
        palette.surface = Color32::from_rgb(10, 10, 12);
        palette.surface_strong = Color32::from_rgb(16, 16, 20);
        palette.control = Color32::from_rgb(22, 22, 27);
        palette.soft = Color32::from_rgb(28, 28, 34);
        palette.border = Color32::from_rgb(44, 44, 52);
    }
    if let Some(accent) = options.accent {
        palette.accent = accent;
    }
    Theme {
        dark,
        seasonal: false,
        gradient: if dark {
            [
                palette.background,
                Color32::from_rgb(18, 22, 36),
                palette.background_deep,
            ]
        } else {
            [
                palette.background,
                Color32::from_rgb(240, 246, 255),
                palette.background_deep,
            ]
        },
        garland: palette.accent,
        snow: Color32::from_rgb(232, 242, 255),
        palette,
    }
}

pub fn dark_palette() -> Palette {
    Palette {
        background: Color32::from_rgb(11, 13, 18),
        background_deep: Color32::from_rgb(7, 8, 12),
        surface: Color32::from_rgb(18, 21, 28),
        surface_strong: Color32::from_rgb(24, 28, 37),
        control: Color32::from_rgb(31, 35, 46),
        soft: Color32::from_rgb(39, 44, 57),
        border: Color32::from_rgb(52, 58, 74),
        text: Color32::from_rgb(240, 243, 249),
        text_secondary: Color32::from_rgb(160, 168, 184),
        accent: Color32::from_rgb(117, 167, 255),
        accent_ice: Color32::from_rgb(156, 208, 255),
        green: Color32::from_rgb(108, 224, 166),
        amber: Color32::from_rgb(244, 206, 122),
        red: Color32::from_rgb(255, 157, 163),
    }
}

pub fn light_palette() -> Palette {
    Palette {
        background: Color32::from_rgb(243, 246, 251),
        background_deep: Color32::from_rgb(232, 237, 246),
        surface: Color32::from_rgb(255, 255, 255),
        surface_strong: Color32::from_rgb(248, 250, 254),
        control: Color32::from_rgb(237, 241, 248),
        soft: Color32::from_rgb(226, 232, 243),
        border: Color32::from_rgb(203, 212, 228),
        text: Color32::from_rgb(18, 24, 38),
        text_secondary: Color32::from_rgb(84, 96, 118),
        accent: Color32::from_rgb(49, 106, 214),
        accent_ice: Color32::from_rgb(11, 108, 132),
        green: Color32::from_rgb(23, 107, 71),
        amber: Color32::from_rgb(122, 82, 0),
        red: Color32::from_rgb(179, 38, 30),
    }
}

pub fn apply(ctx: &egui::Context, theme: &Theme) {
    let palette = &theme.palette;
    let kind = if theme.dark {
        egui::Theme::Dark
    } else {
        egui::Theme::Light
    };
    ctx.set_theme(if theme.dark {
        egui::ThemePreference::Dark
    } else {
        egui::ThemePreference::Light
    });
    let mut style = (*ctx.style_of(kind)).clone();
    let mut visuals = if theme.dark {
        egui::Visuals::dark()
    } else {
        egui::Visuals::light()
    };
    visuals.panel_fill = palette.surface;
    visuals.window_fill = palette.surface_strong;
    visuals.faint_bg_color = palette.soft;
    visuals.extreme_bg_color = palette.background_deep;
    visuals.window_stroke = Stroke::new(1.0, palette.border);
    visuals.window_corner_radius = CornerRadius::same(18);
    visuals.menu_corner_radius = CornerRadius::same(12);
    visuals.override_text_color = Some(palette.text);
    visuals.hyperlink_color = palette.accent_ice;
    visuals.selection.bg_fill = palette.accent;
    visuals.selection.stroke = Stroke::new(1.0, palette.on_accent());
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0, palette.text);
    visuals.widgets.noninteractive.bg_fill = palette.surface_strong;
    visuals.widgets.noninteractive.weak_bg_fill = palette.surface;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, palette.border);
    visuals.widgets.inactive.weak_bg_fill = palette.control;
    visuals.widgets.inactive.bg_fill = palette.control;
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0, palette.text_secondary);
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, palette.border);
    visuals.widgets.hovered.weak_bg_fill = palette.soft;
    visuals.widgets.hovered.bg_fill = palette.soft;
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0, palette.text);
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, palette.accent);
    visuals.widgets.active.weak_bg_fill = palette.soft;
    visuals.widgets.active.bg_fill = palette.accent;
    visuals.widgets.active.fg_stroke = Stroke::new(1.0, palette.on_accent());
    visuals.widgets.active.bg_stroke = Stroke::new(1.0, palette.accent);
    style.visuals = visuals;
    style.spacing.item_spacing = egui::vec2(10.0, 8.0);
    style.spacing.button_padding = egui::vec2(14.0, 9.0);
    style.spacing.interact_size.y = 36.0;
    style.text_styles = [
        (egui::TextStyle::Heading, egui::FontId::new(25.0, display_family())),
        (egui::TextStyle::Body, egui::FontId::new(14.5, egui::FontFamily::Proportional)),
        (egui::TextStyle::Button, egui::FontId::new(14.5, egui::FontFamily::Proportional)),
        (egui::TextStyle::Small, egui::FontId::new(12.5, egui::FontFamily::Proportional)),
        (egui::TextStyle::Monospace, egui::FontId::new(13.0, egui::FontFamily::Monospace)),
    ]
    .into();
    ctx.set_style_of(kind, style);
}

pub fn display_family() -> egui::FontFamily {
    egui::FontFamily::Name("display".into())
}

pub fn install_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    fonts.font_data.insert(
        "golos".into(),
        egui::FontData::from_static(include_bytes!(
            "../../ui/src/assets/fonts/font-2.ttf"
        ))
        .into(),
    );
    fonts.font_data.insert(
        "golos-regular".into(),
        egui::FontData::from_static(include_bytes!(
            "../../ui/src/assets/fonts/font-1.ttf"
        ))
        .into(),
    );
    fonts.font_data.insert(
        "manrope".into(),
        egui::FontData::from_static(include_bytes!(
            "../../ui/src/assets/fonts/font-8.ttf"
        ))
        .into(),
    );
    fonts.font_data.insert(
        "manrope-heavy".into(),
        egui::FontData::from_static(include_bytes!(
            "../../ui/src/assets/fonts/font-9.ttf"
        ))
        .into(),
    );
    fonts
        .families
        .entry(egui::FontFamily::Proportional)
        .or_default()
        .insert(0, "golos-regular".into());
    fonts
        .families
        .entry(egui::FontFamily::Name("display".into()))
        .or_default()
        .insert(0, "manrope-heavy".into());
    fonts
        .families
        .entry(egui::FontFamily::Name("display-medium".into()))
        .or_default()
        .insert(0, "manrope".into());
    ctx.set_fonts(fonts);
}

pub fn parse_hex(value: &str) -> Option<Color32> {
    let hex = value.trim().trim_start_matches('#');
    if hex.len() != 6 {
        return None;
    }
    let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
    let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
    let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
    Some(Color32::from_rgb(r, g, b))
}

fn parse_or(value: String) -> Color32 {
    parse_hex(&value).unwrap_or(Color32::GRAY)
}

fn luminance(color: Color32) -> f32 {
    let channel = |value: u8| {
        let value = f32::from(value) / 255.0;
        if value <= 0.039_28 {
            value / 12.92
        } else {
            ((value + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * channel(color.r()) + 0.7152 * channel(color.g()) + 0.0722 * channel(color.b())
}

/// December 1 through January 15 inclusive.
pub fn is_new_year_season(month: u32, day: u32) -> bool {
    month == 12 || (month == 1 && (1..=15).contains(&day))
}

/// UTC month/day from the Unix epoch, using the civil-from-days algorithm.
pub fn utc_month_day(epoch_millis: u64) -> (u32, u32) {
    let days = (epoch_millis / 86_400_000) as i64;
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let _ = y;
    (month as u32, day as u32)
}

pub fn seasonal_hint_visible(now_millis: u64, seasonal: bool, dismissed: bool) -> bool {
    if seasonal || dismissed {
        return false;
    }
    let (month, day) = utc_month_day(now_millis);
    is_new_year_season(month, day)
}

#[derive(Debug, Deserialize)]
struct NewYearPack {
    dark: Roles,
    light: Roles,
    gradient: Gradients,
    decoration: Decoration,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Roles {
    background: String,
    background_deep: String,
    surface: String,
    surface_strong: String,
    control: String,
    soft: String,
    border: String,
    text: String,
    text_secondary: String,
    accent: String,
    accent_ice: String,
    green: String,
    amber: String,
    red: String,
}

impl Roles {
    fn palette(&self) -> Palette {
        Palette {
            background: parse_or(self.background.clone()),
            background_deep: parse_or(self.background_deep.clone()),
            surface: parse_or(self.surface.clone()),
            surface_strong: parse_or(self.surface_strong.clone()),
            control: parse_or(self.control.clone()),
            soft: parse_or(self.soft.clone()),
            border: parse_or(self.border.clone()),
            text: parse_or(self.text.clone()),
            text_secondary: parse_or(self.text_secondary.clone()),
            accent: parse_or(self.accent.clone()),
            accent_ice: parse_or(self.accent_ice.clone()),
            green: parse_or(self.green.clone()),
            amber: parse_or(self.amber.clone()),
            red: parse_or(self.red.clone()),
        }
    }
}

#[derive(Debug, Deserialize)]
struct Gradients {
    dark: [String; 3],
    light: [String; 3],
}

#[derive(Debug, Deserialize)]
struct Decoration {
    garland: String,
    snow: String,
}

fn new_year_pack() -> &'static NewYearPack {
    static PACK: OnceLock<NewYearPack> = OnceLock::new();
    PACK.get_or_init(|| {
        serde_json::from_str(include_str!("../../../themes/new-year.json"))
            .expect("themes/new-year.json is valid")
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_year_season_is_december_and_early_january() {
        assert!(is_new_year_season(12, 1));
        assert!(is_new_year_season(12, 31));
        assert!(is_new_year_season(1, 1));
        assert!(is_new_year_season(1, 15));
        assert!(!is_new_year_season(1, 16));
        assert!(!is_new_year_season(11, 30));
        assert!(!is_new_year_season(2, 1));
    }

    #[test]
    fn utc_month_day_matches_known_epochs() {
        assert_eq!(utc_month_day(0), (1, 1));
        // 2026-11-30T00:00:00Z
        assert_eq!(utc_month_day(1_796_006_400_000), (11, 30));
        // 2026-12-01T00:00:00Z
        assert_eq!(utc_month_day(1_796_092_800_000), (12, 1));
        // leap day 2028-02-29T12:00:00Z
        assert_eq!(utc_month_day(1_835_464_800_000), (2, 29));
    }

    #[test]
    fn hint_appears_only_outside_the_pack_and_only_in_season() {
        assert!(seasonal_hint_visible(1_796_092_800_000, false, false));
        assert!(!seasonal_hint_visible(1_796_092_800_000, true, false));
        assert!(!seasonal_hint_visible(1_796_092_800_000, false, true));
        assert!(!seasonal_hint_visible(1_779_000_000_000, false, false));
    }

    #[test]
    fn seasonal_pack_keeps_wcag_contrast_for_body_text() {
        for dark in [true, false] {
            let theme = resolve(ThemeOptions {
                mode: if dark { ThemeMode::Dark } else { ThemeMode::Light },
                seasonal: true,
                accent: None,
                system_dark: dark,
            });
            let contrast = contrast_ratio(theme.palette.text, theme.palette.surface);
            assert!(contrast >= 4.5, "text/surface contrast {contrast}");
            let secondary = contrast_ratio(theme.palette.text_secondary, theme.palette.surface);
            assert!(secondary >= 4.5, "secondary/surface contrast {secondary}");
        }
    }

    #[test]
    fn new_year_pack_overrides_black_but_keeps_canvas_black() {
        let theme = resolve(ThemeOptions {
            mode: ThemeMode::Black,
            seasonal: true,
            accent: None,
            system_dark: true,
        });
        assert_eq!(theme.palette.background, Color32::BLACK);
        assert!(theme.seasonal);
    }

    fn contrast_ratio(a: Color32, b: Color32) -> f32 {
        let (la, lb) = (luminance(a), luminance(b));
        let (light, dark) = if la > lb { (la, lb) } else { (lb, la) };
        (light + 0.05) / (dark + 0.05)
    }
}
