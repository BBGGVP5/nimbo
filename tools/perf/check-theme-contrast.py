#!/usr/bin/env python3
"""Validate the canonical seasonal theme tokens.

Two independent gates:

1. WCAG contrast: every text/icon token must stay readable on every surface
   token the UI pairs it with (>= 4.5:1, the body-text threshold).
2. Token parity: the Kotlin and TypeScript mirrors must contain exactly the
   same hex values as ``themes/new-year.json``. A mismatched mirror fails the
   build, so no platform silently drifts.

Run from the repository root:

    python tools/perf/check-theme-contrast.py
"""

from __future__ import annotations

import json
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
TOKENS_PATH = ROOT / "themes" / "new-year.json"
KOTLIN_MIRROR = (
    ROOT
    / "shared"
    / "src"
    / "commonMain"
    / "kotlin"
    / "com"
    / "danila"
    / "nimbo"
    / "shared"
    / "ui"
    / "NewYearTheme.kt"
)
TYPESCRIPT_MIRROR = ROOT / "apps" / "ui" / "src" / "lib" / "newYearTheme.ts"

# Body text and icon roles, each checked against every surface it can appear on.
TEXT_ROLES = ("text", "textSecondary", "accent", "accentIce", "green", "amber", "red")
SURFACE_ROLES = ("background", "surface", "surfaceStrong", "control", "soft")

MIN_BODY = 4.5
HEX_RE = re.compile(r"#[0-9a-fA-F]{6}")
KOTLIN_HEX_RE = re.compile(r"0xFF([0-9a-fA-F]{6})")


def srgb_to_linear(channel: int) -> float:
    value = channel / 255.0
    return value / 12.92 if value <= 0.04045 else ((value + 0.055) / 1.055) ** 2.4


def luminance(hex_color: str) -> float:
    raw = hex_color.lstrip("#")
    r, g, b = (int(raw[i : i + 2], 16) for i in (0, 2, 4))
    return (
        0.2126 * srgb_to_linear(r)
        + 0.7152 * srgb_to_linear(g)
        + 0.0722 * srgb_to_linear(b)
    )


def contrast(a: str, b: str) -> float:
    la, lb = luminance(a), luminance(b)
    return (max(la, lb) + 0.05) / (min(la, lb) + 0.05)


def canonical_hex_set(tokens: dict) -> set[str]:
    found: set[str] = set()
    for variant in ("dark", "light"):
        found.update(value.lstrip("#").upper() for value in tokens[variant].values())
    for variant in ("dark", "light"):
        found.update(value.lstrip("#").upper() for value in tokens["gradient"][variant])
    found.update(value.lstrip("#").upper() for value in tokens["decoration"].values())
    return found


def mirror_hex_set(path: Path, pattern: re.Pattern[str]) -> set[str]:
    text = path.read_text(encoding="utf-8")
    if pattern is KOTLIN_HEX_RE:
        return {match.group(1).upper() for match in pattern.finditer(text)}
    return {match.group(0).lstrip("#").upper() for match in pattern.finditer(text)}


def main() -> int:
    failures: list[str] = []
    tokens = json.loads(TOKENS_PATH.read_text(encoding="utf-8"))

    print(f"theme: {tokens['id']} ({tokens['label']['en']})")
    print()
    print(f"{'variant':<6} {'foreground':<14} {'background':<14} {'ratio':>6}  {'min':>4}")
    for variant in ("dark", "light"):
        palette = tokens[variant]
        for fg_role in TEXT_ROLES:
            for bg_role in SURFACE_ROLES:
                ratio = contrast(palette[fg_role], palette[bg_role])
                ok = ratio >= MIN_BODY
                if not ok:
                    failures.append(
                        f"{variant}: {fg_role} on {bg_role} = {ratio:.2f} < {MIN_BODY}"
                    )
                print(
                    f"{variant:<6} {fg_role:<14} {bg_role:<14} {ratio:6.2f}  "
                    f"{MIN_BODY:>4}  {'OK' if ok else 'FAIL'}"
                )
        # Accent buttons swap the label to the higher-contrast of black/white.
        accent = palette["accent"]
        on_accent = "#000000" if luminance(accent) > 0.179 else "#FFFFFF"
        ratio = contrast(on_accent, accent)
        ok = ratio >= MIN_BODY
        if not ok:
            failures.append(f"{variant}: onAccent {on_accent} on accent = {ratio:.2f}")
        print(
            f"{variant:<6} {'onAccent':<14} {'accent':<14} {ratio:6.2f}  "
            f"{MIN_BODY:>4}  {'OK' if ok else 'FAIL'}"
        )

    canonical = canonical_hex_set(tokens)
    for label, path, pattern in (
        ("kotlin", KOTLIN_MIRROR, KOTLIN_HEX_RE),
        ("typescript", TYPESCRIPT_MIRROR, HEX_RE),
    ):
        if not path.exists():
            failures.append(f"{label} mirror missing: {path.relative_to(ROOT)}")
            continue
        mirror = mirror_hex_set(path, pattern)
        missing = sorted(canonical - mirror)
        extra = sorted(mirror - canonical)
        if missing:
            failures.append(f"{label} mirror is missing: {', '.join(missing)}")
        if extra:
            failures.append(f"{label} mirror has unknown tokens: {', '.join(extra)}")
        print()
        print(
            f"parity {label:<10} {path.relative_to(ROOT)}: "
            f"{len(mirror)} tokens, {'OK' if not missing and not extra else 'MISMATCH'}"
        )

    print()
    if failures:
        print(f"FAILED ({len(failures)} problem(s))")
        for failure in failures:
            print(f"  - {failure}")
        return 1
    print(
        f"PASS: all pairs >= {MIN_BODY}:1 and both mirrors match "
        f"{len(canonical)} canonical tokens"
    )
    return 0


if __name__ == "__main__":
    sys.exit(main())
