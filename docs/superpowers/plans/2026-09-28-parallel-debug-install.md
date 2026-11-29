# Parallel Debug Installation Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [x]`) syntax for tracking.

**Goal:** Allow the arm64 debug APK to install beside the signed release app without changing release identity or data.

**Architecture:** Give only the debug variant an `.debug` application ID suffix. Keep the Kotlin namespace unchanged. Variant resources provide a visibly distinct launcher name and a shortcut target for the debug package; package-sensitive runtime checks use the variant's generated `BuildConfig.APPLICATION_ID`.

**Tech Stack:** Android Gradle Plugin, Kotlin, Android resources and manifest, APK Analyzer/apksigner.

---

### Task 1: Separate package identities

**Files:** `app/build.gradle.kts`, `app/src/main/AndroidManifest.xml`, `app/src/debug/res/values/strings.xml`, `app/src/debug/res/xml/shortcuts.xml`

- [x] Add `applicationIdSuffix = ".debug"` only under the `debug` build type.
- [x] Change literal `Nimbo` launcher/application labels in the main manifest to `@string/app_name`; retain the main `Nimbo` string and override it to `Nimbo Debug` in debug resources.
- [x] Override `shortcuts.xml` in the debug source set so its `android:targetPackage` is `com.danila.nimbo.debug`; keep its target class `com.danila.nimbo.QuickConnectActivity`.

### Task 2: Keep internal package checks variant-aware

**Files:** `app/src/main/java/com/danila/nimbo/utils/CustomAppIconDrawable.kt`, `app/src/main/java/com/danila/nimbo/ui/screens/NimboMiniApp.kt`

- [x] Replace only the hard-coded own-package checks/paths with generated `BuildConfig.APPLICATION_ID`; leave intent action constants and Kotlin class names unchanged.

### Task 3: Verify and deliver

**Files:** `app/build/outputs/apk/debug/Nimbo_v1.3.0-beta.1_arm64_v8a_debug.apk`

- [x] Run `:app:testDebugUnitTest :app:assembleDebug :app:assembleRelease` and confirm release is unaffected.
- [x] Verify debug APK package `com.danila.nimbo.debug`, debug label, signing certificate, arm64 native library and debug shortcut target; verify release package remains `com.danila.nimbo`.
- [x] Copy the arm64 debug APK to `artifacts`, upload it to a phone-accessible link, and do not install on the connected phone.

