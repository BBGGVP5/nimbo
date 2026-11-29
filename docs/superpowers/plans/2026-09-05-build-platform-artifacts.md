# Platform artifacts Implementation Plan

> **For agentic workers:** Execute inline; the executing-plans subskill is unavailable. No delegation or release publication.

**Goal:** Deliver current Beta 5 IPA and complete Windows/Linux packages through existing GitHub Actions.

**Architecture:** Use the existing clean tracked build checkout at `.codex-tmp/ios-build-repo`, synchronize only reviewed source paths, commit to its existing build branch, and run artifact-only workflows. Do not push tags or change main.

**Tech Stack:** GitHub CLI, Xcode/Kotlin Native, Rust/Tauri, custom installers.

- [x] Compare tracked build sources with mobile and desktop working sources; preserve CI-only remote changes and ignore caches, local.properties, credentials and build output.
- [x] Synchronize source-only changes and inspect `git diff --stat` and `git diff --check`; enable the requested Control Center target in the iOS build.
- [x] Commit and push `codex/ios-unsigned-build`; observe automatically triggered iOS workflow.
- [x] Run `gh workflow run release.yml -R BBGGVP5/nimbo --ref codex/ios-unsigned-build -f tag=v1.2.0-beta.5 -f publish=false` only after verifying its publish job is gated.
- [x] Follow each run to completion. Read failed job logs and fix scoped build failures; do not report queued jobs as built packages.
- [x] Download artifacts into new run-specific folders below `artifacts`; verify hashes and IPA bundle contents, list all produced Windows/Linux architectures and package types.
- [x] Remove the temporary remote IPA artifact after verified local download, as specified by the existing IPA handoff policy. Do not remove source commits or other users' artifacts.
- [x] Deliver local file links. Distinguish successful builds from physical-device tests.
