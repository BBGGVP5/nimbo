# iOS CI navigation and ping gate Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [x]`) syntax for tracking.

**Goal:** Let the existing macOS GitHub workflow reach the actual iOS compile, with current source-level checks for ping and new iPad navigation.

**Architecture:** Keep the production ping/runtime code untouched. Refresh three obsolete Python assertions to check current raw-result propagation and persistent Auto balancer behavior, then run the iPad source contract before the build script in CI.

**Tech Stack:** Python unittest, GitHub Actions YAML, Swift source contracts, macOS Xcode build script.

---

### Task 1: Establish red CI gate

**Files:** `iosApp/Tests/test_ping_contracts.py`, `iosApp/Nimbo/RootView.swift`, `.github/workflows/build-ios-unsigned.yml`

- [x] Run `python iosApp/Tests/test_ping_contracts.py` and record the three failing obsolete expectations.
- [x] Confirm the current production paths: `measurePings` and `measurePing` push raw values, and `connectFastest` selects a persistent `automaticServer` rather than running a third batch.

### Task 2: Update safety contracts without weakening them

**Files:** `iosApp/Tests/test_ping_contracts.py`

- [x] Require exactly two per-row start/cleanup paths, no global pending row, raw `KotlinInt` bridge values, and zero-valid/unavailable-negative semantics.
- [x] Require `connectFastest` to use `automaticServer` and the least-ping balancer; forbid display scaling in the measurement bridge.
- [x] Run the ping contracts and require all to pass locally before editing workflow.

### Task 3: Gate the new iPad UI on macOS

**Files:** `.github/workflows/build-ios-unsigned.yml`, `iosApp/Tests/test_ipad_navigation_contracts.py`

- [x] Add a step running `python3 -m unittest iosApp.Tests.test_ipad_navigation_contracts` before the IPA build.
- [x] Parse the workflow and run source tests locally; do not claim the cloud workflow or Xcode compile ran without a Mac/repository upload.


Verification: local ping contracts 18/18 pass; iPad contracts 3/3 pass; GitHub workflow YAML parses with 12 steps. Historical full iOS Python suite: 80 run, 12 failures in separate outdated snapshot/feature contracts. Mac/Xcode workflow not executed locally.

