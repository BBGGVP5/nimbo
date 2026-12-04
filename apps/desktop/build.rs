fn main() {
    let target_os = std::env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    if target_os == "windows" {
        let icon = "../ui/src-tauri/icons/icon.ico";
        println!("cargo:rerun-if-changed={icon}");
        let mut res = tauri_winres::WindowsResource::new();
        res.set_icon(icon);
        res.compile().expect("failed to embed Nimbo Windows icon");
    }
}
