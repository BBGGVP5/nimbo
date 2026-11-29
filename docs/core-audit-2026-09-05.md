# Core audit — 1.2.0 Beta 5

Checked official GitHub release/tag APIs on 2026-09-05. No binaries or releases published.

| Runtime | Platforms used here | Result |
| --- | --- | --- |
| libXray | Android, iOS | Latest v26.7.28; existing Android AAR and iOS download/hash pin retained. |
| Xray | Desktop Windows/Linux | v26.7.28 confirmed by Windows executable. It is the newest published prerelease; `/latest` points to older v26.3.27, so no downgrade. |
| NaiveProxy | Android, desktop Windows/Linux | Latest v150.0.7871.63-1; Android hashes match bundled metadata; Windows executable reports 150.0.7871.63. |
| AmneziaWG | Android ARM64/ARMv7 | Updated v3.0.20260805 → v3.1.20260828. Both native libraries rebuilt; module checksums, embedded version and all six JNI exports checked. Device connection test still required. |
| sing-box | Not linked in current build manifests | Latest v1.14.0 checked; not added as an unused dependency. `app/libs/libbox_unpacked` is not an active dependency. |

Sources: [libXray](https://github.com/XTLS/libXray/releases/tag/v26.7.28),
[Xray](https://github.com/XTLS/Xray-core/releases/tag/v26.7.28),
[NaiveProxy](https://github.com/klzgrad/naiveproxy/releases/tag/v150.0.7871.63-1),
[AmneziaWG](https://github.com/amnezia-vpn/amneziawg-go/releases/tag/v3.1.20260828).

New Android library SHA-256:

- ARM64: `2c40cd7d22ae92278c5fe3ae45b8e847d9fc0f845b547d41f7fc5a4a11f79d84`
- ARMv7: `71b710333cc88fd3e75eb631490db1878190a6244736ac8b055a8b1643cd5f54`

AGP strips additional ELF sections during packaging. The APK entries match its
stripped outputs (and still report v3.1.20260828), rather than the input hashes:

- Packaged ARM64: `e51bab3016f3f94738e6d3805a01d1a81ed6e7240c068fe66ca69669ca3c7a6a`
- Packaged ARMv7: `dcdb61c1b42d706336a3436b0204a5ef38eba1dae75d7d3dbdb604f4f9336fc3`

Original mobile sources/native libraries are preserved in
`C:/Users/Danila/AndroidStudioProjects/Nimbo-backups/beta5-polish-20260905/mobile-source.zip`.
Rebuild instructions and upstream provenance: `tools/native/awg/README.md`.
