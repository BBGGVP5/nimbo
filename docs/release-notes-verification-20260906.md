# Release note wrappers and settings scroll tails

- Verified live release format through GitHub CLI: platform markers enclose `# 🤖 Что нового на Android` / `# 🖥️ Что нового на Windows и Linux`, followed by meaningful feature subheadings.
- Shared `ReleaseNotesText` strips platform wrapper headings, preserving feature headings, bullets and fenced code. Tagged extraction returns only requested iOS notes; missing iOS section returns empty rather than unrelated Android/desktop notes.
- Android applies this after release sanitization and again at Markdown rendering, covering notes saved before the fix.
- iOS update checker calls the shared parser before truncating the UI preview. Shared UI strips wrappers from displayed notes as well.
- Desktop updater strips matching wrappers from fetched notes and previously saved post-update receipts. Windows and Linux use the same implementation.
- Android General, Appearance, About, Subscriptions and Servers all use `SettingsScrollTail()` (16.dp), alongside the existing 118.dp navigation content inset. About-only 48.dp tail replaced; reference Subscriptions/Servers spacing retained.

## Verification

- Regression tests first reproduced four failures with unchanged note text.
- `:app:compileDebugKotlin :app:testDebugUnitTest :shared:desktopTest`: successful. 355 tests, 0 failures/errors.
- `cargo test -p nimbo-ui --lib updater::tests`: 18 passed, including all three release-note filtering tests.
- No Apple toolchain available locally: Swift integration not compiled on macOS this turn. Shared parsing logic compiled and tested on JVM.
- No APK/IPA/installers rebuilt or published this turn; existing artifact downloads predate these edits.
