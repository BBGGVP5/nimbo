//! Nimbo desktop — Rust + egui shell over `nimbo-desktop-core`.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod flags;
mod format;
mod i18n;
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

fn main() -> eframe::Result<()> {
    nimbo_desktop_core::logging::init();

    let mut initial_route = None;
    for arg in std::env::args().skip(1) {
        match arg.as_str() {
            "--update-health-check" => run_update_health_check(),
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

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Nimbo")
            .with_inner_size([1180.0, 760.0])
            .with_min_inner_size([980.0, 640.0])
            .with_decorations(false)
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
