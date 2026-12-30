//! Offline SVG flags, including servers whose names contain a regional pair.
use eframe::egui::{self, Rect};

const FLAGS: &[(&str, &[u8])] = &[
    ("AE", include_bytes!("../assets/flags/ae.svg")),
    ("AL", include_bytes!("../assets/flags/al.svg")),
    ("AM", include_bytes!("../assets/flags/am.svg")),
    ("AR", include_bytes!("../assets/flags/ar.svg")),
    ("AT", include_bytes!("../assets/flags/at.svg")),
    ("AU", include_bytes!("../assets/flags/au.svg")),
    ("AZ", include_bytes!("../assets/flags/az.svg")),
    ("BE", include_bytes!("../assets/flags/be.svg")),
    ("BG", include_bytes!("../assets/flags/bg.svg")),
    ("BR", include_bytes!("../assets/flags/br.svg")),
    ("BY", include_bytes!("../assets/flags/by.svg")),
    ("CA", include_bytes!("../assets/flags/ca.svg")),
    ("CH", include_bytes!("../assets/flags/ch.svg")),
    ("CL", include_bytes!("../assets/flags/cl.svg")),
    ("CN", include_bytes!("../assets/flags/cn.svg")),
    ("CY", include_bytes!("../assets/flags/cy.svg")),
    ("CZ", include_bytes!("../assets/flags/cz.svg")),
    ("DE", include_bytes!("../assets/flags/de.svg")),
    ("DK", include_bytes!("../assets/flags/dk.svg")),
    ("EE", include_bytes!("../assets/flags/ee.svg")),
    ("ES", include_bytes!("../assets/flags/es.svg")),
    ("FI", include_bytes!("../assets/flags/fi.svg")),
    ("FR", include_bytes!("../assets/flags/fr.svg")),
    ("GB", include_bytes!("../assets/flags/gb.svg")),
    ("GE", include_bytes!("../assets/flags/ge.svg")),
    ("GR", include_bytes!("../assets/flags/gr.svg")),
    ("HK", include_bytes!("../assets/flags/hk.svg")),
    ("HU", include_bytes!("../assets/flags/hu.svg")),
    ("ID", include_bytes!("../assets/flags/id.svg")),
    ("IE", include_bytes!("../assets/flags/ie.svg")),
    ("IL", include_bytes!("../assets/flags/il.svg")),
    ("IN", include_bytes!("../assets/flags/in.svg")),
    ("IS", include_bytes!("../assets/flags/is.svg")),
    ("IT", include_bytes!("../assets/flags/it.svg")),
    ("JP", include_bytes!("../assets/flags/jp.svg")),
    ("KG", include_bytes!("../assets/flags/kg.svg")),
    ("KR", include_bytes!("../assets/flags/kr.svg")),
    ("KZ", include_bytes!("../assets/flags/kz.svg")),
    ("LT", include_bytes!("../assets/flags/lt.svg")),
    ("LV", include_bytes!("../assets/flags/lv.svg")),
    ("MD", include_bytes!("../assets/flags/md.svg")),
    ("MX", include_bytes!("../assets/flags/mx.svg")),
    ("MY", include_bytes!("../assets/flags/my.svg")),
    ("NL", include_bytes!("../assets/flags/nl.svg")),
    ("NO", include_bytes!("../assets/flags/no.svg")),
    ("PL", include_bytes!("../assets/flags/pl.svg")),
    ("PT", include_bytes!("../assets/flags/pt.svg")),
    ("RO", include_bytes!("../assets/flags/ro.svg")),
    ("RS", include_bytes!("../assets/flags/rs.svg")),
    ("RU", include_bytes!("../assets/flags/ru.svg")),
    ("SE", include_bytes!("../assets/flags/se.svg")),
    ("SG", include_bytes!("../assets/flags/sg.svg")),
    ("SK", include_bytes!("../assets/flags/sk.svg")),
    ("TH", include_bytes!("../assets/flags/th.svg")),
    ("TR", include_bytes!("../assets/flags/tr.svg")),
    ("TW", include_bytes!("../assets/flags/tw.svg")),
    ("UA", include_bytes!("../assets/flags/ua.svg")),
    ("US", include_bytes!("../assets/flags/us.svg")),
    ("UZ", include_bytes!("../assets/flags/uz.svg")),
    ("VN", include_bytes!("../assets/flags/vn.svg")),
    ("ZA", include_bytes!("../assets/flags/za.svg")),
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
            if let Some(found) = FLAGS.iter().find(|(k, _)| *k == code) {
                return Some(found.0);
            }
        }
    }

    let upper = name.to_uppercase();
    for token in upper.split(|ch: char| !ch.is_alphabetic()) {
        let code = match token {
            "ФИНЛЯНДИЯ" | "FINLAND" | "HELSINKI" => "FI",
            "ПОЛЬША" | "POLAND" | "WARSAW" => "PL",
            "ГЕРМАНИЯ" | "GERMANY" | "FRANKFURT" => "DE",
            "НИДЕРЛАНДЫ" | "NETHERLANDS" | "AMSTERDAM" => "NL",
            "США" | "USA" => "US",
            "ВЕЛИКОБРИТАНИЯ" | "UK" => "GB",
            "РОССИЯ" | "RUSSIA" => "RU",
            "ЧЕХИЯ" => "CZ",
            "ТУРЦИЯ" => "TR",
            "ЭСТОНИЯ" => "EE",
            "ЛАТВИЯ" => "LV",
            "ШВЕЦИЯ" => "SE",
            "АЛБАНИЯ" => "AL",
            "ШВЕЙЦАРИЯ" => "CH",
            "КИТАЙ" => "CN",
            "РУМЫНИЯ" => "RO",
            "ФРАНЦИЯ" => "FR",
            // Avoid reading ordinary English words as country abbreviations.
            "IN" | "IS" | "NO" | "AT" | "BY" | "MY" | "IT" | "BE" | "AM" | "ID" | "TO" | "US"
                if !name.split(|c: char| !c.is_alphabetic()).any(|s| s == token) =>
            {
                continue
            }
            _ => token,
        };
        if let Some((country, _)) = FLAGS.iter().find(|(k, _)| *k == code) {
            return Some(country);
        }
    }
    None
}

pub fn title(name: &str) -> String {
    if country_code(name).is_some() {
        let cleaned: String = name
            .chars()
            .filter(|c| !(0x1f1e6..=0x1f1ff).contains(&(*c as u32)))
            .collect();
        if !cleaned.trim().is_empty() {
            return cleaned.trim().to_owned();
        }
    }
    name.to_owned()
}

pub fn paint(ui: &egui::Ui, rect: Rect, name: &str) {
    if let Some(code) = country_code(name) {
        if let Some((_, bytes)) = FLAGS.iter().find(|(k, _)| *k == code) {
            egui::Image::from_bytes(format!("bytes://country/{code}.svg"), *bytes)
                .fit_to_exact_size(rect.size())
                .corner_radius(3)
                .paint_at(ui, rect);
        }
    } else {
        ui.painter().circle_stroke(
            rect.center(),
            rect.height() * 0.45,
            egui::Stroke::new(1.3, ui.visuals().text_color()),
        );
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn identify_countries() {
        assert_eq!(country_code("🇱🇻 Рига"), Some("LV"));
        assert_eq!(country_code("Финляндия #1"), Some("FI"));
        assert_eq!(country_code("Авто EU #1"), None);
        assert_eq!(country_code("🇨🇳"), Some("CN"));
        assert_eq!(title("🇵🇱 Польша"), "Польша");
    }
}
