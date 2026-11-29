# Stable release Telegram post plan

**Goal:** Publish one rich Nimbo 1.2.0 announcement in the existing forum topic 6135, matching the saved Beta 5 publication.

**Architecture:** Reuse the established bot configuration without copying credentials. Validate the public stable release and all download targets before a single sendRichMessage call. Persist an attempt marker before sending and the returned receipt afterwards; never automatically retry uncertain delivery.

**Tech Stack:** Python, requests, existing Telegram publisher, GitHub CLI.

- [x] Inspect the previous rich post receipt and stable release notes.
- [x] Write and validate a concise rich post with platform download links.
- [x] Verify destination and publish once; check returned chat, topic, rich blocks and message ID.
- [x] Return the published post link.

Published and verified: https://t.me/c/2561763286/6135/15788
