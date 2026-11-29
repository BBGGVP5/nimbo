# Copyable Mihomo Connection Report Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Let the user copy a small, secret-free report of the most recent Mihomo connection attempt from the Home page, then deliver an arm64 debug APK through DropMeFiles.

**Architecture:** Record fixed startup phase names, relative times, terminal outcome, and validated error codes in a process-owned diagnostic object. The UI copies only these fixed fields, not raw subscription YAML or application logs. The existing VPN lifecycle and retry behavior remain unchanged.

**Tech Stack:** Kotlin, Android VpnService, Compose, JUnit, Gradle.

---

### Task 1: Diagnostic state and tests

**Files:** Create `app/src/main/java/com/danila/nimbo/vpn/MihomoConnectionReport.kt`; modify `MihomoManager.kt`, `MyVpnService.kt`; create `app/src/test/java/com/danila/nimbo/vpn/MihomoConnectionReportTest.kt`.

- [x] Write tests for phase timing, timeout stability, and omission of private exception text.
- [x] Run tests red.
- [x] Add start/phase/result instrumentation around preflight, network selection, TUN and native start.
- [x] Run tests green.

### Task 2: Copy affordance

**Files:** Modify `app/src/main/java/com/danila/nimbo/ui/screens/NimboMiniApp.kt`.

- [x] Add a visible Home action when a Mihomo profile is selected, available while connecting and after failure.
- [x] Copy a fixed-format report to clipboard and show a confirmation toast.

### Task 3: Verify and deliver

- [x] Run Android unit tests and assemble arm64 debug APK.
- [x] Verify debug application ID, arm64 ABI and signature; do not install on a phone.
- [x] Upload the APK to DropMeFiles, verify download page and link.
