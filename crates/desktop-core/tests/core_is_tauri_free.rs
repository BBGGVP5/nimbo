//! `nimbo-desktop-core` must stay free of Tauri so the egui shell can reuse it.

#[test]
fn manifest_has_no_tauri_wry_or_webkit_dependencies() {
    let manifest = include_str!("../Cargo.toml");
    let mut in_dependencies = false;
    for line in manifest.lines() {
        let line = line.trim();
        if line.starts_with('[') {
            in_dependencies = line == "[dependencies]" || line.starts_with("[target.");
            continue;
        }
        if !in_dependencies || line.starts_with('#') {
            continue;
        }
        for forbidden in ["tauri", "wry", "webkit2gtk"] {
            assert!(
                !line.starts_with(forbidden),
                "desktop core must not depend on {forbidden}: {line}"
            );
        }
    }
}
