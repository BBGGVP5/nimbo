# Release notes and settings spacing Implementation Plan

> **For agentic workers:** Execute inline. The executing-plans subskill is unavailable. No release publication or binary rebuild requested.

**Goal:** Remove redundant platform titles from in-app changelogs on Android, iOS and desktop, preserving feature headings; align requested Android settings scroll tails to the existing 16.dp subscription/server tail.

**Architecture:** Shared Kotlin ReleaseNotesText handles wrapper headings and iOS platform extraction. Android sanitizes both fetched notes and rendering of already saved notes. Desktop uses the same heading contract in Rust for fetched notes and saved post-update receipts. Keep platform selection and feature subheadings intact.

**Tech Stack:** Kotlin/Compose, Swift KMP bridge, Rust.

- [x] Add regression tests for `# 🤖 Что нового на Android`, Windows/Linux and iOS equivalents, bold titles, ordinary feature headings, bullets and fenced code. Example: input `# Что нового на Android\n## Сеть\n- Исправлено` must produce `## Сеть\n- Исправлено`.
- [x] Implement shared cleaner and integrate Android fetch + MarkdownChangelog, iOS update checker + shared notes display. Missing iOS tagged section must not expose another platform's notes.
- [x] Implement Rust equivalent; sanitize saved post-update receipt notes as well as remote release notes. Update the existing test which intentionally expected the redundant desktop title.
- [x] Introduce `SettingsScrollTail() = Spacer(Modifier.height(16.dp))`; use at the end of General, Appearance, About, Subscriptions and Servers. Replace the previously added About-only 48.dp tail.
- [x] Run Android/shared unit tests and Android compilation; run desktop updater tests and Rust check as feasible. Record iOS compilation limitation if no Apple toolchain is available. No GitHub mutation or stale artifact relabelling.
