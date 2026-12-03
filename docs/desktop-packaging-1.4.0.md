# Desktop packaging for 1.4.0-beta.1

The desktop application is `nimbo-desktop` (Rust + egui). The Tauri/React
application (`nimbo-ui`) is no longer part of any shipped desktop payload. The
Tauri installer wizard in `apps/installer` stays, because it is the setup UI,
not the product UI; it now embeds `nimbo-desktop` instead of `nimbo-ui`.

## What ships

### Windows

`apps/installer/build-custom-installer.ps1` builds, for every supported MSVC
target:

1. `cargo build -p nimbo-desktop --release --target <triple>`
2. `cargo build -p nimbo-svc --release --target <triple>`

`apps/installer/src-tauri/src/payload.rs` embeds those binaries and writes them
as:

| Installed path | Source |
| --- | --- |
| `Nimbo.exe` | `target/<triple>/release/nimbo-desktop.exe` |
| `nimbo-svc.exe` | `target/<triple>/release/nimbo-svc.exe` |
| `resources/...` | staged AWG, Mihomo, Naive, TrustTunnel, TUN payloads |

The installer no longer runs `npm run build` in `apps/ui`; the React `dist`
directory is not read or embedded.

The installer exposes `--update-health-check` and `--install-tun` to the app,
and registers the `nimbo://` scheme with `Nimbo.exe` as its handler.

### Linux

`apps/ui/scripts/build-linux.mjs` prepares the Mihomo core and the privileged
helper, builds `nimbo-desktop` and `nimbo-svc`, and then runs
`tools/desktop/package-linux.py`, which emits AppImage, DEB and RPM without
Tauri:

```
/usr/lib/Nimbo/nimbo-desktop
/usr/lib/Nimbo/resources/{awg,naive,trusttunnel,helper,mihomo}/...
/usr/bin/nimbo            -> ../lib/Nimbo/nimbo-desktop
/usr/bin/nimbo-svc
/usr/share/applications/nimbo.desktop
/usr/share/icons/hicolor/256x256/apps/nimbo.png
```

The resource set mirrors the old `tauri.linux.conf.json`: only the current
Linux platform, the helper binary/archive/manifest, and the Mihomo archive,
source inventory and notices. The unpacked Mihomo binary is not shipped; the
runtime extracts it into the cache after checking the pinned digest.

`release.yml` installs `appimagetool` for the runner architecture, sets
`APPIMAGE_EXTRACT_AND_RUN=1` (GitHub runners have no `libfuse2`), and runs the
Rust packager for both `x86_64` and `aarch64`.

## Acceptance evidence

| Criterion | Evidence |
| --- | --- |
| `release.yml` dry run builds Windows + Linux x64 | run URL: _(fill after dispatch)_ |
| Windows install / launch / uninstall | installer build log + probe output: _(fill)_ |
| Self-update from previous beta | updater log: _(fill)_ |
| No `apps/ui/dist` in payloads | `check_linux_payload.py` asserts `usr/lib/Nimbo/nimbo-desktop` and no HTML web bundle; `check-custom-payload.py` matches the exact `nimbo-desktop` bytes |
| `nimbo://` opens the Rust app | `deep_links_select_existing_shell_routes` test + installer registry entry |
| Version `1.4.0-beta.1`, code 22 / build 193 | `python tools/release/check-versions.py v1.4.0-beta.1` |

## Local commands

```powershell
# Windows installer (x64 only)
powershell -NoProfile -ExecutionPolicy Bypass `
  -File apps/installer/build-custom-installer.ps1 -Target x86_64-pc-windows-msvc
python tools/release/check-custom-payload.py windows-x64

# Update probe used by the installer
target\x86_64-pc-windows-msvc\release\nimbo-desktop.exe --update-health-check

# Headless install / uninstall (packaging smoke tests)
target\release\bundle\custom\windows\NimboSetup_1.4.0-beta.1_x64.exe --install --silent
target\release\bundle\custom\windows\NimboSetup_1.4.0-beta.1_x64.exe --install --silent --dir D:\Nimbo
"$env:LOCALAPPDATA\Programs\Nimbo\Uninstall.exe" --uninstall --silent

# Updater evidence (prints JSON, then downloads and verifies the digest)
target\x86_64-pc-windows-msvc\release\nimbo-desktop.exe --update-check
target\x86_64-pc-windows-msvc\release\nimbo-desktop.exe --update-download
```

```bash
# Linux packages (run on Linux)
APPIMAGETOOL=/path/to/appimagetool APPIMAGE_EXTRACT_AND_RUN=1 \
  node apps/ui/scripts/build-linux.mjs --target x86_64-unknown-linux-gnu
python tools/release/check_linux_payload.py --target x86_64-unknown-linux-gnu
```

## Notes

- The packaging version is read from `apps/ui/package.json`, which the version
  guard keeps in lockstep with the workspace, Android and iOS metadata.
- RPM cannot contain `-` in `Version`, so `1.4.0-beta.1` is packaged as
  `Version: 1.4.0`, `Release: 0.beta.1`.
- `nimbo://home`, `nimbo://settings`, `nimbo://about`, ... are mapped by
  `Screen::from_route`; unknown routes keep the last persisted screen.
