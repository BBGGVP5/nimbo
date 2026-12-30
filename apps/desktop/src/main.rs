//! Nimbo desktop — Rust + egui shell over `nimbo-desktop-core`.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod appearance;
mod flags;
mod flow;
mod glass;
mod format;
mod i18n;
mod icons;
mod model;
mod platform;
mod screens;
mod theme;
mod tray;
mod widgets;

#[cfg(test)]
mod tests;

use std::sync::Arc;

use eframe::egui;
use nimbo_desktop_core::platform::Platform;

fn main() -> eframe::Result<()> {
    #[cfg(windows)]
    if let Some(arg) = std::env::args_os().nth(1) {
        if arg == "--gaming-hud" || arg == "--hud-selftest" {
            unsafe extern "C" {
                fn nimbo_hud(test: i32) -> i32;
            }
            // The native helper owns this thread's message loop. It needs no VPN state.
            let result = unsafe { nimbo_hud(i32::from(arg == "--hud-selftest")) };
            std::process::exit(result);
        }
    }
    nimbo_desktop_core::logging::init();
    tracing::info!(
        version = env!("CARGO_PKG_VERSION"),
        build = option_env!("NIMBO_GIT_SHA").unwrap_or("dev"),
        "nimbo-desktop starting"
    );

    let mut initial_route = None;
    for arg in std::env::args().skip(1) {
        match arg.as_str() {
            "--update-health-check" => run_update_health_check(),
            "--update-check" => run_update_check(),
            "--update-download" => run_update_download(),
            "--install-tun" => run_install_tun(),
            other => {
                if let Some(route) = route_from_deep_link(other) {
                    initial_route = Some(route);
                }
            }
        }
    }

    let platform = match platform::DesktopPlatform::new() {
        Ok(platform) => platform,
        Err(error) => {
            eprintln!("Nimbo could not load its state: {error}");
            std::process::exit(1);
        }
    };
    let handle = platform.handle();
    let start_minimized = platform.state().read(|s| s.preferences.start_minimized);

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Nimbo")
            // Same window as the Tauri build: native frame, 1100×720 by default.
            .with_inner_size([1100.0, 720.0])
            .with_min_inner_size([320.0, 520.0])
            .with_decorations(true)
            .with_visible(!start_minimized)
            .with_icon(Arc::new(platform::app_icon())),
        centered: true,
        persist_window: true,
        ..Default::default()
    };

    eframe::run_native(
        "Nimbo",
        options,
        Box::new(move |cc| {
            platform.attach(cc.egui_ctx.clone());
            cc.egui_ctx.set_visuals(egui::Visuals::dark());
            Ok(Box::new(app::NimboApp::new(
                platform,
                handle,
                cc,
                initial_route,
            )))
        }),
    )
}

/// Installer probe: the freshly written build must load its state and exit 0.
fn run_update_health_check() -> ! {
    let result = (|| -> Result<(), String> {
        let executable = std::env::current_exe()
            .map_err(|error| format!("cannot resolve executable: {error}"))?;
        if !executable.is_file() {
            return Err("executable is missing after the update".into());
        }
        nimbo_desktop_core::state::AppState::load()
            .map(|_| ())
            .map_err(|error| format!("cannot load state: {error}"))
    })();
    if let Err(error) = &result {
        eprintln!("update health check failed: {error}");
    }
    std::process::exit(if result.is_ok() { 0 } else { 1 });
}

/// Updater probe: prints the GitHub release check result as JSON.
fn run_update_check() -> ! {
    let result = (|| -> Result<String, String> {
        let channel = nimbo_desktop_core::state::AppState::load()
            .map(|state| state.snapshot().preferences.update_channel)
            .unwrap_or_default();
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .map_err(|error| format!("cannot start the updater runtime: {error}"))?;
        let info = runtime
            .block_on(nimbo_desktop_core::updater::check_with_build(
                env!("CARGO_PKG_VERSION"),
                option_env!("NIMBO_GIT_SHA"),
                option_env!("NIMBO_BUILD_TIME_UTC").and_then(|s| s.parse().ok()),
                channel,
            ))
            .map_err(|error| format!("update check failed: {error}"))?;
        serde_json::to_string_pretty(&info).map_err(|error| error.to_string())
    })();
    match result {
        Ok(json) => {
            println!("{json}");
            std::process::exit(0);
        }
        Err(error) => {
            eprintln!("{error}");
            std::process::exit(1);
        }
    }
}

/// Updater probe: downloads and digest-verifies the available package.
fn run_update_download() -> ! {
    let result = (|| -> Result<String, String> {
        let state = nimbo_desktop_core::state::AppState::load()
            .map_err(|error| format!("cannot load state: {error}"))?;
        let channel = state.snapshot().preferences.update_channel;
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .map_err(|error| format!("cannot start the updater runtime: {error}"))?;
        let info = runtime
            .block_on(nimbo_desktop_core::updater::check_with_build(
                env!("CARGO_PKG_VERSION"),
                option_env!("NIMBO_GIT_SHA"),
                option_env!("NIMBO_BUILD_TIME_UTC").and_then(|s| s.parse().ok()),
                channel,
            ))
            .map_err(|error| format!("update check failed: {error}"))?;
        let asset = info
            .asset
            .clone()
            .ok_or_else(|| "no package is available for this platform".to_owned())?;
        let path = runtime
            .block_on(nimbo_desktop_core::updater::download(&asset))
            .map_err(|error| format!("update download failed: {error}"))?;
        Ok(format!(
            "downloaded {} ({} bytes, digest verified) to {}",
            asset.name,
            asset.size,
            path.display()
        ))
    })();
    match result {
        Ok(message) => {
            println!("{message}");
            std::process::exit(0);
        }
        Err(error) => {
            eprintln!("{error}");
            std::process::exit(1);
        }
    }
}

/// Legacy installer hook that stages the Windows TUN binaries.
fn run_install_tun() -> ! {
    let code = match nimbo_desktop_core::commands::install_tun_dependencies_for_installer() {
        Ok(()) => 0,
        Err(error) => {
            eprintln!("failed to install TUN dependencies: {error}");
            1
        }
    };
    std::process::exit(code);
}

fn route_from_deep_link(url: &str) -> Option<String> {
    let rest = url.strip_prefix("nimbo://")?;
    let route = rest
        .split(['/', '?', '#'])
        .next()
        .unwrap_or_default()
        .trim();
    (!route.is_empty()).then(|| route.to_owned())
}
