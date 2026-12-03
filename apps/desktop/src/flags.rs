//! Tiny vector flags for server rows. Server names usually carry a flag emoji
//! or an airport-style country code; both are recognised without network data.

use eframe::egui::{self, Color32, CornerRadius, Pos2, Rect, Stroke, Vec2};

const KNOWN: [&str; 26] = [
    "RU", "NL", "DE", "FI", "JP", "US", "GB", "FR", "SE", "PL", "TR", "SG", "HK", "KR", "CA", "CH",
    "AT", "CZ", "IT", "ES", "NO", "DK", "RO", "UA", "KZ", "AE",
];

pub fn country_code(name: &str) -> Option<&'static str> {
    let chars: Vec<char> = name.chars().collect();
    for pair in chars.windows(2) {
        let (a, b) = (pair[0] as u32, pair[1] as u32);
        if (0x1F1E6..=0x1F1FF).contains(&a) && (0x1F1E6..=0x1F1FF).contains(&b) {
            let letters = [
                char::from_u32('A' as u32 + (a - 0x1F1E6)).unwrap_or('?'),
                char::from_u32('A' as u32 + (b - 0x1F1E6)).unwrap_or('?'),
            ];
            let code: String = letters.iter().collect();
            if let Some(found) = KNOWN.iter().find(|known| **known == code) {
                return Some(found);
            }
        }
    }
    let upper = name.to_uppercase();
    KNOWN.iter().copied().find(|code| {
        upper
            .split(|ch: char| !ch.is_ascii_alphabetic())
            .any(|token| token == *code)
    })
}

pub fn paint(ui: &egui::Ui, rect: Rect, name: &str) {
    let painter = ui.painter();
    let code = country_code(name).unwrap_or("");
    let radius = CornerRadius::same(3);
    match code {
        "RU" => stripes(
            painter,
            rect,
            &[
                Color32::WHITE,
                Color32::from_rgb(0, 57, 166),
                Color32::from_rgb(213, 43, 30),
            ],
            true,
        ),
        "NL" => stripes(
            painter,
            rect,
            &[
                Color32::from_rgb(174, 28, 40),
                Color32::WHITE,
                Color32::from_rgb(33, 70, 139),
            ],
            true,
        ),
        "DE" => stripes(
            painter,
            rect,
            &[
                Color32::BLACK,
                Color32::from_rgb(221, 0, 0),
                Color32::from_rgb(255, 206, 0),
            ],
            true,
        ),
        "FR" => stripes(
            painter,
            rect,
            &[
                Color32::from_rgb(0, 35, 149),
                Color32::WHITE,
                Color32::from_rgb(237, 41, 57),
            ],
            false,
        ),
        "IT" => stripes(
            painter,
            rect,
            &[
                Color32::from_rgb(0, 146, 70),
                Color32::WHITE,
                Color32::from_rgb(206, 43, 55),
            ],
            false,
        ),
        "IE" => stripes(
            painter,
            rect,
            &[
                Color32::from_rgb(22, 155, 98),
                Color32::WHITE,
                Color32::from_rgb(255, 136, 62),
            ],
            false,
        ),
        "BE" => stripes(
            painter,
            rect,
            &[
                Color32::BLACK,
                Color32::from_rgb(253, 218, 36),
                Color32::from_rgb(239, 51, 64),
            ],
            false,
        ),
        "AT" => stripes(
            painter,
            rect,
            &[
                Color32::from_rgb(237, 41, 57),
                Color32::WHITE,
                Color32::from_rgb(237, 41, 57),
            ],
            true,
        ),
        "PL" => stripes(
            painter,
            rect,
            &[Color32::WHITE, Color32::from_rgb(220, 20, 60)],
            true,
        ),
        "SE" => cross(
            painter,
            rect,
            Color32::from_rgb(0, 106, 167),
            Color32::from_rgb(254, 204, 2),
        ),
        "FI" => cross(painter, rect, Color32::WHITE, Color32::from_rgb(0, 53, 128)),
        "NO" => cross(
            painter,
            rect,
            Color32::from_rgb(186, 12, 47),
            Color32::WHITE,
        ),
        "DK" => cross(
            painter,
            rect,
            Color32::from_rgb(198, 12, 48),
            Color32::WHITE,
        ),
        "CH" => {
            painter.rect_filled(rect, radius, Color32::from_rgb(218, 41, 28));
            let bar = rect.width() * 0.18;
            let long = rect.width() * 0.5;
            painter.rect_filled(
                Rect::from_center_size(rect.center(), Vec2::new(long, bar)),
                CornerRadius::same(1),
                Color32::WHITE,
            );
            painter.rect_filled(
                Rect::from_center_size(rect.center(), Vec2::new(bar, long)),
                CornerRadius::same(1),
                Color32::WHITE,
            );
        }
        "JP" => {
            painter.rect_filled(rect, radius, Color32::WHITE);
            painter.circle_filled(
                rect.center(),
                rect.width() * 0.28,
                Color32::from_rgb(188, 0, 45),
            );
        }
        "TR" => {
            painter.rect_filled(rect, radius, Color32::from_rgb(227, 10, 23));
            painter.circle_filled(
                rect.center() + Vec2::new(-1.0, 0.0),
                rect.width() * 0.28,
                Color32::WHITE,
            );
            painter.circle_filled(
                rect.center() + Vec2::new(1.6, 0.0),
                rect.width() * 0.23,
                Color32::from_rgb(227, 10, 23),
            );
        }
        "SG" => stripes(
            painter,
            rect,
            &[Color32::from_rgb(239, 51, 64), Color32::WHITE],
            true,
        ),
        "HK" => {
            painter.rect_filled(rect, radius, Color32::from_rgb(222, 41, 16));
            painter.circle_filled(rect.center(), rect.width() * 0.2, Color32::WHITE);
        }
        "KR" => {
            painter.rect_filled(rect, radius, Color32::WHITE);
            painter.circle_filled(
                rect.center(),
                rect.width() * 0.25,
                Color32::from_rgb(205, 46, 58),
            );
            painter.circle_filled(
                rect.center() + Vec2::new(0.0, rect.width() * 0.12),
                rect.width() * 0.13,
                Color32::from_rgb(0, 71, 160),
            );
        }
        "CA" => {
            painter.rect_filled(rect, radius, Color32::WHITE);
            painter.rect_filled(
                Rect::from_min_max(
                    rect.left_top(),
                    Pos2::new(rect.left() + rect.width() * 0.27, rect.bottom()),
                ),
                CornerRadius::ZERO,
                Color32::from_rgb(255, 0, 0),
            );
            painter.rect_filled(
                Rect::from_min_max(
                    Pos2::new(rect.right() - rect.width() * 0.27, rect.top()),
                    rect.right_bottom(),
                ),
                CornerRadius::ZERO,
                Color32::from_rgb(255, 0, 0),
            );
            painter.circle_filled(
                rect.center(),
                rect.width() * 0.14,
                Color32::from_rgb(255, 0, 0),
            );
        }
        "US" => {
            painter.rect_filled(rect, radius, Color32::WHITE);
            let stripe = rect.height() / 7.0;
            for index in 0..7 {
                if index % 2 == 0 {
                    painter.rect_filled(
                        Rect::from_min_size(
                            Pos2::new(rect.left(), rect.top() + stripe * index as f32),
                            Vec2::new(rect.width(), stripe),
                        ),
                        CornerRadius::ZERO,
                        Color32::from_rgb(178, 34, 52),
                    );
                }
            }
            painter.rect_filled(
                Rect::from_min_size(
                    rect.left_top(),
                    Vec2::new(rect.width() * 0.42, stripe * 4.0),
                ),
                CornerRadius::ZERO,
                Color32::from_rgb(60, 59, 110),
            );
        }
        "GB" => {
            painter.rect_filled(rect, radius, Color32::from_rgb(1, 33, 105));
            let w = rect.width();
            let h = rect.height();
            painter.line_segment(
                [rect.left_top(), rect.right_bottom()],
                Stroke::new(w * 0.22, Color32::WHITE),
            );
            painter.line_segment(
                [rect.right_top(), rect.left_bottom()],
                Stroke::new(w * 0.22, Color32::WHITE),
            );
            painter.line_segment(
                [rect.left_top(), rect.right_bottom()],
                Stroke::new(w * 0.12, Color32::from_rgb(200, 16, 46)),
            );
            painter.line_segment(
                [rect.right_top(), rect.left_bottom()],
                Stroke::new(w * 0.12, Color32::from_rgb(200, 16, 46)),
            );
            painter.line_segment(
                [
                    Pos2::new(rect.center().x, rect.top()),
                    Pos2::new(rect.center().x, rect.bottom()),
                ],
                Stroke::new(w * 0.22, Color32::WHITE),
            );
            painter.line_segment(
                [
                    Pos2::new(rect.left(), rect.center().y),
                    Pos2::new(rect.right(), rect.center().y),
                ],
                Stroke::new(h * 0.22, Color32::WHITE),
            );
            painter.line_segment(
                [
                    Pos2::new(rect.center().x, rect.top()),
                    Pos2::new(rect.center().x, rect.bottom()),
                ],
                Stroke::new(w * 0.12, Color32::from_rgb(200, 16, 46)),
            );
            painter.line_segment(
                [
                    Pos2::new(rect.left(), rect.center().y),
                    Pos2::new(rect.right(), rect.center().y),
                ],
                Stroke::new(h * 0.12, Color32::from_rgb(200, 16, 46)),
            );
        }
        "CZ" => {
            painter.rect_filled(rect, radius, Color32::WHITE);
            painter.rect_filled(
                Rect::from_min_max(Pos2::new(rect.left(), rect.center().y), rect.right_bottom()),
                CornerRadius::ZERO,
                Color32::from_rgb(215, 20, 26),
            );
            painter.add(egui::Shape::convex_polygon(
                vec![
                    rect.left_top(),
                    Pos2::new(rect.center().x, rect.center().y),
                    rect.left_bottom(),
                ],
                Color32::from_rgb(17, 69, 126),
                Stroke::NONE,
            ));
        }
        "ES" => stripes(
            painter,
            rect,
            &[
                Color32::from_rgb(170, 21, 27),
                Color32::from_rgb(241, 191, 0),
                Color32::from_rgb(170, 21, 27),
            ],
            true,
        ),
        "RO" => stripes(
            painter,
            rect,
            &[
                Color32::from_rgb(0, 43, 127),
                Color32::from_rgb(252, 209, 22),
                Color32::from_rgb(206, 17, 38),
            ],
            false,
        ),
        "UA" => stripes(
            painter,
            rect,
            &[
                Color32::from_rgb(0, 87, 183),
                Color32::from_rgb(255, 215, 0),
            ],
            true,
        ),
        "KZ" => {
            painter.rect_filled(rect, radius, Color32::from_rgb(0, 171, 199));
            painter.circle_filled(
                rect.center(),
                rect.width() * 0.22,
                Color32::from_rgb(251, 189, 8),
            );
        }
        "AE" => {
            painter.rect_filled(rect, radius, Color32::WHITE);
            painter.rect_filled(
                Rect::from_min_max(
                    Pos2::new(rect.left(), rect.top()),
                    Pos2::new(rect.left() + rect.width() * 0.28, rect.bottom()),
                ),
                CornerRadius::ZERO,
                Color32::from_rgb(255, 0, 0),
            );
            painter.rect_filled(
                Rect::from_min_max(
                    Pos2::new(rect.left() + rect.width() * 0.28, rect.top()),
                    Pos2::new(rect.right(), rect.top() + rect.height() / 3.0),
                ),
                CornerRadius::ZERO,
                Color32::from_rgb(0, 115, 47),
            );
            painter.rect_filled(
                Rect::from_min_max(
                    Pos2::new(
                        rect.left() + rect.width() * 0.28,
                        rect.bottom() - rect.height() / 3.0,
                    ),
                    rect.right_bottom(),
                ),
                CornerRadius::ZERO,
                Color32::BLACK,
            );
        }
        _ => {
            painter.rect_filled(rect, radius, Color32::from_rgb(60, 64, 72));
            painter.circle_stroke(
                rect.center(),
                rect.width() * 0.28,
                Stroke::new(1.2, Color32::from_rgb(200, 204, 212)),
            );
        }
    }
    painter.rect_stroke(
        rect,
        radius,
        Stroke::new(1.0, Color32::from_black_alpha(60)),
        egui::StrokeKind::Inside,
    );
}

fn stripes(painter: &egui::Painter, rect: Rect, colors: &[Color32], horizontal: bool) {
    let count = colors.len() as f32;
    for (index, color) in colors.iter().enumerate() {
        let rect = if horizontal {
            Rect::from_min_size(
                Pos2::new(
                    rect.left(),
                    rect.top() + rect.height() * index as f32 / count,
                ),
                Vec2::new(rect.width(), rect.height() / count),
            )
        } else {
            Rect::from_min_size(
                Pos2::new(
                    rect.left() + rect.width() * index as f32 / count,
                    rect.top(),
                ),
                Vec2::new(rect.width() / count, rect.height()),
            )
        };
        painter.rect_filled(rect, CornerRadius::ZERO, *color);
    }
}

fn cross(painter: &egui::Painter, rect: Rect, field: Color32, cross: Color32) {
    painter.rect_filled(rect, CornerRadius::same(3), field);
    let w = rect.width();
    let h = rect.height();
    painter.rect_filled(
        Rect::from_min_size(
            Pos2::new(rect.left(), rect.center().y - h * 0.14),
            Vec2::new(w, h * 0.28),
        ),
        CornerRadius::ZERO,
        cross,
    );
    painter.rect_filled(
        Rect::from_min_size(
            Pos2::new(rect.left() + w * 0.32, rect.top()),
            Vec2::new(w * 0.2, h),
        ),
        CornerRadius::ZERO,
        cross,
    );
}
