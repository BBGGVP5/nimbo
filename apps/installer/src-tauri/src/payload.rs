use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU8, Ordering};
use std::time::Duration;

use crate::awg_payload;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use tauri::{AppHandle, Emitter};

include!(concat!(env!("OUT_DIR"), "/mihomo_files.rs"));

/// Mode flag set once during process bootstrap and read by the UI to decide
/// whether to render the install screen or the uninstall screen. We use a
/// plain atomic instead of Tauri `State<>` so a no-Tauri code path (e.g. the
/// legacy `--uninstall --silent` CLI) can still query it without standing up
/// the runtime.
static INSTALLER_MODE: AtomicU8 = AtomicU8::new(0);

// Mode value used when the atomic equals `MODE_UNINSTALL`. The default
// install mode is encoded as 0 (the atomic's initial value), so no separate
// constant is needed for it.
const MODE_UNINSTALL: u8 = 1;

pub fn set_uninstall_mode() {
    INSTALLER_MODE.store(MODE_UNINSTALL, Ordering::Relaxed);
}

pub fn is_uninstall_mode() -> bool {
    INSTALLER_MODE.load(Ordering::Relaxed) == MODE_UNINSTALL
}

#[tauri::command]
pub fn get_installer_mode() -> &'static str {
    if is_uninstall_mode() {
        "uninstall"
    } else {
        "install"
    }
}

#[cfg(test)]
const MAIN_APP_BYTES: &[u8] = b"test-only main_app_bytes";

#[cfg(test)]
const HELPER_BYTES: &[u8] = b"test-only helper_bytes";

const PRODUCT_NAME: &str = "Nimbo";
const PRODUCT_VERSION: &str = env!("CARGO_PKG_VERSION");
// build.rs rejects missing, mismatched or corrupt sidecars before embedding.
const AWG_BYTES: &[u8] = include_bytes!(env!("NIMBO_INSTALLER_AWG_BINARY"));
const AWG_MANIFEST_BYTES: &[u8] = include_bytes!(env!("NIMBO_INSTALLER_AWG_MANIFEST"));

#[cfg(windows)]
const PRODUCT_PLATFORM: &str = "windows";
#[cfg(target_os = "linux")]
const PRODUCT_PLATFORM: &str = "linux";
#[cfg(all(not(windows), not(target_os = "linux")))]
const PRODUCT_PLATFORM: &str = "unknown";

#[cfg(all(windows, target_arch = "x86"))]
const PRODUCT_ARCH: &str = "Windows x86";
#[cfg(all(windows, target_arch = "x86_64"))]
const PRODUCT_ARCH: &str = "Windows x64";
#[cfg(all(windows, target_arch = "aarch64"))]
const PRODUCT_ARCH: &str = "Windows ARM64";
#[cfg(all(
    windows,
    not(any(target_arch = "x86", target_arch = "x86_64", target_arch = "aarch64"))
))]
const PRODUCT_ARCH: &str = "Windows";
#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
const PRODUCT_ARCH: &str = "Linux x64";
#[cfg(all(target_os = "linux", target_arch = "aarch64"))]
const PRODUCT_ARCH: &str = "Linux ARM64";
#[cfg(all(
    target_os = "linux",
    not(any(target_arch = "x86_64", target_arch = "aarch64"))
))]
const PRODUCT_ARCH: &str = "Linux";
#[cfg(all(not(windows), not(target_os = "linux")))]
const PRODUCT_ARCH: &str = "Unsupported";
const APP_ID: &str = "Nimbo";
const SERVICE_NAME: &str = "NimboHelper";
#[cfg(windows)]
const APP_EXE: &str = "Nimbo.exe";
#[cfg(not(windows))]
const APP_EXE: &str = "nimbo";
#[cfg(windows)]
const HELPER_EXE: &str = "nimbo-svc.exe";
#[cfg(not(windows))]
const HELPER_EXE: &str = "nimbo-svc";
#[cfg(windows)]
const UNINSTALL_EXE: &str = "Uninstall.exe";
#[cfg(not(windows))]
const UNINSTALL_EXE: &str = "Uninstall";

#[cfg(windows)]
#[cfg(not(test))]
const MAIN_APP_BYTES: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../../target/",
    env!("NIMBO_TARGET_TRIPLE"),
    "/release/nimbo-desktop.exe"
));
#[cfg(not(windows))]
#[cfg(not(test))]
const MAIN_APP_BYTES: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../../target/",
    env!("NIMBO_TARGET_TRIPLE"),
    "/release/nimbo-desktop"
));
#[cfg(windows)]
#[cfg(not(test))]
const HELPER_BYTES: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../../target/",
    env!("NIMBO_TARGET_TRIPLE"),
    "/release/nimbo-svc.exe"
));
/// Привилегированный хелпер для Linux: без него TUN недоступен, потому что
/// GUI работает под обычным пользователем.
#[cfg(target_os = "linux")]
#[cfg(not(test))]
const HELPER_BYTES: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../../target/",
    env!("NIMBO_TARGET_TRIPLE"),
    "/release/nimbo-svc"
));
#[cfg(windows)]
const TUN2SOCKS_BYTES: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../ui/src-tauri/resources/tun/tun2socks.exe"
));
#[cfg(windows)]
const WINTUN_BYTES: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../ui/src-tauri/resources/tun/wintun.dll"
));
#[cfg(all(windows, target_arch = "x86_64"))]
const NAIVE_BYTES: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../ui/src-tauri/resources/naive/windows-x64/naive.exe"
));
#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
const NAIVE_BYTES: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../ui/src-tauri/resources/naive/linux-x64/naive"
));
#[cfg(not(any(
    all(windows, target_arch = "x86_64"),
    all(target_os = "linux", target_arch = "x86_64")
)))]
const NAIVE_BYTES: &[u8] = &[];
// Official TrustTunnel CLI client (Apache-2.0), run by the app as a loopback
// SOCKS sidecar. The app re-verifies the pinned SHA-256 before every launch.
#[cfg(all(windows, target_arch = "x86_64"))]
const TRUSTTUNNEL_BYTES: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../ui/src-tauri/resources/trusttunnel/windows-x64/trusttunnel_client.exe"
));
#[cfg(all(windows, target_arch = "aarch64"))]
const TRUSTTUNNEL_BYTES: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../ui/src-tauri/resources/trusttunnel/windows-arm64/trusttunnel_client.exe"
));
#[cfg(all(windows, target_arch = "x86"))]
const TRUSTTUNNEL_BYTES: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../ui/src-tauri/resources/trusttunnel/windows-x86/trusttunnel_client.exe"
));
#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
const TRUSTTUNNEL_BYTES: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../ui/src-tauri/resources/trusttunnel/linux-x64/trusttunnel_client"
));
#[cfg(all(target_os = "linux", target_arch = "aarch64"))]
const TRUSTTUNNEL_BYTES: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../ui/src-tauri/resources/trusttunnel/linux-arm64/trusttunnel_client"
));
#[cfg(not(any(
    all(
        windows,
        any(target_arch = "x86_64", target_arch = "aarch64", target_arch = "x86")
    ),
    all(
        target_os = "linux",
        any(target_arch = "x86_64", target_arch = "aarch64")
    )
)))]
const TRUSTTUNNEL_BYTES: &[u8] = &[];
// Xray is embedded in release installers so a fresh Nimbo installation does
// not depend on GitHub being reachable. The installer build script downloads
// the official archive and verifies its SHA-256 before placing it here.
#[cfg(all(windows, not(debug_assertions)))]
const XRAY_BYTES: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../../target/xray/",
    env!("NIMBO_TARGET_TRIPLE"),
    "/xray.exe"
));
#[cfg(all(windows, not(debug_assertions)))]
const GEOIP_BYTES: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../../target/xray/",
    env!("NIMBO_TARGET_TRIPLE"),
    "/geoip.dat"
));
#[cfg(all(windows, not(debug_assertions)))]
const GEOSITE_BYTES: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../../target/xray/",
    env!("NIMBO_TARGET_TRIPLE"),
    "/geosite.dat"
));
#[cfg(all(windows, debug_assertions))]
const XRAY_BYTES: &[u8] = &[];
#[cfg(all(windows, debug_assertions))]
const GEOIP_BYTES: &[u8] = &[];
#[cfg(all(windows, debug_assertions))]
const GEOSITE_BYTES: &[u8] = &[];
#[cfg(windows)]
const ICON_BYTES: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../ui/src-tauri/icons/icon.ico"
));
#[cfg(not(windows))]
const ICON_BYTES: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../ui/src-tauri/icons/icon.png"
));

#[derive(Debug, Clone, Serialize)]
pub struct InstallerProbe {
    default_install_dir: String,
    product_version: String,
    product_arch: String,
    platform: String,
    existing_install: bool,
    helper_installed: bool,
    helper_running: bool,
}

#[derive(Debug, Clone, Deserialize)]
pub struct InstallOptions {
    install_dir: String,
    start_menu_shortcut: bool,
    desktop_shortcut: bool,
    launch_after_install: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct InstallResult {
    pub install_dir: String,
    pub app_exe: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct UninstallerProbe {
    install_dir: String,
    product_version: String,
    product_arch: String,
    platform: String,
    helper_installed: bool,
    helper_running: bool,
    user_data_dir: String,
    user_data_present: bool,
}

#[derive(Debug, Clone, Deserialize)]
pub struct UninstallOptions {
    /// If true, also wipe `%APPDATA%\Nimbo` (subscriptions, runtime, hwid).
    /// `bin/` (tun2socks/wintun) is always removed regardless.
    remove_user_data: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct UninstallResult {
    install_dir: String,
    removed_user_data: bool,
}

#[derive(Debug, Clone, Serialize)]
struct ProgressEvent {
    step: &'static str,
    state: &'static str,
    progress: u8,
    detail: String,
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct AppTheme {
    ui_style: Option<String>,
    theme_mode: Option<String>,
    accent_mode: Option<String>,
    accent_color: Option<String>,
}

#[tauri::command]
pub fn read_app_theme() -> AppTheme {
    let Some(base) = dirs::data_dir() else {
        return AppTheme::default();
    };
    let path = base.join("Nimbo").join("subscriptions.json");
    let Ok(bytes) = fs::read(&path) else {
        return AppTheme::default();
    };
    let Ok(value) = serde_json::from_slice::<serde_json::Value>(&bytes) else {
        return AppTheme::default();
    };
    let prefs = value.get("preferences");
    let pick = |key: &str| -> Option<String> {
        prefs
            .and_then(|p| p.get(key))
            .and_then(|v| v.as_str())
            .map(|s| s.to_string())
    };
    AppTheme {
        ui_style: pick("ui_style"),
        theme_mode: pick("theme_mode"),
        accent_mode: pick("accent_mode"),
        accent_color: pick("accent_color"),
    }
}

#[tauri::command]
pub fn probe_installation() -> Result<InstallerProbe, String> {
    // An update must land on top of the copy the user actually runs. Falling
    // back to the default folder here used to install a second Nimbo next to
    // the old one, so the shortcut kept starting the previous version and the
    // app kept asking to update.
    let install_dir = match existing_install_dir() {
        Some(dir) => dir,
        None => default_install_dir()?,
    };
    let (helper_installed, helper_running) = helper_state();
    Ok(InstallerProbe {
        existing_install: install_dir.join(APP_EXE).exists(),
        default_install_dir: install_dir.to_string_lossy().to_string(),
        product_version: PRODUCT_VERSION.to_string(),
        product_arch: PRODUCT_ARCH.to_string(),
        platform: PRODUCT_PLATFORM.to_string(),
        helper_installed,
        helper_running,
    })
}

/// Async so Tauri runs it off the UI thread: a blocking native folder dialog
/// opened from the event-loop thread never showed up on Windows, which left the
/// «Выбрать» button doing nothing and the install folder stuck on the default.
#[tauri::command]
pub async fn choose_install_dir(current_dir: String) -> Result<Option<String>, String> {
    tauri::async_runtime::spawn_blocking(move || choose_install_dir_blocking(current_dir))
        .await
        .map_err(|e| format!("Не удалось открыть выбор папки: {e}"))?
}

fn choose_install_dir_blocking(current_dir: String) -> Result<Option<String>, String> {
    let start_dir = dialog_start_dir(&current_dir)?;

    #[cfg(target_os = "linux")]
    {
        return Ok(choose_install_dir_linux(&start_dir)?
            .map(|picked| path_with_product_folder(PathBuf::from(picked))));
    }

    #[cfg(windows)]
    {
        let picked = rfd::FileDialog::new()
            .set_title("Выберите папку установки Nimbo")
            .set_directory(start_dir)
            .pick_folder();

        Ok(picked.map(path_with_product_folder))
    }

    #[cfg(all(not(windows), not(target_os = "linux")))]
    {
        let _ = start_dir;
        Err("Выбор папки поддерживается только в Windows и Linux.".into())
    }
}

/// The picker returns the *parent* folder the user browsed to, and uninstall
/// removes the install folder wholesale — so always install into a `Nimbo`
/// subfolder instead of scattering files across (and later deleting) whatever
/// was selected, e.g. `D:\Games` or a drive root.
fn path_with_product_folder(path: PathBuf) -> String {
    let already_named = path
        .file_name()
        .and_then(|name| name.to_str())
        .is_some_and(|name| name.eq_ignore_ascii_case(PRODUCT_NAME));
    let target = if already_named {
        path
    } else {
        path.join(PRODUCT_NAME)
    };
    target.to_string_lossy().to_string()
}

/// Validates the folder the user typed or picked before anything is written.
fn resolve_install_target(raw: &str) -> Result<PathBuf, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("Папка установки не выбрана.".into());
    }
    let path = PathBuf::from(trimmed);
    if !path.is_absolute() {
        return Err(format!(
            "Укажите полный путь к папке установки, например {}.",
            default_install_dir()
                .map(|dir| dir.display().to_string())
                .unwrap_or_else(|_| "C:\\Nimbo".to_string())
        ));
    }
    if path.parent().is_none() {
        return Err(
            "Нельзя устанавливать Nimbo в корень диска — выберите вложенную папку, например D:\\Nimbo."
                .into(),
        );
    }
    if path.exists() && !path.is_dir() {
        return Err(format!(
            "«{}» — это файл, а не папка. Выберите другую папку установки.",
            path.display()
        ));
    }
    Ok(path)
}

/// Fails early (and in plain language) when the chosen folder needs admin
/// rights: Nimbo installs per user, so `C:\Program Files` and friends are out.
fn ensure_install_dir_writable(dir: &Path) -> Result<(), String> {
    fs::create_dir_all(dir).map_err(|e| {
        format!(
            "Не удалось создать папку установки «{}»: {e}. Выберите папку, доступную без прав администратора.",
            dir.display()
        )
    })?;
    let probe = dir.join(".nimbo-install-check");
    fs::write(&probe, b"nimbo").map_err(|e| {
        format!(
            "Нет доступа на запись в «{}»: {e}. Выберите другую папку — например, внутри профиля пользователя.",
            dir.display()
        )
    })?;
    let _ = fs::remove_file(&probe);
    Ok(())
}

#[tauri::command]
pub async fn install_nimbo(
    app: AppHandle,
    options: InstallOptions,
) -> Result<InstallResult, String> {
    tauri::async_runtime::spawn_blocking(move || install_blocking(Some(app), options))
        .await
        .map_err(|e| format!("installer task failed: {e}"))?
}

#[tauri::command]
pub async fn repair_install_permissions(consent: bool) -> Result<(), String> {
    if !consent {
        return Err("Для исправления прав требуется ваше подтверждение.".into());
    }
    #[cfg(windows)]
    {
        tauri::async_runtime::spawn_blocking(|| {
            embedded_helper_action("--repair-install-permissions")?;
            preflight_embedded_helper()
        })
        .await
        .map_err(|e| format!("Не удалось исправить права: {e}"))?
    }
    #[cfg(not(windows))]
    {
        Err("Исправление прав службы доступно только в Windows.".into())
    }
}

#[tauri::command]
pub fn open_nimbo(install_dir: String) -> Result<(), String> {
    let exe = PathBuf::from(install_dir).join(APP_EXE);
    Command::new(exe)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("Не удалось открыть Nimbo: {e}"))
}

fn install_blocking(
    app: Option<AppHandle>,
    options: InstallOptions,
) -> Result<InstallResult, String> {
    #[cfg(windows)]
    {
        install_blocking_windows(app, options)
    }

    #[cfg(target_os = "linux")]
    {
        install_blocking_linux(app, options)
    }

    #[cfg(all(not(windows), not(target_os = "linux")))]
    {
        let _ = (app, options);
        Err("Кастомный установщик Nimbo сейчас поддерживает только Windows и Linux.".into())
    }
}

#[cfg(windows)]
fn install_blocking_windows(
    app: Option<AppHandle>,
    options: InstallOptions,
) -> Result<InstallResult, String> {
    verify_embedded_awg()?;
    let install_dir = resolve_install_target(&options.install_dir)?;

    emit(
        app.as_ref(),
        "prepare",
        "running",
        6,
        "Проверяем безопасность установки",
    );
    // Check native trust BEFORE stopping the existing app/service or replacing
    // anything. A failed preflight leaves the user's installation untouched.
    preflight_embedded_helper()?;
    prepare_windows_upgrade(&install_dir)?;
    ensure_install_dir_writable(&install_dir)?;
    emit(app.as_ref(), "prepare", "done", 12, "Окружение готово");

    emit(app.as_ref(), "files", "running", 18, "Обновляем исполняемые файлы");
    let (app_installation, awg_installation) = install_runtime_payloads(&install_dir)?;
    write_payload(&install_dir.join("icon.ico"), ICON_BYTES)?;
    copy_self_uninstaller(&install_dir)?;
    emit(app.as_ref(), "files", "done", 36, "Файлы Nimbo установлены");

    emit(
        app.as_ref(),
        "tun",
        "running",
        44,
        "Копируем компоненты подключения",
    );
    let tun_dir = roaming_nimbo_bin_dir()?;
    fs::create_dir_all(&tun_dir).map_err(|e| format!("Не удалось создать папку TUN: {e}"))?;
    replace_payload(&tun_dir.join("tun2socks.exe"), TUN2SOCKS_BYTES)?;
    replace_payload(&tun_dir.join("wintun.dll"), WINTUN_BYTES)?;
    if !NAIVE_BYTES.is_empty() {
        replace_payload(&tun_dir.join("naive.exe"), NAIVE_BYTES)?;
    }
    if !TRUSTTUNNEL_BYTES.is_empty() {
        replace_payload(&tun_dir.join("trusttunnel_client.exe"), TRUSTTUNNEL_BYTES)?;
    }
    if !XRAY_BYTES.is_empty() {
        replace_payload(&tun_dir.join("xray.exe"), XRAY_BYTES)?;
        replace_payload(&tun_dir.join("geoip.dat"), GEOIP_BYTES)?;
        replace_payload(&tun_dir.join("geosite.dat"), GEOSITE_BYTES)?;
    }
    // Already embedded/copied: never execute the GUI's x64-only downloader.
    verify_staged_dependency(&tun_dir.join("tun2socks.exe"), TUN2SOCKS_BYTES)?;
    verify_staged_dependency(&tun_dir.join("wintun.dll"), WINTUN_BYTES)?;
    cleanup_old_tun_binaries(&tun_dir);
    emit(app.as_ref(), "tun", "done", 56, "TUN готов");

    emit(app.as_ref(), "service", "running", 64, "Регистрируем helper-сервис");
    if let Err(error) = run_status(&install_dir.join(HELPER_EXE), &["--install"]) {
        drop(app_installation);
        drop(awg_installation);
        rollback_windows_payload(&install_dir);
        return Err(format!("Хелпер не установился: {error}"));
    }
    // Verify the freshly written build actually starts before the previous
    // `.old` binaries are thrown away, and let it promote the pending update
    // receipt so the changelog shows up on the next launch.
    if let Err(error) = run_status(&install_dir.join(APP_EXE), &["--update-health-check"]) {
        drop(app_installation);
        drop(awg_installation);
        rollback_windows_payload(&install_dir);
        return Err(format!(
            "Новая сборка Nimbo не прошла проверку, восстановлена предыдущая версия: {error}"
        ));
    }
    app_installation.commit();
    awg_installation.commit();
    cleanup_old_binaries(&install_dir);
    emit(app.as_ref(), "service", "done", 74, "Хелпер готов");

    emit(app.as_ref(), "shortcuts", "running", 80, "Создаем ярлыки");
    if options.start_menu_shortcut {
        create_start_menu_shortcut(&install_dir)?;
    }
    if options.desktop_shortcut {
        create_desktop_shortcut(&install_dir)?;
    }
    emit(app.as_ref(), "shortcuts", "done", 88, "Ярлыки настроены");

    emit(
        app.as_ref(),
        "registry",
        "running",
        93,
        "Записываем системные записи",
    );
    write_registry(&install_dir)?;
    emit(app.as_ref(), "registry", "done", 100, "Nimbo установлен");

    if options.launch_after_install {
        let _ = Command::new(install_dir.join(APP_EXE))
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn();
    }

    Ok(InstallResult {
        app_exe: install_dir.join(APP_EXE).to_string_lossy().to_string(),
        install_dir: install_dir.to_string_lossy().to_string(),
    })
}

#[cfg(target_os = "linux")]
fn install_blocking_linux(
    app: Option<AppHandle>,
    options: InstallOptions,
) -> Result<InstallResult, String> {
    verify_embedded_awg()?;
    let install_dir = resolve_install_target(&options.install_dir)?;

    emit(app.as_ref(), "prepare", "running", 8, "Готовим папку установки");
    ensure_install_dir_writable(&install_dir)?;
    emit(app.as_ref(), "prepare", "done", 16, "Окружение готово");

    emit(app.as_ref(), "files", "running", 28, "Обновляем исполняемый файл");
    let app_path = install_dir.join(APP_EXE);
    let (app_installation, awg_installation) = install_runtime_payloads(&install_dir)?;
    write_payload(&install_dir.join("icon.png"), ICON_BYTES)?;
    copy_self_uninstaller(&install_dir)?;
    make_executable(&install_dir.join(UNINSTALL_EXE))?;
    if !NAIVE_BYTES.is_empty() {
        let bin_dir = roaming_nimbo_bin_dir()?;
        fs::create_dir_all(&bin_dir)
            .map_err(|e| format!("Не удалось создать папку NaiveProxy: {e}"))?;
        replace_payload(&bin_dir.join("naive"), NAIVE_BYTES)?;
        make_executable(&bin_dir.join("naive"))?;
    }
    if !TRUSTTUNNEL_BYTES.is_empty() {
        let bin_dir = roaming_nimbo_bin_dir()?;
        fs::create_dir_all(&bin_dir)
            .map_err(|e| format!("Не удалось создать папку TrustTunnel: {e}"))?;
        replace_payload(&bin_dir.join("trusttunnel_client"), TRUSTTUNNEL_BYTES)?;
        make_executable(&bin_dir.join("trusttunnel_client"))?;
    }
    let helper_path = install_dir.join(LINUX_HELPER_EXE);
    app_installation.commit();
    awg_installation.commit();
    emit(app.as_ref(), "files", "done", 48, "Файлы Nimbo установлены");

    // Юнит systemd ставится отдельным шагом под root. Отказ в повышении прав
    // не должен ломать установку: приложение будет работать в режиме прокси,
    // а TUN включится, когда службу поставят вручную.
    emit(app.as_ref(), "helper", "running", 56, "Настраиваем службу TUN");
    match install_linux_helper(&helper_path) {
        Ok(()) => emit(app.as_ref(), "helper", "done", 60, "Служба TUN готова"),
        Err(error) => {
            emit(
                app.as_ref(),
                "helper",
                "warning",
                60,
                &format!("TUN без службы: {error}"),
            );
        }
    }

    emit(
        app.as_ref(),
        "integrate",
        "running",
        62,
        "Настраиваем desktop entry",
    );
    if options.start_menu_shortcut {
        create_start_menu_shortcut(&install_dir)?;
    }
    write_registry(&install_dir)?;
    emit(app.as_ref(), "integrate", "done", 74, "Интеграция готова");

    emit(app.as_ref(), "shortcuts", "running", 84, "Настраиваем ярлыки");
    if options.desktop_shortcut {
        create_desktop_shortcut(&install_dir)?;
    }
    emit(app.as_ref(), "shortcuts", "done", 92, "Ярлыки настроены");

    emit(app.as_ref(), "registry", "running", 97, "Проверяем установку");
    emit(app.as_ref(), "registry", "done", 100, "Nimbo установлен");

    if options.launch_after_install {
        let _ = Command::new(&app_path)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn();
    }

    Ok(InstallResult {
        app_exe: app_path.to_string_lossy().to_string(),
        install_dir: install_dir.to_string_lossy().to_string(),
    })
}

/// Headless install used by `NimboSetup --install --silent` and by packaging
/// smoke tests. It performs exactly the wizard's install, minus the UI events,
/// against the existing installation directory when one is present.
pub fn install_from_cli(install_dir: Option<String>) -> Result<InstallResult, String> {
    let install_dir = install_dir
        .filter(|value| !value.trim().is_empty())
        .or_else(|| {
            existing_install_dir().map(|path| path.to_string_lossy().into_owned())
        })
        .or_else(|| {
            default_install_dir()
                .ok()
                .map(|path| path.to_string_lossy().into_owned())
        })
        .ok_or_else(|| "cannot determine the Nimbo install directory".to_owned())?;
    install_blocking(
        None,
        InstallOptions {
            install_dir,
            start_menu_shortcut: true,
            desktop_shortcut: true,
            launch_after_install: false,
        },
    )
}

pub fn uninstall_from_cli() -> Result<(), String> {
    // CLI / silent flow used by the registry "UninstallString" entry and by
    // older scripts. We never remove user data here — that's an explicit
    // opt-in available from the UI flow.
    perform_uninstall(
        None,
        UninstallOptions {
            remove_user_data: false,
        },
    )
    .map(|_| ())
}

#[tauri::command]
pub fn probe_uninstallation() -> Result<UninstallerProbe, String> {
    let install_dir = current_install_dir()?;
    let user_data_dir = user_data_root()?;
    let (helper_installed, helper_running) = helper_state();
    Ok(UninstallerProbe {
        install_dir: install_dir.to_string_lossy().to_string(),
        product_version: PRODUCT_VERSION.to_string(),
        product_arch: PRODUCT_ARCH.to_string(),
        platform: PRODUCT_PLATFORM.to_string(),
        helper_installed,
        helper_running,
        user_data_present: user_data_present(&user_data_dir),
        user_data_dir: user_data_dir.to_string_lossy().to_string(),
    })
}

#[tauri::command]
pub async fn uninstall_nimbo(
    app: AppHandle,
    options: UninstallOptions,
) -> Result<UninstallResult, String> {
    tauri::async_runtime::spawn_blocking(move || perform_uninstall(Some(app), options))
        .await
        .map_err(|e| format!("uninstaller task failed: {e}"))?
}

fn perform_uninstall(
    app: Option<AppHandle>,
    options: UninstallOptions,
) -> Result<UninstallResult, String> {
    let install_dir = current_install_dir()?;
    let user_data_dir = user_data_root()?;

    uemit(app.as_ref(), "prepare", "running", 8, "Останавливаем Nimbo");
    #[cfg(windows)]
    stop_nimbo_runtime_processes();
    #[cfg(not(windows))]
    taskkill_image(APP_EXE);
    #[cfg(target_os = "linux")]
    uninstall_linux_helper(&install_dir);
    #[cfg(windows)]
    {
        let helper = install_dir.join(HELPER_EXE);
        if helper.exists() {
            let _ = run_status(&helper, &["--uninstall"]);
        }
    }
    std::thread::sleep(Duration::from_millis(600));
    uemit(app.as_ref(), "prepare", "done", 20, "Процессы остановлены");

    uemit(app.as_ref(), "shortcuts", "running", 32, "Убираем ярлыки");
    delete_shortcuts();
    uemit(app.as_ref(), "shortcuts", "done", 44, "Ярлыки удалены");

    uemit(
        app.as_ref(),
        "registry",
        "running",
        54,
        "Чистим системные записи",
    );
    delete_registry();
    uemit(
        app.as_ref(),
        "registry",
        "done",
        64,
        "Системные записи удалены",
    );

    uemit(app.as_ref(), "files", "running", 72, "Удаляем файлы Nimbo");
    // `bin/` only ever holds binaries we shipped (xray, tun2socks, wintun and
    // the licence/readme files that come with them), so it goes as a whole —
    // deleting a hand-written list left the folder behind on every uninstall.
    let tun_dir = roaming_nimbo_bin_dir()?;
    let _ = fs::remove_dir_all(&tun_dir);
    let _ = fs::remove_dir_all(install_dir.join("resources").join("awg"));
    for (relative, _, _) in MIHOMO_FILES {
        let _ = fs::remove_file(install_dir.join("resources/mihomo").join(relative));
    }
    // Remove only an empty resource parent; leave other installed resources alone.
    let _ = fs::remove_dir(install_dir.join("resources"));

    #[cfg(windows)]
    for name in [
        APP_EXE,
        HELPER_EXE,
        "icon.ico",
        "nimbo-svc.exe.old",
        "Nimbo.exe.old",
    ] {
        let _ = fs::remove_file(install_dir.join(name));
    }
    #[cfg(not(windows))]
    for name in [APP_EXE, UNINSTALL_EXE, "icon.png", "nimbo.exe.old"] {
        let _ = fs::remove_file(install_dir.join(name));
    }
    remove_webview_data();
    uemit(app.as_ref(), "files", "done", 84, "Файлы удалены");

    let removed_user_data = if options.remove_user_data {
        uemit(
            app.as_ref(),
            "user_data",
            "running",
            92,
            "Удаляем подписки и настройки",
        );
        wipe_user_data(&user_data_dir);
        uemit(
            app.as_ref(),
            "user_data",
            "done",
            96,
            "Пользовательские данные удалены",
        );
        true
    } else {
        uemit(
            app.as_ref(),
            "user_data",
            "done",
            96,
            "Пользовательские данные сохранены",
        );
        false
    };

    schedule_self_cleanup(&install_dir);
    uemit(app.as_ref(), "finish", "done", 100, "Nimbo удалён");

    Ok(UninstallResult {
        install_dir: install_dir.to_string_lossy().to_string(),
        removed_user_data,
    })
}

fn current_install_dir() -> Result<PathBuf, String> {
    // `Uninstall.exe` lives inside the install folder, so its own directory is
    // the right answer. The standalone setup binary does not — running it with
    // `--uninstall` from Downloads must not treat Downloads as the install dir.
    if let Ok(exe) = std::env::current_exe() {
        if let Some(parent) = exe.parent() {
            if parent.join(APP_EXE).exists() || parent.join(UNINSTALL_EXE).exists() {
                return Ok(parent.to_path_buf());
            }
        }
    }
    if let Some(dir) = existing_install_dir() {
        return Ok(dir);
    }
    default_install_dir()
}

/// Install folder of the copy that is already on this machine, taken from the
/// records the previous install wrote. `None` when Nimbo is not installed yet.
#[cfg(windows)]
fn existing_install_dir() -> Option<PathBuf> {
    use winreg::enums::HKEY_CURRENT_USER;
    use winreg::RegKey;

    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let read = |path: String, name: &str| -> Option<PathBuf> {
        let value: String = hkcu.open_subkey(path).ok()?.get_value(name).ok()?;
        let trimmed = value.trim();
        (!trimmed.is_empty()).then(|| PathBuf::from(trimmed))
    };

    read(format!("Software\\{APP_ID}"), "InstallDir")
        .or_else(|| {
            read(
                format!("Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\{APP_ID}"),
                "InstallLocation",
            )
        })
        .filter(|dir| dir.join(APP_EXE).is_file())
}

#[cfg(not(windows))]
fn existing_install_dir() -> Option<PathBuf> {
    default_install_dir()
        .ok()
        .filter(|dir| dir.join(APP_EXE).is_file())
}

fn user_data_root() -> Result<PathBuf, String> {
    dirs::data_dir()
        .map(|base| base.join(PRODUCT_NAME))
        .ok_or_else(|| "Не удалось определить AppData.".to_string())
}

fn user_data_present(root: &Path) -> bool {
    // Treat "user data" as anything beyond the `bin/` folder (which holds
    // TUN binaries we always remove). If `subscriptions.json`, `runtime/`,
    // or `hwid.txt` exist, there's something to wipe.
    if !root.exists() {
        return false;
    }
    for name in ["subscriptions.json", "runtime", "hwid.txt"] {
        if root.join(name).exists() {
            return true;
        }
    }
    false
}

fn wipe_user_data(root: &Path) {
    if !root.exists() {
        return;
    }
    // Everything under `%APPDATA%\Nimbo` belongs to Nimbo — subscriptions,
    // runtime configs, hwid, logs and the update cache. Removing only the three
    // known entries used to leave `logs/` and `updates/` (hundreds of MB of
    // downloaded installers) behind, so the folder survived every uninstall.
    let _ = fs::remove_dir_all(root);
}

/// WebView2 keeps its profile in `%LOCALAPPDATA%\<bundle identifier>`; nothing
/// else cleans it up, so an uninstall left both folders on disk forever.
#[cfg(windows)]
fn remove_webview_data() {
    let Some(base) = dirs::data_local_dir() else {
        return;
    };
    // `com.nimbo.setup` is this uninstaller's own profile and is still locked —
    // `schedule_self_cleanup` takes care of it once the process is gone.
    let _ = fs::remove_dir_all(base.join("com.nimbo.app"));
}

#[cfg(not(windows))]
fn remove_webview_data() {}

fn uemit(
    app: Option<&AppHandle>,
    step: &'static str,
    state: &'static str,
    progress: u8,
    detail: &str,
) {
    if let Some(app) = app {
        let _ = app.emit(
            "uninstaller_progress",
            ProgressEvent {
                step,
                state,
                progress,
                detail: detail.to_string(),
            },
        );
    }
}

fn dialog_start_dir(current_dir: &str) -> Result<PathBuf, String> {
    let trimmed = current_dir.trim();
    if trimmed.is_empty() {
        return default_install_dir().map(existing_or_parent).or_else(|_| {
            dirs::home_dir().ok_or_else(|| "Не удалось определить домашнюю папку.".into())
        });
    }

    Ok(existing_or_parent(PathBuf::from(trimmed)))
}

fn existing_or_parent(path: PathBuf) -> PathBuf {
    if path.is_dir() {
        return path;
    }

    path.parent()
        .filter(|parent| parent.is_dir())
        .map(Path::to_path_buf)
        .or_else(dirs::home_dir)
        .unwrap_or_else(default_root_dir)
}

#[cfg(windows)]
fn default_root_dir() -> PathBuf {
    PathBuf::from(r"C:\")
}

#[cfg(not(windows))]
fn default_root_dir() -> PathBuf {
    PathBuf::from("/")
}

#[cfg(target_os = "linux")]
fn choose_install_dir_linux(start_dir: &Path) -> Result<Option<String>, String> {
    for program in ["zenity", "kdialog"] {
        let mut command = hidden_command(program);
        if program == "zenity" {
            command
                .arg("--file-selection")
                .arg("--directory")
                .arg("--title=Выберите папку установки Nimbo")
                .arg(format!("--filename={}/", start_dir.display()));
        } else {
            command.arg("--getexistingdirectory").arg(start_dir);
        }

        let output = match command.output() {
            Ok(output) => output,
            Err(_) => continue,
        };
        if !output.status.success() {
            return Ok(None);
        }
        let picked = String::from_utf8_lossy(&output.stdout).trim().to_string();
        return Ok((!picked.is_empty()).then_some(picked));
    }

    Ok(None)
}

fn emit(app: Option<&AppHandle>, step: &'static str, state: &'static str, progress: u8, detail: &str) {
    let Some(app) = app else {
        return;
    };
    let _ = app.emit(
        "installer_progress",
        ProgressEvent {
            step,
            state,
            progress,
            detail: detail.to_string(),
        },
    );
}

#[cfg(windows)]
fn default_install_dir() -> Result<PathBuf, String> {
    dirs::data_local_dir()
        .map(|base| base.join("Programs").join(PRODUCT_NAME))
        .ok_or_else(|| "Не удалось определить LocalAppData.".to_string())
}

#[cfg(target_os = "linux")]
fn default_install_dir() -> Result<PathBuf, String> {
    dirs::data_local_dir()
        .or_else(dirs::home_dir)
        .map(|base| base.join(PRODUCT_NAME))
        .ok_or_else(|| "Не удалось определить домашнюю папку.".to_string())
}

#[cfg(all(not(windows), not(target_os = "linux")))]
fn default_install_dir() -> Result<PathBuf, String> {
    dirs::data_local_dir()
        .map(|base| base.join(PRODUCT_NAME))
        .ok_or_else(|| "Не удалось определить папку данных.".to_string())
}

fn roaming_nimbo_bin_dir() -> Result<PathBuf, String> {
    dirs::data_dir()
        .map(|base| base.join(PRODUCT_NAME).join("bin"))
        .ok_or_else(|| "Не удалось определить AppData.".to_string())
}

fn verify_embedded_awg() -> Result<(), String> {
    awg_payload::verify(AWG_BYTES, AWG_MANIFEST_BYTES, env!("NIMBO_TARGET_TRIPLE"))
}

fn awg_paths(install_dir: &Path) -> Result<(PathBuf, PathBuf), String> {
    let layout = awg_payload::target_layout(env!("NIMBO_TARGET_TRIPLE"))?;
    let dir = install_dir
        .join("resources")
        .join("awg")
        .join(layout.platform);
    Ok((
        dir.join(layout.filename),
        dir.join(format!("{}.manifest.json", layout.filename)),
    ))
}

fn verify_installed_awg(install_dir: &Path) -> Result<(), String> {
    let (binary, manifest) = awg_paths(install_dir)?;
    let bytes = fs::read(binary).map_err(|e| format!("Не удалось проверить файл AWG: {e}"))?;
    let metadata =
        fs::read(manifest).map_err(|e| format!("Не удалось проверить манифест AWG: {e}"))?;
    if metadata != AWG_MANIFEST_BYTES {
        return Err("Установленный манифест AWG не совпадает с пакетом".into());
    }
    awg_payload::verify(&bytes, &metadata, env!("NIMBO_TARGET_TRIPLE"))
}

/// Keep the previous binary/manifest pair until application health checks pass.
/// Any early return restores both files; a fresh install removes partial files.
struct PayloadInstallation {
    files: Vec<(PathBuf, Option<PathBuf>)>,
    committed: bool,
}

impl PayloadInstallation {
    fn new() -> Self {
        Self {
            files: Vec::new(),
            committed: false,
        }
    }

    fn replace(&mut self, path: &Path, bytes: &[u8]) -> Result<(), String> {
        let backup = if path.exists() {
            if !path.is_file() {
                return Err(format!(
                    "Путь компонента занят не файлом: {}",
                    path.display()
                ));
            }
            let old = old_payload_path(path);
            remove_file_with_retries(&old)
                .map_err(|e| format!("Не удалось очистить копию компонента: {e}"))?;
            rename_with_retries(path, &old)
                .map_err(|e| format!("Не удалось сохранить прежний компонент: {e}"))?;
            Some(old)
        } else {
            None
        };
        self.files.push((path.to_path_buf(), backup));
        write_payload(path, bytes)
    }

    fn commit(mut self) {
        self.committed = true;
        for (_, backup) in &self.files {
            if let Some(backup) = backup {
                let _ = remove_file_with_retries(backup);
            }
        }
    }
}

impl Drop for PayloadInstallation {
    fn drop(&mut self) {
        if self.committed {
            return;
        }
        for (path, backup) in self.files.iter().rev() {
            let _ = remove_file_with_retries(path);
            if let Some(backup) = backup {
                // Keep .old in place if restoration fails; never discard it.
                let _ = rename_with_retries(backup, path);
            }
        }
    }
}

fn install_awg_payload(install_dir: &Path) -> Result<PayloadInstallation, String> {
    verify_embedded_awg()?;
    let (binary, manifest) = awg_paths(install_dir)?;
    let mut installation = PayloadInstallation::new();
    installation.replace(&binary, AWG_BYTES)?;
    installation.replace(&manifest, AWG_MANIFEST_BYTES)?;
    make_executable(&binary)?;
    verify_installed_awg(install_dir)?;
    Ok(installation)
}

// Keep the helper and its source/license inventory in the same rollback guard
// as the app whose compiled digest authorizes this exact helper.
fn install_mihomo_payload(
    install_dir: &Path,
    installation: &mut PayloadInstallation,
) -> Result<(), String> {
    let root = install_dir.join("resources/mihomo");
    for (relative, packed, expected) in MIHOMO_FILES {
        let bytes = unpack_mihomo(packed)?;
        if format!("{:x}", Sha256::digest(&bytes)) != *expected {
            return Err("Повреждён встроенный компонент Mihomo".into());
        }
        let path = root.join(relative);
        installation.replace(&path, &bytes)?;
        let written = fs::read(&path).map_err(|e| format!("Не удалось проверить Mihomo: {e}"))?;
        if format!("{:x}", Sha256::digest(written)) != *expected {
            return Err("Записанный компонент Mihomo не совпадает с пакетом".into());
        }
    }
    Ok(())
}

/// Mihomo resources are embedded zstd-compressed by build.rs.
fn unpack_mihomo(packed: &[u8]) -> Result<Vec<u8>, String> {
    use std::io::Read;
    let mut out = Vec::new();
    ruzstd::decoding::StreamingDecoder::new(packed)
        .map_err(|_| "Повреждён встроенный компонент Mihomo".to_string())?
        .read_to_end(&mut out)
        .map_err(|_| "Повреждён встроенный компонент Mihomo".to_string())?;
    Ok(out)
}

fn install_runtime_payloads(
    install_dir: &Path,
) -> Result<(PayloadInstallation, PayloadInstallation), String> {
    // AWG must be installed and read back successfully before replacing the app
    // whose embedded digest expects it. Guards restore the complete prior set.
    let awg = install_awg_payload(install_dir)?;
    let mut app = PayloadInstallation::new();
    install_mihomo_payload(install_dir, &mut app)?;
    app.replace(&install_dir.join(APP_EXE), MAIN_APP_BYTES)?;
    app.replace(&install_dir.join(HELPER_EXE), HELPER_BYTES)?;
    make_executable(&install_dir.join(APP_EXE))?;
    make_executable(&install_dir.join(HELPER_EXE))?;
    Ok((app, awg))
}

fn replace_payload(path: &Path, bytes: &[u8]) -> Result<(), String> {
    if path.exists() {
        let old = old_payload_path(path);
        let _ = remove_file_with_retries(&old);
        rename_with_retries(path, &old)
            .map_err(|e| format!("Не удалось заменить {}: {e}", path.display()))?;
    }
    write_payload(path, bytes)
}

fn write_payload(path: &Path, bytes: &[u8]) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("Не удалось создать {}: {e}", parent.display()))?;
    }
    retry_io(|| fs::write(path, bytes))
        .map_err(|e| format!("Не удалось записать {}: {e}", path.display()))
}

fn old_payload_path(path: &Path) -> PathBuf {
    let Some(file_name) = path.file_name().and_then(|name| name.to_str()) else {
        return path.with_extension("old");
    };
    path.with_file_name(format!("{file_name}.old"))
}

fn rename_with_retries(from: &Path, to: &Path) -> std::io::Result<()> {
    retry_io(|| fs::rename(from, to))
}

fn remove_file_with_retries(path: &Path) -> std::io::Result<()> {
    retry_io(|| match fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(err) => Err(err),
    })
}

fn retry_io<F>(mut action: F) -> std::io::Result<()>
where
    F: FnMut() -> std::io::Result<()>,
{
    let mut delay = Duration::from_millis(180);
    let mut last_error = None;
    for _ in 0..8 {
        match action() {
            Ok(()) => return Ok(()),
            Err(err) => {
                last_error = Some(err);
                std::thread::sleep(delay);
                delay = (delay + Duration::from_millis(180)).min(Duration::from_millis(900));
            }
        }
    }
    Err(last_error.unwrap_or_else(std::io::Error::last_os_error))
}

fn copy_self_uninstaller(install_dir: &Path) -> Result<(), String> {
    let current = std::env::current_exe()
        .map_err(|e| format!("Не удалось определить путь установщика: {e}"))?;
    let target = install_dir.join(UNINSTALL_EXE);
    fs::copy(current, &target).map_err(|e| format!("Не удалось создать деинсталлятор: {e}"))?;
    make_executable(&target)
}

#[cfg(unix)]
fn make_executable(path: &Path) -> Result<(), String> {
    use std::os::unix::fs::PermissionsExt;

    let mut permissions = fs::metadata(path)
        .map_err(|e| format!("Не удалось прочитать права {}: {e}", path.display()))?
        .permissions();
    permissions.set_mode(0o755);
    fs::set_permissions(path, permissions)
        .map_err(|e| format!("Не удалось сделать {} исполняемым: {e}", path.display()))
}

#[cfg(not(unix))]
fn make_executable(_path: &Path) -> Result<(), String> {
    Ok(())
}

#[cfg(windows)]
fn preflight_embedded_helper() -> Result<(), String> {
    embedded_helper_action("--check-install-directory")
}
#[cfg(windows)]
fn embedded_helper_action(action: &str) -> Result<(), String> {
    use std::io::Write;
    let nonce = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_err(|_| "Не удалось подготовить проверку службы")?
        .as_nanos();
    let path = std::env::temp_dir().join(format!(
        "nimbo-helper-check-{}-{nonce}.exe",
        std::process::id()
    ));
    let mut file = fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(&path)
        .map_err(|e| format!("Не удалось подготовить проверку службы: {e}"))?;
    let result = (|| {
        file.write_all(HELPER_BYTES)
            .and_then(|_| file.sync_all())
            .map_err(|e| format!("Не удалось подготовить проверку службы: {e}"))?;
        drop(file);
        // Check is read-only. Repair is invoked only by a separate consent command.
        run_status(&path, &[action])
    })();
    let _ = fs::remove_file(&path);
    result
}
fn helper_failure_message(code: i32) -> Option<&'static str> {
    match code {
        21 => Some("Windows разрешает обычному пользователю изменять защищённые папки службы. Этот случай нельзя исправить автоматически без риска для других программ. Прежняя версия и подписки сохранены; удалять Nimbo не нужно. Администратору нужно проверить права системного диска и Program Files."),
        22 => Some("Ядро Mihomo отсутствует или не соответствует этой сборке. Скачайте полный установщик заново."),
        23 => Some("Контрольная сумма ядра Mihomo не совпадает. Скачайте полный установщик заново."),
        24 => Some("NIMBO_PERMISSIONS_REPAIR_AVAILABLE"),
        25 => Some("Проверка исправления прав не пройдена. Исходные права восстановлены; прежняя установка сохранена."),
        26 => Some("Не удалось сохранить резервную копию прав. Права не изменены; прежняя установка сохранена."),
        27 => Some("В запросе Windows выбран другой администратор. Войдите под учётной записью, запускающей установщик, или попросите администратора проверить права диска. Права не изменены."),
        28 => Some("Не удалось проверить восстановление прав. Не повторяйте исправление; передайте администратору резервную копию Nimbo-permissions-backup-*.sddl из корня диска."),
        29 => Some("Для исправления требуется подтверждение администратора в запросе Windows. Права не изменены."),
        1223 => Some("Установка системной службы отменена в запросе прав администратора."),
        _ => None,
    }
}

fn verify_staged_dependency(path: &Path, embedded: &[u8]) -> Result<(), String> {
    let bytes =
        fs::read(path).map_err(|e| format!("Не удалось проверить {}: {e}", path.display()))?;
    if embedded.is_empty()
        || bytes.len() != embedded.len()
        || Sha256::digest(&bytes) != Sha256::digest(embedded)
    {
        return Err(format!(
            "Проверка TUN-компонента {} не пройдена: файл повреждён",
            path.display()
        ));
    }
    Ok(())
}

fn run_status(exe: &Path, args: &[&str]) -> Result<(), String> {
    let status = hidden_command(exe)
        .args(args)
        .status()
        .map_err(|e| format!("{}: {e}", exe.display()))?;
    if status.success() {
        Ok(())
    } else {
        if let Some(message) = status.code().and_then(helper_failure_message) {
            return Err(message.into());
        }
        Err(format!(
            "{} завершился с кодом {:?}",
            exe.display(),
            status.code()
        ))
    }
}

fn hidden_command<P: AsRef<Path>>(program: P) -> Command {
    let mut command = Command::new(program.as_ref());
    command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x08000000);
    }
    command
}

#[cfg(windows)]
fn prepare_windows_upgrade(install_dir: &Path) -> Result<(), String> {
    stop_nimbo_runtime_processes();
    stop_helper_for_upgrade(install_dir)?;
    std::thread::sleep(Duration::from_millis(700));
    Ok(())
}

#[cfg(windows)]
fn stop_nimbo_runtime_processes() {
    for image in [
        APP_EXE,
        "nimbo-ui.exe",
        "nimbo-desktop.exe",
        "tun2socks.exe",
        "xray.exe",
        "naive.exe",
        "trusttunnel_client.exe",
        "nimbo-awg.exe",
    ] {
        taskkill_image(image);
    }
}

#[cfg(windows)]
fn stop_helper_for_upgrade(install_dir: &Path) -> Result<(), String> {
    let (installed, running) = helper_state();
    if !installed {
        return Ok(());
    }

    if running {
        let helper = install_dir.join(HELPER_EXE);
        let stopped_by_helper = helper.exists() && run_status(&helper, &["--pre-install"]).is_ok();
        if !stopped_by_helper {
            stop_service_with_sc();
        }
    }

    wait_for_helper_stopped(Duration::from_secs(7));
    let (_, still_running) = helper_state();
    if still_running {
        return Err(
            "Не удалось остановить helper-сервис Nimbo. Закройте подключение и подтвердите запуск установщика от имени администратора."
                .into(),
        );
    }

    Ok(())
}

#[cfg(windows)]
fn stop_service_with_sc() {
    let _ = hidden_command("sc.exe")
        .args(["stop", SERVICE_NAME])
        .status();
}

#[cfg(windows)]
fn wait_for_helper_stopped(timeout: Duration) {
    let start = std::time::Instant::now();
    while start.elapsed() < timeout {
        let (_, running) = helper_state();
        if !running {
            return;
        }
        std::thread::sleep(Duration::from_millis(250));
    }
}

#[cfg(windows)]
fn taskkill_image(image: &str) {
    // Deliberately without `/T`: the in-app update path launches this installer
    // as a child of Nimbo.exe, so a tree kill of Nimbo.exe also killed the
    // installer itself — the update silently did nothing and Nimbo kept
    // offering it on every launch. Runtime children (xray, tun2socks, naive)
    // are terminated by their own image names anyway.
    let _ = hidden_command("taskkill.exe")
        .args(["/F", "/IM", image])
        .status();
}

#[cfg(not(windows))]
fn taskkill_image(_image: &str) {}

#[cfg(windows)]
fn create_start_menu_shortcut(install_dir: &Path) -> Result<(), String> {
    let start_menu = dirs::data_dir()
        .ok_or_else(|| "Не удалось определить AppData.".to_string())?
        .join("Microsoft")
        .join("Windows")
        .join("Start Menu")
        .join("Programs")
        .join(PRODUCT_NAME);
    fs::create_dir_all(&start_menu)
        .map_err(|e| format!("Не удалось создать папку меню Пуск: {e}"))?;
    create_shortcut(
        &start_menu.join("Nimbo.lnk"),
        &install_dir.join(APP_EXE),
        install_dir,
    )
}

#[cfg(target_os = "linux")]
fn create_start_menu_shortcut(install_dir: &Path) -> Result<(), String> {
    let applications = linux_applications_dir()?;
    fs::create_dir_all(&applications)
        .map_err(|e| format!("Не удалось создать папку приложений Linux: {e}"))?;
    fs::create_dir_all(linux_icon_dir()?)
        .map_err(|e| format!("Не удалось создать папку иконок Linux: {e}"))?;
    write_payload(&linux_icon_path()?, ICON_BYTES)?;
    write_linux_desktop_entry(&applications.join("nimbo.desktop"), install_dir, "nimbo")?;
    Ok(())
}

#[cfg(all(not(windows), not(target_os = "linux")))]
fn create_start_menu_shortcut(_install_dir: &Path) -> Result<(), String> {
    Ok(())
}

#[cfg(windows)]
fn create_desktop_shortcut(install_dir: &Path) -> Result<(), String> {
    let desktop =
        dirs::desktop_dir().ok_or_else(|| "Не удалось определить рабочий стол.".to_string())?;
    create_shortcut(
        &desktop.join("Nimbo.lnk"),
        &install_dir.join(APP_EXE),
        install_dir,
    )
}

#[cfg(target_os = "linux")]
fn create_desktop_shortcut(install_dir: &Path) -> Result<(), String> {
    let desktop = dirs::desktop_dir()
        .or_else(|| dirs::home_dir().map(|home| home.join("Desktop")))
        .ok_or_else(|| "Не удалось определить рабочий стол.".to_string())?;
    fs::create_dir_all(&desktop)
        .map_err(|e| format!("Не удалось создать папку рабочего стола: {e}"))?;
    let desktop_file = desktop.join("Nimbo.desktop");
    write_linux_desktop_entry(
        &desktop_file,
        install_dir,
        &install_dir.join("icon.png").to_string_lossy(),
    )?;
    make_executable(&desktop_file)
}

#[cfg(all(not(windows), not(target_os = "linux")))]
fn create_desktop_shortcut(_install_dir: &Path) -> Result<(), String> {
    Ok(())
}

#[cfg(windows)]
fn create_shortcut(link: &Path, target: &Path, working_dir: &Path) -> Result<(), String> {
    let script = format!(
        "$w=New-Object -ComObject WScript.Shell;$s=$w.CreateShortcut('{}');$s.TargetPath='{}';$s.WorkingDirectory='{}';$s.IconLocation='{},0';$s.Save()",
        ps_escape(link),
        ps_escape(target),
        ps_escape(working_dir),
        ps_escape(target),
    );
    let status = hidden_command("powershell.exe")
        .args([
            "-NoProfile",
            "-ExecutionPolicy",
            "Bypass",
            "-Command",
            &script,
        ])
        .status()
        .map_err(|e| format!("Не удалось создать ярлык: {e}"))?;
    if status.success() {
        Ok(())
    } else {
        Err("Не удалось создать ярлык.".into())
    }
}

fn ps_escape(path: &Path) -> String {
    path.to_string_lossy().replace('\'', "''")
}

#[cfg(target_os = "linux")]
fn linux_applications_dir() -> Result<PathBuf, String> {
    dirs::data_dir()
        .map(|base| base.join("applications"))
        .ok_or_else(|| "Не удалось определить XDG data dir.".to_string())
}

#[cfg(target_os = "linux")]
fn linux_icon_dir() -> Result<PathBuf, String> {
    dirs::data_dir()
        .map(|base| {
            base.join("icons")
                .join("hicolor")
                .join("256x256")
                .join("apps")
        })
        .ok_or_else(|| "Не удалось определить папку иконок Linux.".to_string())
}

#[cfg(target_os = "linux")]
fn linux_icon_path() -> Result<PathBuf, String> {
    Ok(linux_icon_dir()?.join("nimbo.png"))
}

#[cfg(target_os = "linux")]
fn write_linux_desktop_entry(path: &Path, install_dir: &Path, icon: &str) -> Result<(), String> {
    let app_path = install_dir.join(APP_EXE);
    let content = format!(
        "[Desktop Entry]\nType=Application\nName=Nimbo\nComment=Nimbo VPN client\nExec={} %u\nIcon={}\nTerminal=false\nCategories=Network;\nMimeType=x-scheme-handler/nimbo;\nStartupNotify=true\n",
        desktop_quote(&app_path),
        icon,
    );
    write_payload(path, content.as_bytes())?;
    make_executable(path)
}

#[cfg(target_os = "linux")]
fn desktop_quote(path: &Path) -> String {
    let escaped = path
        .to_string_lossy()
        .replace('\\', "\\\\")
        .replace('"', "\\\"");
    format!("\"{escaped}\"")
}

#[cfg(windows)]
fn write_registry(install_dir: &Path) -> Result<(), String> {
    use winreg::enums::HKEY_CURRENT_USER;
    use winreg::RegKey;

    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let (app_key, _) = hkcu
        .create_subkey(format!("Software\\{APP_ID}"))
        .map_err(|e| format!("Не удалось записать ключ приложения: {e}"))?;
    app_key
        .set_value("InstallDir", &install_dir.to_string_lossy().to_string())
        .map_err(|e| format!("Не удалось записать путь установки: {e}"))?;

    let uninstall_path =
        format!("Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\{APP_ID}");
    let (uninstall, _) = hkcu
        .create_subkey(uninstall_path)
        .map_err(|e| format!("Не удалось записать uninstall-запись: {e}"))?;
    uninstall
        .set_value("DisplayName", &PRODUCT_NAME)
        .map_err(reg_err)?;
    uninstall
        .set_value("DisplayVersion", &PRODUCT_VERSION)
        .map_err(reg_err)?;
    uninstall
        .set_value("Publisher", &"BBGGVP5")
        .map_err(reg_err)?;
    uninstall
        .set_value(
            "DisplayIcon",
            &install_dir.join(APP_EXE).to_string_lossy().to_string(),
        )
        .map_err(reg_err)?;
    uninstall
        .set_value(
            "InstallLocation",
            &install_dir.to_string_lossy().to_string(),
        )
        .map_err(reg_err)?;
    uninstall
        .set_value(
            "UninstallString",
            &format!(
                "\"{}\" --uninstall",
                install_dir.join(UNINSTALL_EXE).display()
            ),
        )
        .map_err(reg_err)?;
    uninstall.set_value("NoModify", &1u32).map_err(reg_err)?;
    uninstall.set_value("NoRepair", &1u32).map_err(reg_err)?;

    let (protocol, _) = hkcu
        .create_subkey("Software\\Classes\\nimbo")
        .map_err(|e| format!("Не удалось зарегистрировать nimbo://: {e}"))?;
    protocol
        .set_value("", &"URL:Nimbo Protocol")
        .map_err(reg_err)?;
    protocol.set_value("URL Protocol", &"").map_err(reg_err)?;
    let (icon, _) = hkcu
        .create_subkey("Software\\Classes\\nimbo\\DefaultIcon")
        .map_err(reg_err)?;
    icon.set_value("", &format!("{},0", install_dir.join(APP_EXE).display()))
        .map_err(reg_err)?;
    let (open, _) = hkcu
        .create_subkey("Software\\Classes\\nimbo\\shell\\open\\command")
        .map_err(reg_err)?;
    open.set_value(
        "",
        &format!("\"{}\" \"%1\"", install_dir.join(APP_EXE).display()),
    )
    .map_err(reg_err)?;
    Ok(())
}

#[cfg(target_os = "linux")]
fn write_registry(_install_dir: &Path) -> Result<(), String> {
    if linux_applications_dir()?.join("nimbo.desktop").exists() {
        let _ = hidden_command("xdg-mime")
            .args(["default", "nimbo.desktop", "x-scheme-handler/nimbo"])
            .status();
        if let Ok(applications) = linux_applications_dir() {
            let _ = hidden_command("update-desktop-database")
                .arg(applications)
                .status();
        }
    }
    Ok(())
}

#[cfg(all(not(windows), not(target_os = "linux")))]
fn write_registry(_install_dir: &Path) -> Result<(), String> {
    Ok(())
}

fn reg_err(error: std::io::Error) -> String {
    format!("Ошибка реестра: {error}")
}

#[cfg(windows)]
fn helper_state() -> (bool, bool) {
    let output = hidden_command("sc.exe")
        .args(["query", SERVICE_NAME])
        .output();
    let Ok(output) = output else {
        return (false, false);
    };
    let text = String::from_utf8_lossy(&output.stdout).to_ascii_uppercase();
    (output.status.success(), text.contains("RUNNING"))
}

#[cfg(not(windows))]
fn helper_state() -> (bool, bool) {
    (false, false)
}

/// Puts the `.old` binaries kept by `replace_payload` back and re-registers the
/// previous helper, so a failed upgrade leaves a working Nimbo behind.
#[cfg(windows)]
fn rollback_windows_payload(install_dir: &Path) {
    for name in [APP_EXE, HELPER_EXE] {
        let current = install_dir.join(name);
        let backup = old_payload_path(&current);
        if !backup.exists() {
            continue;
        }
        let _ = remove_file_with_retries(&current);
        let _ = rename_with_retries(&backup, &current);
    }

    let helper = install_dir.join(HELPER_EXE);
    if helper.exists() {
        let _ = run_status(&helper, &["--install"]);
    }
}

fn cleanup_old_binaries(install_dir: &Path) {
    for name in ["nimbo-svc.exe.old", "Nimbo.exe.old"] {
        let _ = fs::remove_file(install_dir.join(name));
    }
}

fn cleanup_old_tun_binaries(tun_dir: &Path) {
    for name in [
        "tun2socks.exe.old",
        "wintun.dll.old",
        "wintun.exe.old",
        "xray.exe.old",
        "naive.exe.old",
        "trusttunnel_client.exe.old",
        "geoip.dat.old",
        "geosite.dat.old",
    ] {
        let _ = fs::remove_file(tun_dir.join(name));
    }
}

#[cfg(windows)]
fn delete_shortcuts() {
    if let Some(desktop) = dirs::desktop_dir() {
        let _ = fs::remove_file(desktop.join("Nimbo.lnk"));
    }
    if let Some(data) = dirs::data_dir() {
        let dir = data
            .join("Microsoft")
            .join("Windows")
            .join("Start Menu")
            .join("Programs")
            .join(PRODUCT_NAME);
        let _ = fs::remove_file(dir.join("Nimbo.lnk"));
        let _ = fs::remove_dir(dir);
    }
}

#[cfg(target_os = "linux")]
fn delete_shortcuts() {
    if let Some(desktop) =
        dirs::desktop_dir().or_else(|| dirs::home_dir().map(|home| home.join("Desktop")))
    {
        let _ = fs::remove_file(desktop.join("Nimbo.desktop"));
    }
    if let Ok(applications) = linux_applications_dir() {
        let _ = fs::remove_file(applications.join("nimbo.desktop"));
    }
    if let Ok(icon) = linux_icon_path() {
        let _ = fs::remove_file(icon);
    }
}

#[cfg(all(not(windows), not(target_os = "linux")))]
fn delete_shortcuts() {}

#[cfg(windows)]
fn delete_registry() {
    use winreg::enums::HKEY_CURRENT_USER;
    use winreg::RegKey;
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let _ = hkcu.delete_subkey_all("Software\\Classes\\nimbo");
    let _ = hkcu.delete_subkey_all(format!(
        "Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\{APP_ID}"
    ));
    let _ = hkcu.delete_subkey_all(format!("Software\\{APP_ID}"));
}

#[cfg(not(windows))]
fn delete_registry() {}

#[cfg(windows)]
fn schedule_self_cleanup(install_dir: &Path) {
    // `Uninstall.exe` is the process running this code, so Windows refuses to
    // delete it — and with it still inside, the install folder cannot be
    // removed either. That is why «удалил, а папка и запись остались».
    // Two-step fix: hand the leftovers to a detached helper that waits for this
    // process to exit and deletes them right away, and register the same paths
    // for delete-on-reboot as a fallback in case that helper never runs.
    let uninstaller = install_dir.join(UNINSTALL_EXE);
    let _ = fs::remove_file(&uninstaller);
    let _ = fs::remove_dir(install_dir);

    let mut leftovers: Vec<PathBuf> = Vec::new();
    if install_dir.exists() {
        schedule_delete_on_reboot(&uninstaller);
        schedule_delete_on_reboot(install_dir);
        leftovers.push(install_dir.to_path_buf());
    }
    leftovers.extend(webview_setup_data_dir());
    spawn_detached_cleanup(&leftovers);
}

#[cfg(windows)]
fn webview_setup_data_dir() -> Option<PathBuf> {
    dirs::data_local_dir().map(|base| base.join("com.nimbo.setup"))
}

#[cfg(windows)]
fn schedule_delete_on_reboot(path: &Path) {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Storage::FileSystem::{MoveFileExW, MOVEFILE_DELAY_UNTIL_REBOOT};

    let wide: Vec<u16> = path
        .as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    unsafe {
        MoveFileExW(wide.as_ptr(), std::ptr::null(), MOVEFILE_DELAY_UNTIL_REBOOT);
    }
}

/// Fire-and-forget PowerShell that outlives us: it waits for this process to
/// exit (a running executable can only be deleted afterwards) and then removes
/// the given folders.
#[cfg(windows)]
fn spawn_detached_cleanup(paths: &[PathBuf]) {
    if paths.is_empty() {
        return;
    }

    let mut script = format!(
        "Wait-Process -Id {} -Timeout 600 -ErrorAction SilentlyContinue;",
        std::process::id()
    );
    for path in paths {
        script.push_str(&format!(
            "Remove-Item -LiteralPath '{}' -Recurse -Force -ErrorAction SilentlyContinue;",
            ps_escape(path)
        ));
    }

    let _ = hidden_command("powershell.exe")
        .args([
            "-NoProfile",
            "-ExecutionPolicy",
            "Bypass",
            "-WindowStyle",
            "Hidden",
            "-Command",
            &script,
        ])
        .spawn();
}

#[cfg(target_os = "linux")]
fn schedule_self_cleanup(install_dir: &Path) {
    let _ = fs::remove_dir_all(install_dir);
}

#[cfg(all(not(windows), not(target_os = "linux")))]
fn schedule_self_cleanup(_install_dir: &Path) {}

/// Имя привилегированного хелпера рядом с приложением.
#[cfg(target_os = "linux")]
const LINUX_HELPER_EXE: &str = "nimbo-svc";

/// Регистрирует systemd-юнит через pkexec: графическая установка не должна
/// требовать терминала. Владельцем считаем текущего пользователя — именно
/// ему хелпер потом разрешит поднимать туннель.
#[cfg(target_os = "linux")]
fn install_linux_helper(helper_path: &Path) -> Result<(), String> {
    let uid = unsafe { libc::getuid() }.to_string();
    let status = Command::new("pkexec")
        .arg(helper_path)
        .arg("--install-service")
        .arg(&uid)
        .status()
        .map_err(|e| format!("не удалось запустить pkexec: {e}"))?;
    if !status.success() {
        return Err("установка службы отменена или не удалась".into());
    }
    Ok(())
}

/// Снимает юнит. Ошибки не критичны: пользователь мог отказаться от запроса
/// прав, а файлы приложения удаляются в любом случае.
#[cfg(target_os = "linux")]
fn uninstall_linux_helper(install_dir: &Path) {
    let helper_path = install_dir.join(LINUX_HELPER_EXE);
    if !helper_path.exists() {
        return;
    }
    let _ = Command::new("pkexec")
        .arg(&helper_path)
        .arg("--uninstall-service")
        .status();
}

#[cfg(test)]
mod awg_install_tests {
    use super::*;
    use std::sync::atomic::AtomicU64;

    struct Fixture(PathBuf);
    impl Fixture {
        fn new() -> Self {
            static NEXT: AtomicU64 = AtomicU64::new(0);
            let root = Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../../target/installer-awg-tests")
                .join(format!(
                    "{}-{}",
                    std::process::id(),
                    NEXT.fetch_add(1, Ordering::Relaxed)
                ));
            fs::create_dir_all(&root).unwrap();
            Self(root)
        }
    }
    impl Drop for Fixture {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn helper_error_is_actionable_without_exposing_unrelated_logs() {
        assert!(helper_failure_message(21)
            .unwrap()
            .contains("удалять Nimbo не нужно"));
        assert_eq!(
            helper_failure_message(24),
            Some("NIMBO_PERMISSIONS_REPAIR_AVAILABLE")
        );
        assert!(helper_failure_message(26)
            .unwrap()
            .contains("Права не изменены"));
        assert!(helper_failure_message(27)
            .unwrap()
            .contains("другой администратор"));
        assert!(helper_failure_message(22)
            .unwrap()
            .contains("полный установщик"));
        assert!(helper_failure_message(1223).unwrap().contains("отменена"));
        assert!(helper_failure_message(1).is_none());
    }
    #[test]
    fn staged_dependency_is_verified_offline_and_rejects_corruption() {
        let fixture = Fixture::new();
        let path = fixture.0.join("wintun.dll");
        assert!(verify_staged_dependency(&path, b"embedded driver").is_err());
        fs::write(&path, b"embedded driver").unwrap();
        verify_staged_dependency(&path, b"embedded driver").unwrap();
        fs::write(&path, b"changed driver!").unwrap();
        assert!(verify_staged_dependency(&path, b"embedded driver").is_err());
        assert!(verify_staged_dependency(&path, b"").is_err());
    }
    #[test]
    fn embedded_awg_installs_exact_bytes_in_runtime_resource_layout() {
        let fixture = Fixture::new();
        verify_embedded_awg().unwrap();
        let installation = install_awg_payload(&fixture.0).unwrap();
        let (binary, manifest) = awg_paths(&fixture.0).unwrap();
        let layout = awg_payload::target_layout(env!("NIMBO_TARGET_TRIPLE")).unwrap();
        assert_eq!(
            binary,
            fixture
                .0
                .join("resources/awg")
                .join(layout.platform)
                .join(layout.filename)
        );
        assert_eq!(fs::read(&binary).unwrap(), AWG_BYTES);
        assert_eq!(fs::read(&manifest).unwrap(), AWG_MANIFEST_BYTES);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(
                fs::metadata(&binary).unwrap().permissions().mode() & 0o111,
                0o111
            );
        }
        installation.commit();
        verify_installed_awg(&fixture.0).unwrap();
        assert!(!old_payload_path(&binary).exists());
        assert!(!old_payload_path(&manifest).exists());
    }

    #[test]
    fn failed_health_check_restores_previous_binary_and_manifest() {
        let fixture = Fixture::new();
        let (binary, manifest) = awg_paths(&fixture.0).unwrap();
        write_payload(&binary, b"previous binary").unwrap();
        write_payload(&manifest, b"previous manifest").unwrap();
        let installation = install_awg_payload(&fixture.0).unwrap();
        verify_installed_awg(&fixture.0).unwrap();
        drop(installation); // Same rollback path as either Windows health failure.
        assert_eq!(fs::read(&binary).unwrap(), b"previous binary");
        assert_eq!(fs::read(&manifest).unwrap(), b"previous manifest");
    }

    #[test]
    fn successful_upgrade_removes_old_pair_only_after_commit() {
        let fixture = Fixture::new();
        let (binary, manifest) = awg_paths(&fixture.0).unwrap();
        write_payload(&binary, b"previous binary").unwrap();
        write_payload(&manifest, b"previous manifest").unwrap();
        let installation = install_awg_payload(&fixture.0).unwrap();
        assert_eq!(
            fs::read(old_payload_path(&binary)).unwrap(),
            b"previous binary"
        );
        assert_eq!(
            fs::read(old_payload_path(&manifest)).unwrap(),
            b"previous manifest"
        );
        installation.commit();
        verify_installed_awg(&fixture.0).unwrap();
        assert!(!old_payload_path(&binary).exists());
        assert!(!old_payload_path(&manifest).exists());
    }

    #[test]
    fn failed_fresh_install_removes_uncommitted_pair() {
        let fixture = Fixture::new();
        let (binary, manifest) = awg_paths(&fixture.0).unwrap();
        drop(install_awg_payload(&fixture.0).unwrap());
        assert!(!binary.exists());
        assert!(!manifest.exists());
    }

    #[test]
    fn partial_write_failure_restores_binary_and_preserves_existing_directory() {
        let fixture = Fixture::new();
        let (binary, manifest) = awg_paths(&fixture.0).unwrap();
        write_payload(&binary, b"previous binary").unwrap();
        fs::create_dir(&manifest).unwrap();
        assert!(install_awg_payload(&fixture.0).is_err());
        assert_eq!(fs::read(&binary).unwrap(), b"previous binary");
        assert!(manifest.is_dir());
    }

    #[test]
    fn installed_verification_rejects_disk_tampering() {
        let fixture = Fixture::new();
        let installation = install_awg_payload(&fixture.0).unwrap();
        let (binary, manifest) = awg_paths(&fixture.0).unwrap();
        fs::write(&binary, b"changed").unwrap();
        assert!(verify_installed_awg(&fixture.0).is_err());
        fs::write(&binary, AWG_BYTES).unwrap();
        fs::write(&manifest, b"{}").unwrap();
        assert!(verify_installed_awg(&fixture.0).is_err());
        drop(installation);
    }

    #[test]
    fn health_failure_restores_app_helper_and_matching_awg_pair() {
        let fixture = Fixture::new();
        let (binary, manifest) = awg_paths(&fixture.0).unwrap();
        write_payload(&fixture.0.join(APP_EXE), b"previous app").unwrap();
        write_payload(&fixture.0.join(HELPER_EXE), b"previous helper").unwrap();
        write_payload(&binary, b"previous awg").unwrap();
        write_payload(&manifest, b"previous manifest").unwrap();
        let (app, awg) = install_runtime_payloads(&fixture.0).unwrap();
        assert_eq!(fs::read(fixture.0.join(APP_EXE)).unwrap(), MAIN_APP_BYTES);
        assert_eq!(fs::read(fixture.0.join(HELPER_EXE)).unwrap(), HELPER_BYTES);
        verify_installed_awg(&fixture.0).unwrap();
        drop(app);
        drop(awg);
        assert_eq!(fs::read(fixture.0.join(APP_EXE)).unwrap(), b"previous app");
        assert_eq!(
            fs::read(fixture.0.join(HELPER_EXE)).unwrap(),
            b"previous helper"
        );
        assert_eq!(fs::read(binary).unwrap(), b"previous awg");
        assert_eq!(fs::read(manifest).unwrap(), b"previous manifest");
    }

    #[test]
    fn awg_write_failure_leaves_previous_app_and_helper_untouched() {
        let fixture = Fixture::new();
        let (binary, manifest) = awg_paths(&fixture.0).unwrap();
        write_payload(&fixture.0.join(APP_EXE), b"previous app").unwrap();
        write_payload(&fixture.0.join(HELPER_EXE), b"previous helper").unwrap();
        write_payload(&binary, b"previous awg").unwrap();
        fs::create_dir(&manifest).unwrap();
        assert!(install_runtime_payloads(&fixture.0).is_err());
        assert_eq!(fs::read(fixture.0.join(APP_EXE)).unwrap(), b"previous app");
        assert_eq!(
            fs::read(fixture.0.join(HELPER_EXE)).unwrap(),
            b"previous helper"
        );
        assert_eq!(fs::read(binary).unwrap(), b"previous awg");
    }

    #[test]
    fn helper_write_failure_restores_replaced_app_and_awg() {
        let fixture = Fixture::new();
        let (binary, manifest) = awg_paths(&fixture.0).unwrap();
        write_payload(&fixture.0.join(APP_EXE), b"previous app").unwrap();
        fs::create_dir(fixture.0.join(HELPER_EXE)).unwrap();
        write_payload(&binary, b"previous awg").unwrap();
        write_payload(&manifest, b"previous manifest").unwrap();
        assert!(install_runtime_payloads(&fixture.0).is_err());
        assert_eq!(fs::read(fixture.0.join(APP_EXE)).unwrap(), b"previous app");
        assert_eq!(fs::read(binary).unwrap(), b"previous awg");
        assert_eq!(fs::read(manifest).unwrap(), b"previous manifest");
    }
    #[test]
    fn mihomo_payload_is_exact_and_rolls_back_with_app() {
        let fixture = Fixture::new();
        for (relative, _, _) in MIHOMO_FILES {
            write_payload(
                &fixture.0.join("resources/mihomo").join(relative),
                b"previous resource",
            )
            .unwrap();
        }
        let (app, awg) = install_runtime_payloads(&fixture.0).unwrap();
        for (relative, bytes, _) in MIHOMO_FILES {
            assert_eq!(
                fs::read(fixture.0.join("resources/mihomo").join(relative)).unwrap(),
                unpack_mihomo(bytes).unwrap()
            );
        }
        drop(app);
        drop(awg);
        for (relative, _, _) in MIHOMO_FILES {
            assert_eq!(
                fs::read(fixture.0.join("resources/mihomo").join(relative)).unwrap(),
                b"previous resource"
            );
        }
    }

    #[test]
    fn mihomo_write_failure_restores_earlier_resources() {
        let fixture = Fixture::new();
        let Some((last, _, _)) = MIHOMO_FILES.last() else {
            return;
        };
        let root = fixture.0.join("resources/mihomo");
        for (relative, _, _) in &MIHOMO_FILES[..MIHOMO_FILES.len() - 1] {
            write_payload(&root.join(relative), b"previous resource").unwrap();
        }
        fs::create_dir_all(root.join(last)).unwrap();
        assert!(install_runtime_payloads(&fixture.0).is_err());
        assert!(!fixture.0.join(APP_EXE).exists());
        for (relative, _, _) in &MIHOMO_FILES[..MIHOMO_FILES.len() - 1] {
            assert_eq!(fs::read(root.join(relative)).unwrap(), b"previous resource");
        }
    }
    #[test]
    fn mihomo_commit_keeps_exact_resources_without_private_stage_receipt() {
        #[cfg(all(windows, target_arch = "x86_64"))]
        assert!(!MIHOMO_FILES.is_empty());
        let fixture = Fixture::new();
        let (app, awg) = install_runtime_payloads(&fixture.0).unwrap();
        app.commit();
        awg.commit();
        for (relative, bytes, _) in MIHOMO_FILES {
            let path = fixture.0.join("resources/mihomo").join(relative);
            assert_eq!(fs::read(&path).unwrap(), unpack_mihomo(bytes).unwrap());
            assert!(!old_payload_path(&path).exists());
        }
        assert!(!fixture
            .0
            .join("resources/mihomo/windows-x64/desktop-stage-receipt.json")
            .exists());
    }
}
