#!/usr/bin/env python3
"""Pack the Rust desktop shell into AppImage, DEB and RPM without Tauri.

The packages mirror the resource layout the Tauri bundles used, so the runtime
(``exe_dir/resources``) and the payload checkers keep working unchanged:

    /usr/lib/Nimbo/nimbo-desktop
    /usr/lib/Nimbo/resources/...
    /usr/bin/nimbo            -> ../lib/Nimbo/nimbo-desktop
    /usr/bin/nimbo-svc        (privileged Linux helper)

Run this only on Linux (or WSL/GitHub Actions); the release workflow does.
"""

from __future__ import annotations

import argparse
import hashlib
import json
import os
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
RESOURCES = ROOT / "apps/ui/src-tauri/resources"
ICONS = ROOT / "apps/ui/src-tauri/icons"

TARGETS = {
    "x86_64-unknown-linux-gnu": {
        "platform": "linux-x64",
        "deb": "amd64",
        "rpm": "x86_64",
        "appimage": "x86_64",
    },
    "aarch64-unknown-linux-gnu": {
        "platform": "linux-arm64",
        "deb": "arm64",
        "rpm": "aarch64",
        "appimage": "aarch64",
    },
}


def run(*args: object, cwd: Path | None = None, env: dict[str, str] | None = None) -> None:
    subprocess.run(
        [str(arg) for arg in args],
        check=True,
        cwd=str(cwd) if cwd else None,
        env=env,
    )


def sha256(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as stream:
        for chunk in iter(lambda: stream.read(1024 * 1024), b""):
            digest.update(chunk)
    return digest.hexdigest()


def copy_tree(source: Path, destination: Path) -> None:
    shutil.copytree(source, destination, dirs_exist_ok=True)


def install_binary(source: Path, destination: Path, mode: int = 0o755) -> None:
    destination.parent.mkdir(parents=True, exist_ok=True)
    shutil.copyfile(source, destination)
    destination.chmod(mode)


def stage_resources(stage: Path, platform: str, resources_root: Path) -> None:
    """Copy exactly what ``tauri.linux.conf.json`` used to ship for Linux."""
    bundle = stage / "usr/lib/Nimbo"
    resources = bundle / "resources"
    resources.mkdir(parents=True, exist_ok=True)

    for name in ("awg", "naive", "trusttunnel"):
        source = resources_root / name / platform
        if not source.is_dir():
            if name == "naive" and platform != "linux-x64":
                continue
            raise SystemExit(f"missing staged {name} payload: {source}")
        copy_tree(source, resources / name / platform)

    for name in ("LICENSE", "README.txt"):
        source = resources_root / "trusttunnel" / name
        if source.is_file():
            shutil.copyfile(source, resources / "trusttunnel" / name)

    helper = resources_root / "helper/linux"
    for name in ("nimbo-svc", "nimbo-svc.zip", "nimbo-svc.manifest.json"):
        source = helper / name
        if not source.is_file():
            raise SystemExit(f"missing staged Linux helper file: {source}")
    copy_tree(helper, resources / "helper/linux")

    mihomo = resources_root / "mihomo" / platform
    if not mihomo.is_dir():
        raise SystemExit(f"missing staged Mihomo payload: {mihomo}")
    target = resources / "mihomo" / platform
    target.mkdir(parents=True, exist_ok=True)
    for name in ("nimbo-mihomo.zip", "build-manifest.json"):
        source = mihomo / name
        if not source.is_file():
            raise SystemExit(f"missing staged Mihomo file: {source}")
        shutil.copyfile(source, target / name)
    for name in ("adapter-source", "notices"):
        source = mihomo / name
        if not source.is_dir():
            raise SystemExit(f"missing staged Mihomo folder: {source}")
        copy_tree(source, target / name)


def stage_tree(
    stage: Path, platform: str, app: Path, helper: Path, resources_root: Path
) -> None:
    install_binary(app, stage / "usr/lib/Nimbo/nimbo-desktop")
    install_binary(helper, stage / "usr/bin/nimbo-svc")
    (stage / "usr/bin").mkdir(parents=True, exist_ok=True)
    link = stage / "usr/bin/nimbo"
    if link.exists() or link.is_symlink():
        link.unlink()
    link.symlink_to("../lib/Nimbo/nimbo-desktop")
    stage_resources(stage, platform, resources_root)

    applications = stage / "usr/share/applications"
    applications.mkdir(parents=True, exist_ok=True)
    (applications / "nimbo.desktop").write_text(DESKTOP_ENTRY, encoding="utf-8", newline="\n")
    icons = stage / "usr/share/icons/hicolor/256x256/apps"
    icons.mkdir(parents=True, exist_ok=True)
    shutil.copyfile(ICONS / "128x128@2x.png", icons / "nimbo.png")
    (stage / "usr/share/icons/hicolor/256x256/apps/nimbo.png").chmod(0o644)


DESKTOP_ENTRY = """\
[Desktop Entry]
Type=Application
Name=Nimbo
GenericName=VPN client
Comment=Secure access through Xray, Mihomo and TrustTunnel
Exec=nimbo %U
TryExec=nimbo
Icon=nimbo
Terminal=false
Categories=Network;Utility;
Keywords=vpn;proxy;xray;mihomo;trusttunnel;
MimeType=x-scheme-handler/nimbo;
StartupWMClass=Nimbo
"""

APP_RUN = """\
#!/bin/sh
HERE="$(dirname "$(readlink -f "$0")")"
exec "$HERE/usr/lib/Nimbo/nimbo-desktop" "$@"
"""


def package_version(version: str) -> str:
    return version


def rpm_version(version: str) -> tuple[str, str]:
    """RPM forbids ``-`` in Version, so ``1.4.0-beta.1`` becomes 1.4.0/0.beta.1."""
    if "-" in version:
        base, suffix = version.split("-", 1)
        return base, "0." + suffix.replace("-", ".")
    return version, "1"


def build_deb(stage: Path, out: Path, version: str, arch: str, app_name: str) -> Path:
    root = stage.parent / "deb-root"
    if root.exists():
        shutil.rmtree(root)
    root.mkdir(parents=True)
    shutil.copytree(stage, root, symlinks=True, dirs_exist_ok=True)

    control = root / "DEBIAN/control"
    control.parent.mkdir(parents=True, exist_ok=True)
    installed_kib = sum(
        file.stat().st_size for file in root.rglob("*") if file.is_file()
    ) // 1024
    control.write_text(
        "\n".join(
            [
                "Package: nimbo",
                f"Version: {package_version(version)}",
                "Section: net",
                "Priority: optional",
                f"Architecture: {arch}",
                "Maintainer: Nimbo <support@nimbo.app>",
                f"Installed-Size: {installed_kib}",
                "Depends: libc6 (>= 2.31)",
                "Homepage: https://github.com/BBGGVP5/nimbo",
                "Description: Nimbo VPN client",
                " Nimbo is a cross-platform VPN client for Xray, Mihomo and",
                " TrustTunnel with a native Rust desktop interface.",
            ]
        )
        + "\n",
        encoding="utf-8",
        newline="\n",
    )
    # Deterministic metadata for reproducible archives.
    for path in root.rglob("*"):
        if path.is_dir():
            path.chmod(0o755)
        elif path.is_symlink():
            continue
        else:
            path.chmod(0o755 if os.access(path, os.X_OK) else 0o644)

    out.mkdir(parents=True, exist_ok=True)
    target = out / f"nimbo_{version}_{arch}.deb"
    run("dpkg-deb", "--build", "--root-owner-group", root, target, cwd=ROOT)
    return target


def build_rpm(stage: Path, out: Path, version: str, arch: str, app_name: str) -> Path:
    rpm_version_value, release = rpm_version(version)
    top = stage.parent / "rpmbuild"
    if top.exists():
        shutil.rmtree(top)
    (top / "BUILD").mkdir(parents=True)
    (top / "RPMS").mkdir(parents=True)
    (top / "SOURCES").mkdir(parents=True)
    (top / "SPECS").mkdir(parents=True)
    (top / "SRPMS").mkdir(parents=True)

    payload = stage.parent / "rpm-payload"
    if payload.exists():
        shutil.rmtree(payload)
    shutil.copytree(stage, payload, symlinks=True, dirs_exist_ok=True)

    spec = top / "SPECS/nimbo.spec"
    spec.write_text(
        f"""\
%global debug_package %{{nil}}
%global _build_id_links none
%global __os_install_post %{{nil}}
Name: nimbo
Version: {rpm_version_value}
Release: {release}
Summary: Nimbo VPN client
License: Proprietary
BuildArch: {arch}
AutoReqProv: no
%description
Nimbo is a cross-platform VPN client for Xray, Mihomo and TrustTunnel with a
native Rust desktop interface.
%install
rm -rf %{{buildroot}}
mkdir -p %{{buildroot}}
cp -a {payload}/. %{{buildroot}}/
%files
%attr(0755,root,root) /usr/lib/Nimbo/nimbo-desktop
%attr(0755,root,root) /usr/lib/Nimbo/resources
%attr(0755,root,root) /usr/bin/nimbo-svc
/usr/bin/nimbo
/usr/share/applications/nimbo.desktop
/usr/share/icons/hicolor/256x256/apps/nimbo.png
""",
        encoding="utf-8",
        newline="\n",
    )
    run(
        "rpmbuild",
        "-bb",
        spec,
        "--define",
        f"_topdir {top}",
        "--target",
        arch,
    )
    matches = list((top / "RPMS").rglob("*.rpm"))
    if len(matches) != 1:
        raise SystemExit(f"expected one RPM, found {matches}")
    out.mkdir(parents=True, exist_ok=True)
    target = out / f"nimbo-{rpm_version_value}-{release}.{arch}.rpm"
    shutil.copyfile(matches[0], target)
    return target


def build_appimage(stage: Path, out: Path, version: str, arch: str, app_name: str) -> Path:
    appdir = stage.parent / "Nimbo.AppDir"
    if appdir.exists():
        shutil.rmtree(appdir)
    appdir.mkdir(parents=True)
    shutil.copytree(stage, appdir, symlinks=True, dirs_exist_ok=True)

    (appdir / "AppRun").write_text(APP_RUN, encoding="utf-8", newline="\n")
    (appdir / "AppRun").chmod(0o755)
    shutil.copyfile(appdir / "usr/share/applications/nimbo.desktop", appdir / "nimbo.desktop")
    shutil.copyfile(appdir / "usr/share/icons/hicolor/256x256/apps/nimbo.png", appdir / "nimbo.png")
    (appdir / "nimbo.png").chmod(0o644)
    diricon = appdir / ".DirIcon"
    if diricon.exists() or diricon.is_symlink():
        diricon.unlink()
    diricon.symlink_to("nimbo.png")

    tool = os.environ.get("APPIMAGETOOL")
    if not tool:
        for name in ("appimagetool", f"appimagetool-{arch}.AppImage"):
            found = shutil.which(name)
            if found:
                tool = found
                break
    if not tool:
        raise SystemExit("appimagetool not found; set APPIMAGETOOL to its path")

    out.mkdir(parents=True, exist_ok=True)
    target = out / f"Nimbo-{version}-{arch}.AppImage"
    env = dict(os.environ)
    # GitHub runners have no libfuse2 by default; extract-and-run still builds.
    env.setdefault("APPIMAGE_EXTRACT_AND_RUN", "1")
    env["ARCH"] = arch
    run(tool, appdir, target, env=env)
    target.chmod(0o755)
    return target


def main(argv: list[str]) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--target", required=True, choices=sorted(TARGETS))
    parser.add_argument("--version", default=None)
    parser.add_argument("--binaries", type=Path, default=None)
    parser.add_argument("--resources", type=Path, default=RESOURCES)
    parser.add_argument("--out", type=Path, default=ROOT / "target/release/bundle")
    parser.add_argument("--stage-only", type=Path, default=None)
    args = parser.parse_args(argv)

    info = TARGETS[args.target]
    version = args.version
    if version is None:
        version = json.loads((ROOT / "apps/ui/package.json").read_text(encoding="utf-8"))["version"]

    binaries = args.binaries or (
        Path(os.environ.get("CARGO_TARGET_DIR", ROOT / "target"))
        / args.target
        / "release"
    )
    if not binaries.is_dir():
        binaries = ROOT / "target" / args.target / "release"
    app = binaries / "nimbo-desktop"
    helper = binaries / "nimbo-svc"
    for path in (app, helper):
        if not path.is_file():
            raise SystemExit(f"missing native binary: {path} (build it first)")

    if args.stage_only:
        stage = args.stage_only
        if stage.exists():
            shutil.rmtree(stage)
        stage.mkdir(parents=True)
        stage_tree(stage, info["platform"], app, helper, args.resources)
        print(f"staged {args.target} payload at {stage}")
        return 0

    with tempfile.TemporaryDirectory(prefix="nimbo-linux-package-") as temporary:
        stage = Path(temporary) / "stage"
        stage.mkdir()
        stage_tree(stage, info["platform"], app, helper, args.resources)
        created = [
            build_appimage(stage, args.out / "appimage", version, info["appimage"], "Nimbo"),
            build_deb(stage, args.out / "deb", version, info["deb"], "nimbo"),
            build_rpm(stage, args.out / "rpm", version, info["rpm"], "nimbo"),
        ]
    for path in created:
        print(f"{path}  {path.stat().st_size} bytes  sha256={sha256(path)}")
    return 0


if __name__ == "__main__":
    try:
        raise SystemExit(main(sys.argv[1:]))
    except subprocess.CalledProcessError as error:
        print(f"command failed: {error}", file=sys.stderr)
        raise SystemExit(error.returncode)
