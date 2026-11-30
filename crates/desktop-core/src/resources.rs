//! Location of bundled sidecar resources during development.

use std::path::PathBuf;

/// Directory holding `mihomo/`, `trusttunnel/`, `tun/` and helper archives.
///
/// Release builds read them from the directory next to the executable; source
/// builds point at the Tauri shell's `resources` folder until the egui shell
/// ships its own bundle (Phase 8).
pub fn dir() -> PathBuf {
    let manifest = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let shell = manifest.join("../../apps/ui/src-tauri/resources");
    if shell.is_dir() {
        return shell;
    }
    let local = manifest.join("resources");
    if local.is_dir() {
        return local;
    }
    shell
}
