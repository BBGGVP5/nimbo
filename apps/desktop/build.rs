fn main() {
    emit_git_sha();
    emit_build_time();
    embed_windows_icon();
    #[cfg(windows)]
    if std::env::var("CARGO_CFG_WINDOWS").is_ok() {
        println!("cargo:rerun-if-changed=hud/NimboHUD.cpp");
        cc::Build::new()
            .cpp(true)
            .file("hud/NimboHUD.cpp")
            .flag_if_supported("/std:c++17")
            .flag_if_supported("/EHsc")
            .flag_if_supported("/utf-8")
            .compile("nimbo_hud");
    }
}

fn emit_build_time() {
    println!("cargo:rerun-if-env-changed=NIMBO_BUILD_TIME_UTC");
    if let Ok(explicit) = std::env::var("NIMBO_BUILD_TIME_UTC") {
        let trimmed = explicit.trim();
        if !trimmed.is_empty() {
            println!("cargo:rustc-env=NIMBO_BUILD_TIME_UTC={trimmed}");
            return;
        }
    }
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    println!("cargo:rustc-env=NIMBO_BUILD_TIME_UTC={secs}");
}

fn emit_git_sha() {
    println!("cargo:rerun-if-env-changed=NIMBO_GIT_SHA");
    println!("cargo:rerun-if-env-changed=GITHUB_SHA");
    if let Ok(explicit) = std::env::var("NIMBO_GIT_SHA") {
        let trimmed = explicit.trim();
        if !trimmed.is_empty() {
            println!("cargo:rustc-env=NIMBO_GIT_SHA={trimmed}");
            return;
        }
    }
    if let Ok(gh_sha) = std::env::var("GITHUB_SHA") {
        let short: String = gh_sha.trim().chars().take(7).collect();
        if !short.is_empty() {
            println!("cargo:rustc-env=NIMBO_GIT_SHA={short}");
            return;
        }
    }
    if let Ok(output) = std::process::Command::new("git")
        .args(["rev-parse", "--short", "HEAD"])
        .output()
    {
        if output.status.success() {
            let sha = String::from_utf8_lossy(&output.stdout).trim().to_owned();
            if !sha.is_empty() {
                println!("cargo:rustc-env=NIMBO_GIT_SHA={sha}");
                return;
            }
        }
    }
    println!("cargo:rustc-env=NIMBO_GIT_SHA=dev");
}

#[cfg(windows)]
fn embed_windows_icon() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let icon = "../ui/src-tauri/icons/icon.ico";
        println!("cargo:rerun-if-changed={icon}");
        let mut res = tauri_winres::WindowsResource::new();
        res.set_icon(icon);
        res.compile().expect("failed to embed Nimbo Windows icon");
    }
}

#[cfg(not(windows))]
fn embed_windows_icon() {}
