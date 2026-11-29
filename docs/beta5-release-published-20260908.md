# Nimbo 1.2.0 Beta 5 — published

- Release: https://github.com/BBGGVP5/nimbo/releases/tag/v1.2.0-beta.5
- Published 2026-09-08, prerelease, not draft. Stable latest remains `v1.1.0`.
- Tag/source commit for desktop: `af0020a1a7b6d151b36774cdadafab0c0f8fdb7d` on `release/1.2.0-beta.5`.
- Desktop build: https://github.com/BBGGVP5/nimbo/actions/runs/34155358326 — Windows and both Linux jobs succeeded; automatic publishing was disabled.
- Android inputs: user-built signed APKs from `app/release/`, modified 2026-09-07 23:19 local time; not rebuilt for publication. Version `1.2.0-beta.5`, versionCode `16`.
- iOS input: existing artifact from run `34147237715`, source `06d7cec12789c5efe296e27f3b612e835da79473`. Display version `1.2.0-beta.5`, numeric version `1.2.0`, build `160`. Requires re-signing. Mobile artifacts were built separately, not from the desktop release tag.

## Uploaded assets

- Windows: custom installers x64, x86, ARM64.
- Linux: DEB/RPM/AppImage for x64 and ARM64; custom installer for x64 only, matching Beta 4's packaging.
- Android: ARM64, ARMv7, universal release APKs.
- iOS: re-signable IPA with PacketTunnel and ControlWidget.
- 14 binaries and 14 per-file SHA-256 checksums, 28 uploaded assets total.

## Verification

- Android signature verification passed for all three APKs. Signing certificate SHA-256 matches Beta 4: `e99f7c5ad9b25798fec22670b8108f2692771d4ca347de40881feb3487cdc06d`.
- APK version/ABI metadata and absence of the debuggable flag checked. Packaged ARM64/ARMv7 AmneziaWG hashes match the Beta 5 core audit.
- APK/IPA ZIP integrity checked. IPA app and both extension executables exist; all report numeric version 1.2.0/build 160. IPA SHA-256 matches the original runner checksum: `774449be29cca0e8a6dac61c3f240009250709c1c6ba3eec9ad5c817d332a33c`.
- Windows PE architectures and file/product versions checked. Linux ELF architectures, DEB/RPM version and architecture metadata checked.
- All local checksum files passed `sha256sum --check` in WSL.
- All 28 uploaded asset names, sizes, upload states and GitHub SHA-256 digests match local files.
- All 14 download links in release notes resolve to uploaded asset names. Platform markers and Android updater versionCode retained.
- Published state and exact tag commit re-read after publication.

## Local records

- Notes: `C:/Users/Danila/AndroidStudioProjects/Nimbo/RELEASE_NOTES_1.2.0_BETA5.md`.
- Staging: `C:/Users/Danila/AndroidStudioProjects/Nimbo/release-upload/1.2.0-beta.5/`.
- API snapshots: `artifacts/desktop/beta5-draft-verified.json`, `artifacts/desktop/beta5-published-verified.json`.
- Linux package/checksum verification: `artifacts/desktop/verify-beta5-packages.sh`.

No physical-device installation, real VPN traffic, Doze, sleep/hibernate or native iOS signing/runtime test is claimed. Existing source workspaces were preserved; the desktop build used a separate fresh checkout. No force push or replacement of older releases was performed.
