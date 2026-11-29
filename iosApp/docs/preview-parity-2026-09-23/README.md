# iOS parity verification

See `shared/docs/preview-parity-2026-09-23/HANDOFF.md` for behavior, font build integration, capture instructions and Apple limitations.

- `verify-source.py`: source/asset audit, run with `python -B iosApp/docs/preview-parity-2026-09-23/verify-source.py`.
- `source-checks.json`: 48/48 passed; grammar/source checks only.
- `existing-tests-comparison.json`: four existing suites compared with the saved starting source. 7 inherited failures and 1 intentional obsolete brand-layout source assertion; no runtime Apple tests.

No iOS render, Swift typecheck, signed application, or simulator/device validation is claimed.

Native-only startup follow-up: see `STARTUP-FOLLOW-UP.md`, `startup-fix.patch`, and `test_startup_diagnosis.py`. This separately authorized change follows the recorded parity audit; shared remains frozen.
