#[path = "src/awg_payload.rs"]
mod awg_payload;
mod mihomo_bundle;

fn main() {
    println!("cargo:rerun-if-changed=windows-app-manifest.xml");
    println!("cargo:rerun-if-env-changed=TARGET");

    let target = std::env::var("TARGET").expect("TARGET env var is required");
    println!("cargo:rustc-env=NIMBO_TARGET_TRIPLE={target}");
    prepare_awg(&target);
    prepare_optional_tun();
    mihomo_bundle::prepare(&target);

    embed_windows_resources();
}

#[cfg(windows)]
fn embed_windows_resources() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let icon = "../../ui/src-tauri/icons/icon.ico";
        println!("cargo:rerun-if-changed={icon}");
        let mut res = tauri_winres::WindowsResource::new();
        res.set_icon(icon);
        res.set_manifest(include_str!("windows-app-manifest.xml"));
        res.compile()
            .expect("failed to compile Nimbo Setup Windows resources");
    }
}

#[cfg(not(windows))]
fn embed_windows_resources() {}

fn prepare_awg(target: &str) {
    use std::path::PathBuf;
    let layout = awg_payload::target_layout(target).expect("unsupported AWG installer target");
    let root = PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").unwrap())
        .join("../../ui/src-tauri/resources/awg")
        .join(layout.platform);
    let binary = root.join(layout.filename);
    let manifest = root.join(format!("{}.manifest.json", layout.filename));
    println!("cargo:rerun-if-changed=src/awg_payload.rs");
    for path in [&binary, &manifest] {
        println!("cargo:rerun-if-changed={}", path.display());
    }
    let bytes = std::fs::read(&binary).unwrap_or_else(|error| {
        panic!(
            "Missing AWG payload {}: {error}; build the matching Nimbo UI payload first",
            binary.display()
        )
    });
    let metadata = std::fs::read(&manifest).expect("AWG payload manifest is required");
    awg_payload::verify(&bytes, &metadata, target).expect("Invalid AWG custom installer payload");
    println!(
        "cargo:rustc-env=NIMBO_INSTALLER_AWG_BINARY={}",
        binary.display()
    );
    println!(
        "cargo:rustc-env=NIMBO_INSTALLER_AWG_MANIFEST={}",
        manifest.display()
    );
}

fn prepare_optional_tun() {
    use std::path::PathBuf;
    let out_dir = PathBuf::from(std::env::var_os("OUT_DIR").expect("OUT_DIR is required"));
    let out_file = out_dir.join("optional_tun.rs");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        std::fs::write(&out_file, "").expect("write empty optional_tun.rs");
        return;
    }

    let manifest_dir =
        PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR"));
    let tun_dir = manifest_dir.join("../../ui/src-tauri/resources/tun");
    let tun2socks = tun_dir.join("tun2socks.exe");
    let wintun = tun_dir.join("wintun.dll");
    for path in [&tun_dir, &tun2socks, &wintun] {
        println!("cargo:rerun-if-changed={}", path.display());
    }

    let mut code = String::new();
    if tun2socks.is_file() {
        code.push_str(&format!(
            "const TUN2SOCKS_BYTES: &[u8] = include_bytes!({:?});\n",
            tun2socks
        ));
    } else {
        code.push_str("const TUN2SOCKS_BYTES: &[u8] = &[];\n");
    }
    if wintun.is_file() {
        code.push_str(&format!(
            "const WINTUN_BYTES: &[u8] = include_bytes!({:?});\n",
            wintun
        ));
    } else {
        code.push_str("const WINTUN_BYTES: &[u8] = &[];\n");
    }
    std::fs::write(&out_file, code).expect("write optional_tun.rs");
}
