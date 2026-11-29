#!/usr/bin/env python3
"""Owns the bundled "project news" fallback used when a device is offline.

`news/news-fallback.json` is the source of truth. It is a trimmed copy of the
GitHub Releases response (same shape the live API returns), so the shared
parser handles it exactly like a network payload - there is no second parser
and no second format to drift.

Commands:
  python tools/news/sync-news-fallback.py --refresh   # fetch API, rewrite canonical, sync
  python tools/news/sync-news-fallback.py             # copy canonical to every platform
  python tools/news/sync-news-fallback.py --check     # fail if a copy drifted
"""

from __future__ import annotations

import argparse
import json
import re
import sys
import urllib.request
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
CANONICAL = ROOT / "news" / "news-fallback.json"

# Every bundled copy. Android raw resources need lowercase snake_case; the
# others keep the canonical name.
TARGETS = (
    ROOT / "app" / "src" / "main" / "res" / "raw" / "news_fallback.json",
    ROOT / "iosApp" / "Resources" / "news-fallback.json",
    ROOT / "apps" / "ui" / "src" / "data" / "news-fallback.json",
)

API_URL = "https://api.github.com/repos/BBGGVP5/nimbo/releases?per_page=10"
USER_AGENT = "Nimbo-news-fallback/1.0"
VERSION_TAG = re.compile(r"^[vV]?\d+\.\d+(?:\.\d+)?(?:[-+][0-9A-Za-z.\-]+)?$")
RELEASE_URL = re.compile(r"^https://github\.com/BBGGVP5/nimbo(?:/.*)?$", re.IGNORECASE)
MAX_ITEMS = 10
BODY_LIMIT = 2000


def trim_release(raw: dict) -> dict | None:
    tag = str(raw.get("tag_name") or "").strip()
    url = str(raw.get("html_url") or "").strip()
    if raw.get("draft") is True:
        return None
    if not VERSION_TAG.match(tag) or not RELEASE_URL.match(url):
        return None
    return {
        "id": raw.get("id"),
        "tag_name": tag,
        "name": str(raw.get("name") or tag),
        "body": str(raw.get("body") or "")[:BODY_LIMIT],
        "published_at": str(raw.get("published_at") or ""),
        "html_url": url,
        "draft": False,
        "prerelease": raw.get("prerelease") is True,
    }


def trim_all(payload) -> list[dict]:
    if not isinstance(payload, list):
        raise SystemExit("release payload is not a JSON array")
    items = [item for item in (trim_release(raw) for raw in payload if isinstance(raw, dict)) if item]
    items.sort(key=lambda item: item["published_at"], reverse=True)
    return items[:MAX_ITEMS]


def fetch_releases() -> list[dict]:
    request = urllib.request.Request(
        API_URL,
        headers={"Accept": "application/vnd.github+json", "User-Agent": USER_AGENT},
    )
    with urllib.request.urlopen(request, timeout=30) as response:  # noqa: S310 - fixed https URL
        if response.status != 200:
            raise SystemExit(f"GitHub API returned HTTP {response.status}")
        return trim_all(json.loads(response.read().decode("utf-8")))


def write_json(path: Path, payload) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    text = json.dumps(payload, ensure_ascii=False, indent=2) + "\n"
    path.write_text(text, encoding="utf-8", newline="\n")


def sync(check: bool) -> int:
    if not CANONICAL.exists():
        print(f"missing canonical fallback: {CANONICAL}", file=sys.stderr)
        return 1
    expected = CANONICAL.read_bytes()
    failures = 0
    for target in TARGETS:
        relative = target.relative_to(ROOT)
        if check:
            if not target.exists() or target.read_bytes() != expected:
                print(f"drift: {relative}", file=sys.stderr)
                failures += 1
            else:
                print(f"ok: {relative}")
        else:
            target.parent.mkdir(parents=True, exist_ok=True)
            target.write_bytes(expected)
            print(f"wrote: {relative}")
    return 1 if failures else 0


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--refresh", action="store_true", help="fetch GitHub Releases first")
    parser.add_argument("--check", action="store_true", help="verify copies instead of writing")
    args = parser.parse_args()

    if args.refresh and args.check:
        parser.error("--refresh and --check are mutually exclusive")

    if args.refresh:
        releases = fetch_releases()
        if len(releases) < 5:
            raise SystemExit(f"refusing to ship {len(releases)} fallback entries (need >= 5)")
        write_json(CANONICAL, releases)
        print(f"refreshed {CANONICAL.relative_to(ROOT)} with {len(releases)} releases")

    return sync(check=args.check)


if __name__ == "__main__":
    raise SystemExit(main())
