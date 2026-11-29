# Automatic Subscription Parser Migration Plan

**Goal:** Existing subscriptions must be repaired automatically after parser fixes, without forcing the user to remove and add them again on Android, Windows, or Linux.

**Architecture:** Both clients keep an explicit parser revision on every persisted subscription. When the bundled parser revision increases, the app silently rebuilds only outdated subscriptions through the current parser, preserves user-owned fields and ordering, and updates each revision only after that subscription succeeds. A migration is deferred while VPN is connected and failed records remain pending, so they can retry safely later. Per-subscription state also handles an old record arriving later through import or cross-device sync.

**Tech Stack:** Kotlin, coroutines, Android DataStore/SharedPreferences-backed preferences, Rust/Tauri, React/TypeScript.

---

## Task 1: Android migration state and policy

**Files:**
- Modify: `app/src/main/java/com/danila/nimbo/ui/screens/ProfilesScreen.kt`
- Create: `app/src/main/java/com/danila/nimbo/subscription/SubscriptionParserMigration.kt`
- Create: `app/src/test/java/com/danila/nimbo/subscription/SubscriptionParserMigrationTest.kt`

Add a backward-compatible parser-revision field to every profile. Add a small pure policy that selects outdated profiles and exposes the current parser revision. Unit-test first-install, already-migrated, pending, and mixed-profile cases.

## Task 2: Android silent rebuild

**Files:**
- Modify: `app/src/main/java/com/danila/nimbo/MainViewModel.kt`

After profiles are loaded, run a single guarded migration. Reuse the normal subscription fetch and parsing path in silent mode, preserve custom display names and local profile preferences, retain list order, and collect an explicit success result per profile. Do not run while VPN is connected. Record the new revision only when all profiles were rebuilt; otherwise leave it pending for a later launch/disconnect.

## Task 3: Desktop persisted revision and backend migration

**Files:**
- Modify: `C:/Users/Danila/Desktop/nimbo-app-main/apps/ui/src-tauri/src/state.rs`
- Modify: `C:/Users/Danila/Desktop/nimbo-app-main/apps/ui/src-tauri/src/commands.rs`
- Modify: `C:/Users/Danila/Desktop/nimbo-app-main/apps/ui/src-tauri/src/lib.rs`

Persist a parser revision on each desktop subscription with backward-compatible serde defaults. Extract the existing refresh implementation into a reusable helper and add a migration command that refreshes outdated subscriptions sequentially, preserves names/settings/order, defers while connected, and marks only successful records. Add Rust tests for old-state deserialization and revision decisions.

## Task 4: Desktop startup integration

**Files:**
- Modify: `C:/Users/Danila/Desktop/nimbo-app-main/apps/ui/src/lib/api.ts`
- Modify: `C:/Users/Danila/Desktop/nimbo-app-main/apps/ui/src/App.tsx`

Expose the migration result to TypeScript and invoke it once after initial hydration. Rehydrate only if subscriptions changed. Keep it independent of the user's scheduled auto-update toggle because this is a data-format repair, not a periodic refresh.

## Task 5: Verification

Run Android Kotlin compilation and unit tests. Run Rust formatting/tests and the Desktop TypeScript production build. Confirm an old persisted state is accepted, user fields remain intact, failed/offline migrations remain pending, and no notification is emitted.
