#!/usr/bin/env python3
"""Route inventory: every old React route must map to a Rust/egui route.

Reads `apps/ui/src/App.tsx` for `<Route path="...">` entries, maps them to the
routes understood by `Screen::from_route` in `apps/desktop/src/model.rs`, and
fails if an old route is unmapped or a mapped route does not exist.
"""

from __future__ import annotations

import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
APP_TSX = ROOT / "apps" / "ui" / "src" / "App.tsx"
MODEL_RS = ROOT / "apps" / "desktop" / "src" / "model.rs"

# Old route -> Rust route (or composite). `None` means redirect/catch-all.
ROUTE_MAP: dict[str, str | None] = {
    "/": "home",
    "/subscriptions": "profiles",
    "/subscriptions/:url": "servers",
    "/routing": "routing",
    "/routing/modules": "modules",
    "/apps": "applications",
    "/connections": "statistics/connections",
    "/statistics": "statistics",
    "/tunnel-logs": "statistics/logs",
    "/network-check": "settings/network-check",
    "/notifications": "notifications",
    "/sync": "sync",
    "/settings": "settings",
    "/mihomo": "mihomo",
    "*": None,
}


def old_routes() -> list[str]:
    text = APP_TSX.read_text(encoding="utf-8")
    return re.findall(r'<Route\s+path="([^"]+)"', text)


def rust_routes() -> set[str]:
    text = MODEL_RS.read_text(encoding="utf-8")
    start = text.find("pub fn from_route")
    if start < 0:
        raise SystemExit("model.rs: from_route not found")
    end = text.find("\n    }", start)
    arms = text[start:end]
    routes: set[str] = set()
    for alternative in re.findall(r'"([^"]+)"', arms):
        if alternative != "unknown":
            routes.add(alternative)
    return routes


def main() -> int:
    routes = rust_routes()
    missing: list[str] = []
    rows: list[tuple[str, str]] = []
    for route in old_routes():
        if route not in ROUTE_MAP:
            missing.append(f"unmapped old route: {route}")
            continue
        target = ROUTE_MAP[route]
        if target is None:
            rows.append((route, "(redirect)"))
            continue
        base = target.split("/")[0]
        if base not in routes:
            missing.append(f"{route}: Rust route '{base}' missing")
        rows.append((route, target))

    width = max(len(old) for old, _ in rows)
    print(f"{'old route'.ljust(width)}  →  Rust route")
    for old, new in rows:
        print(f"{old.ljust(width)}  →  {new}")

    if missing:
        print("\nFAILED:")
        for entry in missing:
            print(f"  - {entry}")
        return 1
    print(f"\nOK: {len(rows)} old routes mapped, {len(missing)} missing.")
    return 0


if __name__ == "__main__":
    sys.exit(main())
