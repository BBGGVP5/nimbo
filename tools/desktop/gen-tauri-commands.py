"""Generate Tauri command wrappers for the nimbo-desktop-core command surface.

The JS-visible parameter list and attributes come from the pre-refactor Tauri
sources in git HEAD (so the wire API is byte-for-byte unchanged); the actual
argument list and return type come from the core implementation.

Usage: python tools/desktop/gen-tauri-commands.py
"""

import subprocess
import sys
from pathlib import Path

MODULES = {
    'commands.rs': ('commands.rs', 'commands'),
    'mihomo_runtime.rs': ('mihomo_runtime.rs', 'mihomo_runtime'),
    'cross_sync.rs': ('cross_sync.rs', 'cross_sync'),
    'network_check.rs': ('network_check.rs', 'network_check'),
    'on_demand/mod.rs': ('on_demand/mod.rs', 'on_demand'),
    'auto_route.rs': ('auto_route.rs', 'auto_route'),
}

ROOT = Path('apps/ui/src-tauri/src')


def git_show(path: str) -> str:
    return subprocess.check_output(
        ['git', 'show', f'HEAD:{path}'], text=True, encoding='utf-8'
    )


def split_params(text: str):
    parts, depth, buf = [], 0, ''
    for ch in text:
        if ch in '([<{':
            depth += 1
        elif ch in ')]>}':
            depth -= 1
        if ch == ',' and depth == 0:
            parts.append(buf.strip())
            buf = ''
        else:
            buf += ch
    if buf.strip():
        parts.append(buf.strip())
    return parts


def parse_signature(header: str):
    header = header.split('{', 1)[0].strip()
    async_ = ' async fn ' in ' ' + header
    name_part = header[header.index('fn ') + 3:]
    paren = name_part.index('(')
    name = name_part[:paren].strip()
    depth, end = 0, None
    for idx, ch in enumerate(name_part[paren:], start=paren):
        if ch == '(':
            depth += 1
        elif ch == ')':
            depth -= 1
            if depth == 0:
                end = idx
                break
    params = split_params(name_part[paren + 1:end])
    rest = name_part[end + 1:].strip()
    ret = rest[2:].strip() if rest.startswith('->') else ''
    return async_, name, params, ret


def parse_commands(source: str):
    """Functions carrying `#[tauri::command]`, with preceding cfg attributes."""
    lines = source.splitlines()
    i = 0
    while i < len(lines):
        if lines[i].strip() != '#[tauri::command]':
            i += 1
            continue
        attrs = []
        k = i - 1
        while k >= 0 and lines[k].strip().startswith('#['):
            attrs.insert(0, lines[k].strip())
            k -= 1
        j = i + 1
        while j < len(lines):
            item = lines[j].strip()
            if item.startswith('#[') and not item.startswith('#[tauri::command'):
                attrs.append(item)
                j += 1
            elif item.startswith('//') or item == '':
                j += 1
            else:
                break
        if j >= len(lines) or 'fn ' not in lines[j]:
            i += 1
            continue
        sig = lines[j]
        while not (sig.rstrip()[-1] in '{};' and sig.count('(') == sig.count(')')):
            j += 1
            sig += '\n' + lines[j]
        i = j + 1
        yield attrs, sig


def parse_core_functions(source: str):
    """Map function name -> list of signatures, in file order."""
    lines = source.splitlines()
    found = {}
    i = 0
    while i < len(lines):
        stripped = lines[i]
        if stripped.startswith(('pub fn ', 'pub async fn ', 'fn ')):
            sig = stripped.strip()
            if 'fn ' in sig and '(' in sig:
                j = i
                while not (sig.rstrip()[-1] in '{};' and sig.count('(') == sig.count(')')):
                    j += 1
                    sig += '\n' + lines[j]
                _, name, params, ret = parse_signature(sig)
                found.setdefault(name, []).append((params, ret, sig))
                i = j + 1
                continue
        i += 1
    return found


def parse_imports(source: str):
    """Top-of-file `use` statements, rewritten to point at the core crate."""
    lines = source.splitlines()
    imports, buf, depth = [], None, 0
    for line in lines:
        stripped = line.strip()
        if buf is None:
            if stripped.startswith('use '):
                buf = stripped
                depth = stripped.count('{') - stripped.count('}')
                if depth <= 0 and stripped.endswith(';'):
                    imports.append(buf)
                    buf = None
                continue
            if stripped.startswith(('fn ', 'pub ', '#[', 'struct ', 'impl ', 'static ')):
                break
            continue
        buf += ' ' + stripped
        depth += stripped.count('{') - stripped.count('}')
        if depth <= 0 and stripped.endswith(';'):
            imports.append(buf)
            buf = None
    out = []
    for item in imports:
        if item.startswith('use tauri'):
            continue
        out.append(item.replace('crate::', 'nimbo_desktop_core::'))
    return out


def is_extractor(ptype: str) -> bool:
    compact = ' '.join(ptype.split())
    return (
        'AppHandle' in compact
        or compact.startswith('State<')
        or compact.startswith('&State<')
        or 'CrossSyncManager' in compact
    )


def call_arg(pname: str, ptype: str) -> str:
    compact = ' '.join(ptype.split())
    if compact in ('AppHandle', 'tauri::AppHandle', 'nimbo::AppHandle'):
        return 'handle.clone()'
    if compact in ('&AppHandle', '&tauri::AppHandle', '&nimbo::AppHandle'):
        return '&handle'
    if 'AppState' in compact:
        return 'handle.state()'
    if 'CrossSyncManager' in compact:
        expr = 'app.state::<nimbo::cross_sync::CrossSyncManager>()'
        return f'&{expr}' if compact.startswith('&') else expr
    return pname


def build_module(rel: str, core_rel: str, core_mod: str):
    original = git_show(f'apps/ui/src-tauri/src/{rel}')
    core_source = Path(f'crates/desktop-core/src/{core_rel}').read_text(encoding='utf-8')
    core_functions = parse_core_functions(core_source)
    used = {}

    out = [
        '//! Tauri command wrappers over `nimbo_desktop_core` (generated by',
        '//! `tools/desktop/gen-tauri-commands.py`; edit the generator, not this file).',
        '',
        '#![allow(unused_imports)]',
        '#![allow(dead_code)]',
        '',
        'use nimbo_desktop_core as nimbo;',
        '',
        f'pub use nimbo_desktop_core::{core_mod}::*;',
        '',
        'use crate::core_bridge;',
        'use tauri::Manager;',
        '',
    ]
    out.extend(parse_imports(original))
    out.append('')
    bodies = []
    for attrs, sig in parse_commands(original):
        async_, name, params, _ = parse_signature(sig)
        variants = core_functions.get(name)
        if not variants:
            raise SystemExit(f'core function missing: {core_mod}::{name}')
        index = used.get(name, 0)
        used[name] = index + 1
        core_params, core_ret, _ = variants[min(index, len(variants) - 1)]
        js_params = []
        for param in params:
            if ':' not in param:
                continue
            pname, ptype = param.split(':', 1)
            pname = pname.strip().removeprefix('mut ').strip()
            ptype = ' '.join(ptype.replace('crate::', 'nimbo::').split())
            if is_extractor(ptype):
                continue
            js_params.append(f'{pname}: {ptype}')
        call_args = [
            call_arg(p.split(':', 1)[0].strip().removeprefix('mut '), p.split(':', 1)[1])
            for p in core_params
        ]
        call = f'nimbo::{core_mod}::{name}({", ".join(call_args)})'
        call = f'{call}.await' if async_ else call
        uses_handle = any(
            arg.startswith('handle') or arg.startswith('&handle') for arg in call_args
        )
        uses_app = any(
            arg.startswith('app.state') or arg.startswith('&app.state') for arg in call_args
        )
        needs_handle = uses_handle or uses_app
        prefix = ['app: tauri::AppHandle'] if needs_handle else []
        signature_params = ', '.join(prefix + js_params)
        fn_async = 'async ' if async_ else ''
        ret = ' '.join(core_ret.replace('crate::', 'nimbo::').split())
        ret_suffix = f' -> {ret}' if ret else ''
        bodies.extend(attrs)
        bodies.append('#[tauri::command]')
        bodies.append(f'pub {fn_async}fn {name}({signature_params}){ret_suffix} {{')
        if uses_handle:
            bodies.append('    let handle = core_bridge::handle(&app);')
        bodies.append(f'    {call}')
        bodies.append('}')
        bodies.append('')
    header = [f'// {sum(1 for x in bodies if x == "#[tauri::command]")} commands wrapped.', '']
    text = '\n'.join(out + header + bodies)
    target = ROOT / rel
    target.parent.mkdir(parents=True, exist_ok=True)
    target.write_text(text, encoding='utf-8')
    return text.count('#[tauri::command]')


def main() -> int:
    total = 0
    for rel, (core_rel, core_mod) in MODULES.items():
        total += build_module(rel, core_rel, core_mod)
        print(f'wrote {ROOT / rel}')
    print(f'{total} wrappers')
    return 0


if __name__ == '__main__':
    sys.exit(main())
