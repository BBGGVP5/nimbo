# Desktop navigation for existing pages Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [x]`) syntax for tracking.

**Goal:** Make every existing shared screen directly reachable from the wide-window sidebar without changing mobile navigation.

**Architecture:** Keep `NimboScreen.inTabBar` for phones and iOS, but render all eight `NimboScreen` values in named desktop sidebar sections. Use the same screen state and route content already used by `NimboAppShell` so there is no duplicated screen implementation.

**Tech Stack:** Kotlin Multiplatform Compose, desktop JVM interaction/render tests.

---

### Task 1: Navigation regression tests

**Files:** `shared/src/desktopTest/kotlin/com/danila/nimbo/shared/ui/NimboRedesignInteractionTest.kt`, `shared/src/desktopTest/kotlin/com/danila/nimbo/shared/ui/NimboPreviewParityTest.kt`

- [x] Add a wide-screen test requiring semantic navigation entries for Home, Profiles, Activity, Routing, Modules, Routing Profiles, Notifications, and Settings, and click through the four currently missing pages. Confirm it fails first.
- [x] Extend the existing wide screenshot fixture with the finished sidebar.

### Task 2: Full desktop sidebar

**Files:** `shared/src/commonMain/kotlin/com/danila/nimbo/shared/ui/NimboAppShell.kt`

- [x] Group primary pages and tools with small headings and dividers, and move Settings to an application section.
- [x] Use `verticalScroll` for short desktop windows, retain 48dp touch/keyboard targets, selected state semantics, and existing `NimboScreen.iconName` icons.
- [x] Keep `NimboBottomNavigation` filtered to `inTabBar` so phone/iOS navigation does not gain extra tabs.

### Task 3: Verification

- [x] Run all `:shared:desktopTest` tests, inspect the 1280×800 screenshot, and re-run `:app:assembleRelease` if shared code changed.

### Scope

- These are existing shared screens. A distributable desktop app, VPN engine, and OS integrations remain separate work; do not present the preview as a working VPN client.

