# Unified Subscription Dialogs Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Align the subscription import field vertically, replace subscription-settings text actions with accessible icon actions, and give all reusable Android dialogs the same modern visual language.

**Architecture:** Keep subscription-specific state and actions in `NimboMiniApp.kt`, but extract their compact icon treatment into one local reusable composable. Restyle `NebulaMorphicDialog` as the shared opaque dialog shell so every screen already using it inherits the same header, surface, spacing, close affordance, and action layout without duplicating code.

**Tech Stack:** Kotlin, Jetpack Compose Material 3, existing Nimbo theme tokens and Gradle unit/compile tasks.

---

### Task 1: Vertically centered import field

**Files:**
- Modify: `app/src/main/java/com/danila/nimbo/ui/screens/NimboMiniApp.kt:11290-11340`

- [ ] **Step 1: Make the field a fixed-height single-line editor**

Use a `64.dp` height and `singleLine = true` on the existing `OutlinedTextField`. This keeps the leading link icon, placeholder, cursor, and pasted configuration text vertically centered while long content scrolls horizontally.

- [ ] **Step 2: Compile the Android UI**

Run: `./gradlew :app:compileDebugKotlin --no-daemon`

Expected: `BUILD SUCCESSFUL`.

### Task 2: Compact subscription-settings actions

**Files:**
- Modify: `app/src/main/java/com/danila/nimbo/ui/screens/NimboMiniApp.kt:16580-17160`

- [ ] **Step 1: Add one reusable icon action**

Create a `DialogIconActionButton(icon, contentDescription, containerColor, contentColor, borderColor, onClick)` composable built from a `52.dp` Material `Surface`. The icon's content description remains available to TalkBack even though visible labels are removed.

- [ ] **Step 2: Replace all three footer actions**

Keep Delete on the left, insert a weighted spacer, and place Cancel and Save on the right. Use Delete, Close, and Check icons respectively. Move save-side effects into a single lambda so behavior remains identical.

- [ ] **Step 3: Compile the Android UI**

Run: `./gradlew :app:compileDebugKotlin --no-daemon`

Expected: `BUILD SUCCESSFUL`.

### Task 3: Shared modern dialog shell

**Files:**
- Modify: `app/src/main/java/com/danila/nimbo/ui/components/NebulaMorphicDialog.kt:45-230`

- [ ] **Step 1: Replace the old translucent centered card**

Use the same `windowsMenuFill`, `windowsSoftFill`, `windowsControlFill`, `windowsBorder`, `30.dp` outer radius, compact left header icon, ellipsized title/description, and circular close action already used by subscription import/settings.

- [ ] **Step 2: Keep content and actions compatible**

Retain the public function signature. Keep arbitrary dialog content scrollable and preserve optional confirm/cancel actions, but use the updated Nimbo surface, spacing, 52.dp controls, and fixed footer divider. This updates backup, device, routing, logs, profile, notification, network preset, and icon dialogs through the existing shared component.

- [ ] **Step 3: Run compile and unit tests**

Run: `./gradlew :app:compileDebugKotlin :app:testDebugUnitTest --no-daemon`

Expected: `BUILD SUCCESSFUL` with no new compile or test failures.

### Task 4: Local rename and confirmation dialogs

**Files:**
- Modify: `app/src/main/java/com/danila/nimbo/ui/screens/NimboMiniApp.kt:16260-16365`

- [ ] **Step 1: Route local dialogs through the shared shell**

Use `NebulaMorphicDialog` for server rename and destructive confirmation, supplying Edit/Delete header icons and the existing localized text/actions. Preserve all callbacks and field state.

- [ ] **Step 2: Perform final verification**

Run: `./gradlew :app:compileDebugKotlin :app:testDebugUnitTest --no-daemon`

Expected: `BUILD SUCCESSFUL`.
