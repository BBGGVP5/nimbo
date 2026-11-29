# Profiles and Update Polish Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Make the profiles screen reliably actionable and visually legible, while ensuring the update-complete celebration appears exactly once.

**Architecture:** Keep profile ordering in the existing persistent profile repository and expose explicit move actions from the existing profile overflow menu. Reuse the application’s opaque surface tokens for both profile menus and add-profile content. Keep completion animation state scoped to a single update identity so recomposition cannot reopen it.

**Tech Stack:** Kotlin, Jetpack Compose, Android SharedPreferences/profile persistence, Gradle unit tests.

---

### Task 1: Map profile actions and persistent ordering

**Files:**
- Modify: `app/src/main/java/com/danila/nimbo/ui/screens/ProfilesScreen.kt`
- Modify: profile repository/model file discovered from the profile move call sites

- [x] **Step 1: Locate the profile list source and all existing reorder callbacks**

Run: `rg -n "move.*Profile|reorder|profiles" app/src/main/java/com/danila/nimbo`

Expected: the list renderer and persistence path are identified before adding controls.

- [x] **Step 2: Add explicit move-up and move-down actions**

Expose enabled state from the profile index, call the existing reorder operation, persist the new list order, and dismiss the overflow menu after a successful action.

- [x] **Step 3: Verify order is preserved after reloading profiles**

Run: `./gradlew.bat :app:testDebugUnitTest`

Expected: PASS.

### Task 2: Strengthen transient profile surfaces

**Files:**
- Modify: `app/src/main/java/com/danila/nimbo/ui/screens/ProfilesScreen.kt`

- [x] **Step 1: Identify the profile overflow popup and add-profile dialog containers**

Run: `rg -n "DropdownMenu|Popup|Dialog|Add.*Profile|Добавить профиль" app/src/main/java/com/danila/nimbo/ui/screens/ProfilesScreen.kt`

- [x] **Step 2: Use opaque elevated surfaces for menus and modal content**

Set an explicit surface color derived from `LocalNebulaColors` with a high alpha, preserve the glass border, and add elevation so text and actions remain legible over profile cards.

- [x] **Step 3: Build the affected Compose target**

Run: `./gradlew.bat :app:compileDebugKotlin`

Expected: PASS.

### Task 3: Correct the animated-lines composition

**Files:**
- Modify: `app/src/main/java/com/danila/nimbo/ui/components/UpdateCelebrationScreen.kt` or the update-completion composable discovered from call sites

- Modify: supporting background composable only if it is shared by the completion screen

- [x] **Step 1: Locate the completion screen and its line renderer**

Run: `rg -n "Nimbo обновлён|Обновление завершено|line|ribbon" app/src/main/java/com/danila/nimbo`

- [x] **Step 2: Replace full-screen corner-to-corner strokes with sparse diagonal segments**

Render independently positioned, rounded segments with subdued moving highlights; keep their paths within the screen, below the content layer, and free of forced background recoloring.

- [x] **Step 3: Build Kotlin sources**

Run: `./gradlew.bat :app:compileDebugKotlin`

Expected: PASS.

### Task 4: Prevent repeated completion screen presentation

**Files:**
- Modify: update state coordinator and completion composable discovered from call sites

- Test: existing update unit-test package if present

- [x] **Step 1: Find all state changes that request the completion screen**

Run: `rg -n "UpdateCelebration|update.*complete|show.*Update" app/src/main/java/com/danila/nimbo`

- [x] **Step 2: Gate completion by a stable update event identity**

Store the last handled update id/version+artifact fingerprint before launching the animation; clear only the visual state after dismissal, never the handled identity.

- [x] **Step 3: Verify only one presentation occurs for one update event**

Run: `./gradlew.bat :app:testDebugUnitTest`

Expected: PASS.

### Task 5: Full verification

**Files:**
- Verify: Android app module

- [x] **Step 1: Run compile and unit tests together**

Run: `./gradlew.bat :app:compileDebugKotlin :app:testDebugUnitTest`

Expected: `BUILD SUCCESSFUL`.

- [x] **Step 2: Review final changes for opacity and state regressions**

Run: `rg -n "DropdownMenu|Dialog|show.*Update|move.*Profile" app/src/main/java/com/danila/nimbo`

Expected: profile menus use opaque surface tokens, move actions are wired, and update completion has a one-event guard.
