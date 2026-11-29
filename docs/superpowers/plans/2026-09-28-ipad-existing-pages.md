# iPad existing pages navigation Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [x]`) syntax for tracking.

**Goal:** Expose all eight existing Compose pages in a native iPad sidebar while retaining the four-tab iPhone bar and its accessibility fallback.

**Architecture:** `RootView.screen` switches only presentation based on `horizontalSizeClass`; the same `selectedTab` binding and existing Compose bridge remain the source of navigation state. A new `NimboWideSidebar` view in `NimboTabBar.swift` uses the existing `NimboTab` cases and colors, not new routes or VPN logic.

**Tech Stack:** SwiftUI iOS 16+, Compose UI bridge, Python source-contract tests. No local Xcode available.

---

### Task 1: Failing navigation contract

**Files:** `iosApp/Tests/test_ipad_navigation_contracts.py`

- [x] Add a Python test requiring `RootView` to select `NimboWideSidebar(selection: $selectedTab)` only for regular horizontal size, with `NimboTabBar` in the compact branch.
- [x] Check the sidebar includes the eight `NimboTab` cases in primary/tool/app groups and labels each item accessibly.
- [x] Run `python -m unittest iosApp/Tests/test_ipad_navigation_contracts.py`; expect failure before implementation.

### Task 2: Native wide navigation

**Files:** `iosApp/Nimbo/RootView.swift`, `iosApp/Nimbo/NimboTabBar.swift`

- [x] Add horizontal size class selection to `RootView.screen`; pass `selectedTab` into newly created Compose controller so resize restores the selected screen.
- [x] Implement a scrollable 248-point sidebar with all existing pages, selected state, grouped headings, and at least 48-point button height.
- [x] Keep the iPhone `NimboTabBar` and the existing `onChange(of: selectedTab)` bridge unchanged.

### Task 3: Verification

- [x] Run the new navigation test and existing iOS Python source-contract tests.
- [x] State clearly that source tests do not replace an iOS compile or device test; do not change VPN settings or connect a device.


Verification: new iPad contracts 2/2 pass; Swift tree-sitter syntax errors 0; full legacy Python suite 79 run, 15 failures in existing snapshot/older feature contracts. No Xcode build available.

