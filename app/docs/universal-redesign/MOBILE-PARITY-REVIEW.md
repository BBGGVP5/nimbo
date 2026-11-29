# Mobile reference parity review — native Android

## Evidence boundary

Reference inspected: `C:/Users/Danila/AndroidStudioProjects/Nimbo/artifacts/design-preview/universal-v2/android-preview.png`, plus its `style.css`, `app.js` and `COMPOSITION-PLAN.md`. The mobile hero is deliberately unchanged by that plan's desktop-only composition correction.

`C:/Users/Danila/AndroidStudioProjects/Nimbo/shared/build/reports/ui-1.3.0-redesign/390-native-connected.png` was inspected as the main agent's **shared Compose render**, not an Android-device screenshot. It is not native Android runtime evidence.

No Android device is connected. No signed/installable test APK was produced under the no-signing instruction. This review compares the approved image/CSS with native production source; it does **not** assert pixel parity or substitute a shared screenshot for a native render.

## Concrete deviations found and corrected in source

| Element | Previous native source deviation | Current source correction |
| --- | --- | --- |
| Header | Cloud before wordmark; only an unframed add action | 28sp semibold wordmark; separate round theme/add actions; theme uses the real saved-mode setter |
| Hero hierarchy | Missing status-dot eyebrow and compressed vertical hierarchy | Unboxed centered eyebrow/dot, 25sp semibold title, secondary subtitle; no desktop two-column/card composition |
| Connection control | 76dp round button | 118dp button within 132dp hairline outer ring (latest explicit requirement), with cloud only in actual Connected; connecting stays power/progress/cancellable |
| Instruction | Separate action label plus repeated connection/elapsed text | One real elapsed + action instruction under the button; recovery state stays visible; compact saved preference remains supported |
| Selected server | Generic unbadged globe plus colored ping capsule | Neutral 32dp badge, plain divider row, real title/protocol, quiet unfilled ping and separate server-list chevron; saved ping display modes retained |
| Subscription | Full-width equal tools and vertically stacked plain metadata | Actual provider logo or name-derived initials; metadata icons in wrapping row; quota line only with a positive reported total; intrinsic labelled Ping/Refresh tools; update/error line; independent info and expansion |
| Monitoring flow | Extra collapsible MONITOR panel; extra separate total tiles | Speed then memory directly after subscriptions; actual session totals retained as speed-card footer, not extra tiles |
| Speed chart | Fixed 126dp card, small inline values, colored legacy traces | Large 30sp values above a dedicated 96dp graph; monochrome solid/dashed traces, grid, observed-sample time labels, separate real totals footer |
| Memory chart | Fixed 96dp entire card, 48dp plot, small single value | Large measured usage + observed-window peak, separate 96dp plot and axis; no invented stable-health or kernel-only claim |
| Empty histories | Area construction could turn too few points into a shape | Both graph canvases require at least two measured samples to draw traces/areas; no preview curve or padded history is used |

## Intentional differences and remaining visual scope

- The cloud replaces the screenshot's power icon only while Connected, as separately requested by the user. The button still disconnects.
- Actual names, timestamps, durations, quotas, units and graphs come from application state. Preview example servers/numbers/timers are not ported. An unknown country is not invented; the selected-server badge uses a globe instead of hardcoded NL.
- Android retains Apps as the third real native destination instead of routing it to a fabricated Activity screen. Four-tab hierarchy and floating measured safe-area treatment remain.
- Material/native typography and platform glyphs are retained; the web preview's Manrope/Golos font files were not imported. Exact font rasterization, vertical positions, text scale/320dp/landscape behavior and device insets still need native screenshots.
- 48dp native actions preserve accessible hit targets rather than reproducing smaller visual-only web controls. Long metadata/actions wrap. Native plot height is 96dp so it remains a genuine graph region rather than the old inline widget.
- Legacy retained HomeScreen/NavGraph, widget editor, and every nested advanced dialog are not claimed visually equivalent merely because shared primitives changed. See REPORT.md screen inventory and remaining device QA.
- New compiled instrumentation contracts check 132/118 control dimensions, cloud/state callbacks, independent subscription actions, sync disabled behavior, phrase removal, and dedicated graph regions/actual passed memory values. They remain unexecuted without a device.

Status: corrected native build PASS in 4m18s; 448 JVM tests, unsigned debug/release and eight instrumentation contracts compiled. Evidence: `gradle-mobile-parity.log`. Gradle FREE. Build success alone is not visual approval; device rendering remains unverified.
