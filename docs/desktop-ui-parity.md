# Desktop UI parity: Rust shell vs shipped Tauri UI

Reference captures of the 1.3.0 Tauri window live in
`artifacts/desktop-design-reference/` (`old-dark-*.png`, 2488×1639 = 2× logical
1244×820). The egui shell is snapshotted at the same logical size, so a new
capture can be compared with the reference without rescaling.

## Shell

| Element | Match |
|---|---|
| Title bar | custom 44 px strip, `Nimbo` wordmark, window controls painted in-app |
| Window chrome | `decorations(false)`; drag area is the title bar |
| Sidebar | 225 px, grouped nav with dividers before Routing and Sync |
| Nav sections | Home, Profiles, Statistics, Routing, Modules, Applications, Notifications, Sync, Settings |
| Nested pages | Servers (from Profiles), About (from Settings / avatar) |
| Workspace bar | breadcrumb `Nimbo / <section>` plus global actions above the page |
| Page header | 26 px display title, secondary subtitle, right-aligned actions |
| Background | vertical gradient; seasonal gradient in New Year mode |
| Cards | `#181a25` surface, 1 px `rgba(255,255,255,.06)` border, 18 px radius |

All pages scroll inside `screens::scroll_page`; the shell frame itself does not
scroll, so the title bar, sidebar and workspace bar stay fixed.

## Section parity

| Section | State | Notes |
|---|---|---|
| Home | parity | dotted world map, connection card, server picker, traffic cards, subscriptions strip, seasonal hint |
| Profiles | parity | subscription cards with server preview, activate / refresh / delete, home visibility toggle |
| Servers | parity | search, protocol filter, ping-all, sort, flags, per-row connect |
| Statistics | parity | traffic / connections tabs, session and all-time cards, route split, tunnel log table |
| Routing | parity | ad-block card, profile cards with rule chips, activate / delete, module link |
| Modules | parity | list / empty state, inline editor (name + rule text), save / cancel / delete |
| Applications | parity | rule table, per-app proxy switch, "Из файла" import, name/default sort chip |
| Notifications | parity | filter chips, unread markers, grouped history, clear action |
| Sync | parity | pairing code, device cards, auto-sync switch, remove device |
| Settings | parity | hub with search, Simple/Advanced switch and grouped tiles; detail pages for Connection, Backup, Network check, Appearance, General, Updates |
| Network check | parity | grouped service/telemetry/DNS checks, proxy badge, retry |
| Mihomo profiles | parity | full-YAML import from file/URL, connect, remove, TUN prepare |
| Updates | parity | GitHub release check by channel, digest-verified download, opens the installer |
| About | parity | version/build/hostname/device id, user agent, project news list with source badge |

Settings hub layout uses a 2×2 tile grid per group so `Диагностика` and
`Приложение` align across columns. Segmented controls fill the selected pill
with the text colour and pick the ink with `Palette::on`, matching the shipped
white pill instead of an accent-blue pill.

## New Year layer

Seasonal mode is driven by the same `themes/new-year.json` tokens as the mobile
apps: gradient `#0A1029 → #141C42 → #060A1C`, gold accent `#F4CE7A`, ice
`#9FE9FF`, snow `#E8F2FF`.

- window background uses the three-stop gradient;
- deterministic snow is painted over the content area;
- a garland strip is painted under the title bar;
- card and control roles come from the `dark` block of the token file.

Snow and garland positions are derived from an index and a fixed snapshot time,
so `desktop_shell_home_new_year` is stable across runs.

## Remaining deltas

- Profiles cards have no collapse control; the reference can fold a
  subscription to its header. Header padding and the right-side action group
  are close but not pixel-identical.
- Routing exposes activation and deletion of existing profiles; there is no
  "new profile" draft model yet (the `+` opens a new module, as in the shipped
  toolbar).
- Update install is handed to the OS after the digest check; the Tauri shell's
  in-app progress bar and rollback flow move in Phase 10.

## Checking

```powershell
$env:UPDATE_SNAPSHOTS='1'; cargo test -p nimbo-desktop
cargo test -p nimbo-desktop
```

Snapshots land in `apps/desktop/tests/snapshots/`: 23 content captures at
1180×760 and 10 `desktop_shell_*` captures at 1244×820.
