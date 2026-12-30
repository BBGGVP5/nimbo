#!/usr/bin/env python3
"""Check the actual compiled custom installer, without installing or running it."""
import hashlib
import json
import mmap
from pathlib import Path
import struct
import sys
import zipfile

import zstandard

ZSTD_MAGIC = bytes.fromhex("28b52ffd")

ROOT = Path(__file__).resolve().parents[2]
TARGETS = {
    "windows-x64": ("x86_64-pc-windows-msvc", "x64", 0x8664),
    "windows-x86": ("i686-pc-windows-msvc", "x86", 0x14C),
    "windows-arm64": ("aarch64-pc-windows-msvc", "arm64", 0xAA64),
    "linux-x64": ("x86_64-unknown-linux-gnu", "x64", 62),
}


def machine(data, windows):
    if windows:
        assert data[:2] == b"MZ", "Expected PE executable"
        offset = struct.unpack_from("<I", data, 0x3C)[0]
        assert data[offset:offset + 4] == b"PE\0\0", "Invalid PE header"
        return struct.unpack_from("<H", data, offset + 4)[0]
    assert data[:4] == b"\x7fELF" and data[5] == 1, "Expected little-endian ELF"
    return struct.unpack_from("<H", data, 18)[0]


def zstd_digests(compiled):
    """SHA-256 of every zstd frame embedded in the installer (Mihomo ships compressed)."""
    digests = set()
    view = memoryview(compiled)
    decompressor = zstandard.ZstdDecompressor()
    start = compiled.find(ZSTD_MAGIC)
    while start >= 0:
        try:
            digests.add(hashlib.sha256(decompressor.decompress(view[start:])).hexdigest())
        except zstandard.ZstdError:
            pass  # the magic also occurs by chance inside other binaries
        start = compiled.find(ZSTD_MAGIC, start + 1)
    return digests


def main():
    selected = sys.argv[1:] or list(TARGETS)
    version = json.loads((ROOT / "apps/ui/package.json").read_text())["version"]
    xray_release = json.loads((ROOT / "apps/ui/src-tauri/xray-release.json").read_text())
    assert xray_release["version"] == "26.12.22", "Unexpected desktop core pin"
    for platform in selected:
        target, arch, expected_machine = TARGETS[platform]
        windows = platform.startswith("windows")
        suffix = ".exe" if windows else ""
        family = "windows" if windows else "linux"
        installer = ROOT / f"target/release/bundle/custom/{family}/NimboSetup_{version}_{arch}{suffix}"
        awg = ROOT / f"apps/ui/src-tauri/resources/awg/{platform}/nimbo-awg{suffix}"
        manifest = json.loads(Path(str(awg) + ".manifest.json").read_text())
        assert manifest["target"] == target and manifest["version"] == "v3.1.20261221"
        awg_bytes = awg.read_bytes()
        assert hashlib.sha256(awg_bytes).hexdigest() == manifest["sha256"], "AWG digest mismatch"
        parts = [("AWG", awg_bytes)]
        if windows:
            xray_asset = next(asset for asset in xray_release["assets"] if asset["target"] == target)
            for filename, expected_hash in xray_asset["files"].items():
                data = (ROOT / "target/xray" / target / filename).read_bytes()
                assert hashlib.sha256(data).hexdigest() == expected_hash, f"Stale Xray payload: {filename}"
                if filename == "xray.exe":
                    parts.append(("Xray", data))
        mihomo_files = []
        if platform == "windows-x64":
            root = ROOT / "apps/ui/src-tauri/resources/mihomo"
            metadata = json.loads((root / "windows-x64/build-manifest.json").read_text(encoding="utf-8-sig"))
            helper = (root / "windows-x64/nimbo-mihomo.exe").read_bytes()
            assert hashlib.sha256(helper).hexdigest() == metadata["sha256"], "Mihomo digest mismatch"
            assert machine(helper, True) == expected_machine, "Wrong Mihomo architecture"
            mihomo_files.append(root / "windows-x64/nimbo-mihomo.exe")
            # Match mihomo_bundle.rs. New builds stage sources and module
            # notices per platform, while the upstream notices stay shared.
            staged = root / platform if isinstance(metadata.get("builderSHA256"), str) else root
            for entry in metadata["sourceFiles"]:
                path = staged / "adapter-source" / entry["path"]
                assert hashlib.sha256(path.read_bytes()).hexdigest() == entry["sha256"]
                mihomo_files.append(path)
            mihomo_files.extend(root / "windows-x64" / name for name in ("build-manifest.json", "go.mod", "go.sum", "pins.json"))
            mihomo_files.extend(root / "notices" / name for name in ("Mihomo-LICENSE", "Mihomo-README.md", "Protobuf-LICENSE", "Protobuf-PATENTS", "protobuf-directive.patch"))
            inventory_path = staged / "notices/source-license-manifest.json"
            assert hashlib.sha256(inventory_path.read_bytes()).hexdigest() == metadata["sourceLicenseManifestSHA256"]
            mihomo_files.append(inventory_path)
            inventory = json.loads(inventory_path.read_text(encoding="utf-8-sig"))
            for module in inventory["modules"]:
                for notice in module["notices"]:
                    prefix, _, relative = notice["path"].partition("/")
                    assert prefix in ("licenses", "notices") and relative
                    path = staged / "notices" / relative
                    assert hashlib.sha256(path.read_bytes()).hexdigest() == notice["sha256"]
                    mihomo_files.append(path)
        elif platform.startswith("linux"):
            root = ROOT / "apps/ui/src-tauri/resources/mihomo" / platform
            metadata = json.loads((root / "build-manifest.json").read_text())
            archive = root / "nimbo-mihomo.zip"
            assert hashlib.sha256(archive.read_bytes()).hexdigest() == metadata["archiveSHA256"]
            with zipfile.ZipFile(archive) as bundle:
                assert bundle.namelist() == ["nimbo-mihomo"]
                helper = bundle.read("nimbo-mihomo")
            assert hashlib.sha256(helper).hexdigest() == metadata["sha256"]
            assert machine(helper, False) == expected_machine
            mihomo_files.append(archive)
            for entry in metadata["sourceFiles"]:
                path = root / "adapter-source" / entry["path"]
                assert hashlib.sha256(path.read_bytes()).hexdigest() == entry["sha256"]
                mihomo_files.append(path)
            mihomo_files.extend(root / name for name in ("build-manifest.json", "go.mod", "go.sum", "pins.json"))
            inventory_path = root / "notices/source-license-manifest.json"
            assert hashlib.sha256(inventory_path.read_bytes()).hexdigest() == metadata["sourceLicenseManifestSHA256"]
            mihomo_files.append(inventory_path)
            for module in json.loads(inventory_path.read_text())["modules"]:
                assert not module["reachedByCLI"] or module["notices"]
                for notice in module["notices"]:
                    path = root / notice["path"]
                    assert hashlib.sha256(path.read_bytes()).hexdigest() == notice["sha256"]
                    mihomo_files.append(path)
        for name in ("nimbo-desktop", "nimbo-svc"):
            parts.append((name, (ROOT / f"target/{target}/release/{name}{suffix}").read_bytes()))
        with installer.open("rb") as stream, mmap.mmap(stream.fileno(), 0, access=mmap.ACCESS_READ) as compiled:
            assert machine(compiled, windows) == expected_machine, "Wrong installer architecture"
            for name, data in parts:
                assert machine(data, windows) == expected_machine, f"Wrong {name} architecture"
                assert compiled.find(data) >= 0, f"Installer is missing the exact {name} payload"
            embedded = zstd_digests(compiled) if mihomo_files else set()
            for path in mihomo_files:
                digest = hashlib.sha256(path.read_bytes()).hexdigest()
                assert digest in embedded, f"Missing Mihomo payload/source/notice: {path.name}"
            if windows:
                for filename in ("geoip.dat", "geosite.dat"):
                    assert compiled.find((ROOT / "target/xray" / target / filename).read_bytes()) >= 0, f"Missing Xray data: {filename}"
            dist_index = ROOT / "apps/ui/dist/index.html"
            if dist_index.is_file():
                assert compiled.find(dist_index.read_bytes()) < 0, "Installer embeds the React apps/ui/dist payload"
        print(f"{platform}: installer contains matching application, helper and AWG 3.1 payloads")


if __name__ == "__main__":
    main()
