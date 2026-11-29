# Ping timeout input Implementation Plan

> **For agentic workers:** Execute inline in the already-authorized main workstream; Android diagnostics worker owns network/service code separately.

**Goal:** Enter timeout as integer seconds (3 s), while measured latency remains milliseconds.

**Architecture:** Keep existing persisted seconds and 1..10 range. One reusable Android control for both existing settings screens opens a themed numeric editor; cancellation/invalid input never writes preferences. No shared/iOS or transport changes are needed for this Android display bug.

**Tech Stack:** Kotlin, Compose Material3, JUnit4.

## Steps
- [ ] Add `app/src/test/java/com/danila/nimbo/ui/components/PingTimeoutInputTest.kt`: assert `parsePingTimeoutSeconds("3") == 3`, bounds 1/10 accepted; empty/0/11/3000/negative/decimal/overflow rejected.
- [ ] Run `./gradlew.bat :app:testDebugUnitTest --tests '*PingTimeoutInputTest'`; expect unresolved parser first.
- [ ] Add pure `PingTimeoutInput.kt`: trim, accept ASCII digits only, `toIntOrNull()?.takeIf { it in 1..10 }`; do not silently clamp drafts.
- [ ] Add `PingTimeoutControl.kt`: labeled seconds value and edit affordance, accessible +/- buttons, remembered dialog draft, numeric keyboard/Done, disabled Save for invalid drafts, localized seconds/error text, existing theme colors.
- [ ] Replace timeout rows in `PingSettingsScreen.kt` and `NimboMiniApp.kt`; use stacked layout in mini settings to avoid squeezing the label on narrow screens. Label timeout in seconds and explain measured ping remains ms.
- [ ] Add compiled instrumentation coverage for save/cancel/invalid entry; run unit tests and debug/release/instrumentation compilation. Device execution requires a connected Android device and must not be claimed on this host.
- [ ] Review timing-worker patch independently, integrate allowlisted frozen files only. Update artifact gate to reject previous APKs. Keep release on hold pending device LTE diagnosis.

Representative assertions:
```kotlin
assertEquals(3, parsePingTimeoutSeconds("3"))
assertEquals(10, parsePingTimeoutSeconds("10"))
listOf("", "0", "11", "3000", "-1", "1.5", "999999999999").forEach {
    assertNull(parsePingTimeoutSeconds(it))
}
```
