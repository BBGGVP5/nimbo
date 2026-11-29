# Provider subscription data repair

**Goal:** Retain provider balancing routes and descriptions without converting notices or Nimbo Auto into provider routes.

**Architecture:** Keep canonical API/remote rows through notice filtering. Use existing template cache for complete balancing JSON from config arrays, and bind each selectable route to its template. Preserve explicit provider descriptions through JSON-to-link parsing and Gson persistence.

**Tech Stack:** Kotlin, org.json, Gson, JUnit.

- [ ] Add regressions for canonical remote rows versus actual notice links.
- [ ] Preserve balancing array records as cached templates instead of first-member share links; carry route tags into selectable servers.
- [ ] Retain JSON descriptions and verify round-trip serialization.
- [ ] Prevent absent raw config from creating a synthetic successful remote route; retain route identity in selection matching.
- [ ] Review scoped diff against artifacts/android-provider-balancers-2026-09-23/baseline. Parent runs `./gradlew.bat :app:testDebugUnitTest` after source freeze; worker must not run Gradle concurrently.
