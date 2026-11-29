# Beta 5 Release Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Publish Nimbo 1.2.0 Beta 5 in the style of Beta 4 with verified Android APKs and freshly built Windows/Linux packages.

**Architecture:** Use a fresh checkout of the current GitHub main branch, preserving all existing working directories. Compare and synchronize the desktop source snapshot, build with the existing GitHub Actions workflow without automatic publication, then assemble and verify a draft release before publishing it as a prerelease.

**Tech Stack:** Git/GitHub CLI, GitHub Actions, Rust/Tauri, Node.js, Android build-tools, PowerShell.

---

### Task 1: Identify sources and verify inputs

- [ ] Inspect `gh release view v1.2.0-beta.4 -R BBGGVP5/nimbo --json body,assets`.
- [ ] Compare `C:/Users/Danila/Desktop/nimbo-app-main/` against the fresh checkout `C:/Users/Danila/AndroidStudioProjects/Nimbo/.codex-tmp/beta5-release/`; synchronize only release source files, not caches, credentials or build outputs.
- [ ] Verify version 1.2.0-beta.5/build 16 and signatures of the three APKs in `C:/Users/Danila/AndroidStudioProjects/Nimbo/app/release/`.
- [ ] Inspect the successful Beta 5 iOS artifact already built, without rebuilding iOS or advertising unverified functionality.

### Task 2: Build desktop artifacts

- [ ] Review the staged source diff and version agreement in UI/installer Cargo, npm and Tauri manifests.
- [ ] Commit release source changes to a dedicated branch; push only that branch.
- [ ] Dispatch `gh workflow run release.yml -R BBGGVP5/nimbo --ref release/1.2.0-beta.5 -f tag=v1.2.0-beta.5 -f publish=false`.
- [ ] Require success for Windows x64/x86/ARM64 and Linux x64/ARM64; download artifacts from that exact commit.

### Task 3: Release notes and publication

- [ ] Write `RELEASE_NOTES_1.2.0_BETA5.md` in the release checkout using the Beta 4 banner, platform sections and updater markers. Describe only changes supported by source diffs and the supplied Android artifact.
- [ ] Stage all verified artifacts and per-file SHA-256 checksums in `C:/Users/Danila/AndroidStudioProjects/Nimbo/release-upload/1.2.0-beta.5/`.
- [ ] Create a draft prerelease for the exact successful source commit, upload the complete asset set, then verify filenames, sizes, SHA-256 digests and release links.
- [ ] Publish as a prerelease with `--latest=false`, keeping stable 1.1.0 as the latest stable release.
- [ ] Re-read the release metadata and report the final release URL and any runtime-testing limitations.
