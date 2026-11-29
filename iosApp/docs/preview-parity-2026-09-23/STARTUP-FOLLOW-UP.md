# Native startup false-positive follow-up

Only production change: `iosApp/Nimbo/VpnController.swift`, function `reportUnexpectedDisconnect`. Shared source and Gradle were not touched or run during the coordinated build.

## Confirmed source sequence

1. An accepted start reaches NE connecting; the attempt policy records startup progress.
2. NE publishes disconnected. The policy requests one asynchronous last-disconnect-error lookup.
3. Previously, `reportUnexpectedDisconnect` immediately published `.failed(IOS_TUNNEL_DROPPED, ...)`, before the lookup. RootView observes every `.failed` and emits an error toast.
4. NE then reaches connected before the error callback. The existing generation/connection/status guards correctly reject that stale callback, but they cannot retract the toast already emitted in step 3.

The patch keeps UI `.connecting` while diagnosis is pending. The existing status poll and original 30-second watchdog continue. Connected status wins; a cancelled/retried attempt rejects stale errors. A callback still belonging to a disconnected/invalid connection publishes the actual error (or the existing unknown-cause failure when error is nil).

## Signature errors

The current code already separates `NimboSigningReport.problem` from disconnect-error presentation: missing provisioning-file inspection is not substituted into `IOS_TUNNEL_DROPPED`. This follow-up cannot establish whether the historical device report came from an earlier build or an actual system error. It fixes the demonstrable premature-toast sequence, not an invented signature diagnosis. `errorPresentation`, `fail`, `prepare`, and `applyDisconnectError` remain unchanged against the immediate native baseline; genuine system/extension/signature errors are retained.

## Verification

`python -B iosApp/docs/preview-parity-2026-09-23/test_startup_diagnosis.py`

- Before patch: 5/6 pass, premature-failure regression fails.
- After patch: 6/6 pass, including unchanged actual error mapping and Swift grammar compared with the immediate baseline.

`python -B -m unittest discover -s iosApp/Tests -p test_vpn_startup_contracts.py`

- After patch: 13/13 pass.

These are deterministic source regressions. No Swift execution, Xcode typecheck, NetworkExtension runtime test, device reproduction, or remote build was performed. The original parity source-check JSON predates this separately authorized native change; its VpnController-unchanged assertion no longer describes the latest source. The new baseline and patch here isolate this follow-up.

## Cancellation/retry/timeout audit during integrated shared build

No further production edit was needed. Additional deterministic source regressions verify that cancellation invalidates the attempt before its first preference await, retry and recovered progress advance the generation, and the 30-second watchdog invalidates the attempt before publishing timeout. Therefore a later response from the old disconnect lookup fails its generation guard before error mapping.

The native startup follow-up suite now passes 9/9 source tests. These checks still do not execute Swift or NetworkExtension. No shared files or parent-owned test migrations were changed. The single-function native production patch remains unchanged.
