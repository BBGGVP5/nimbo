"""Emulator-only UI verification helper. Never clears app/AVD data or connects VPN.

Install requires an explicit parent-supplied APK. No build or implicit installation.
UI actions use observed accessibility bounds; screenshots retain real system state.
"""
import argparse
import hashlib
import json
import re
import subprocess
import time
import xml.etree.ElementTree as ET
from pathlib import Path

OUT = Path(__file__).resolve().parent
ADB = Path('C:/Users/Danila/AppData/Local/Android/Sdk/platform-tools/adb.exe')
SERIAL = 'emulator-5580'
PACKAGE = 'com.danila.nimbo'
STATE = OUT / 'session.json'


def adb(*args, binary=False, timeout=30):
    result = subprocess.run([str(ADB), '-s', SERIAL, *map(str, args)],
                            capture_output=True, timeout=timeout)
    if result.returncode:
        raise RuntimeError(result.stderr.decode('utf-8', errors='replace'))
    return result.stdout if binary else result.stdout.decode('utf-8', errors='replace').strip()


def verify_emulator():
    if adb('get-state') != 'device' or adb('shell', 'getprop', 'ro.kernel.qemu') != '1':
        raise RuntimeError('Only the dedicated emulator is permitted')
    avd = adb('emu', 'avd', 'name').splitlines()[0]
    if avd != 'Nebula_Post_Clean':
        raise RuntimeError(f'Unexpected AVD: {avd}')
    if adb('shell', 'getprop', 'sys.boot_completed') != '1':
        raise RuntimeError('Android has not completed boot')


def state():
    return json.loads(STATE.read_text()) if STATE.exists() else {}


def save(data):
    STATE.write_text(json.dumps(data, indent=2), encoding='utf-8')


def dump():
    adb('shell', 'uiautomator', 'dump', '/sdcard/nimbo-sidecar-window.xml')
    xml = adb('exec-out', 'cat', '/sdcard/nimbo-sidecar-window.xml')
    (OUT / 'current-window.xml').write_text(xml, encoding='utf-8')
    return xml


def capture(name):
    if not re.fullmatch(r'[a-z0-9_-]+', name):
        raise ValueError('Use a simple screenshot name')
    data = adb('exec-out', 'screencap', '-p', binary=True)
    if not data.startswith(b'\x89PNG\r\n\x1a\n'):
        raise RuntimeError('Invalid PNG')
    (OUT / f'{name}.png').write_bytes(data)
    (OUT / f'{name}.xml').write_text(dump(), encoding='utf-8')
    print(OUT / f'{name}.png')


def fresh_user():
    info = state()
    if 'user' in info:
        return info['user']
    # The AVD is read-only: the new Android user exists only in this test session.
    # Existing owner data is neither cleared nor used as a source of app state.
    response = adb('shell', 'pm', 'create-user', 'Nimbo UI verification')
    match = re.search(r'created user id (\d+)', response)
    if not match:
        raise RuntimeError(f'Could not create isolated Android user: {response}')
    user = int(match.group(1))
    info.update(user=user, original_user=adb('shell', 'am', 'get-current-user'),
                original_size=adb('shell', 'wm', 'size'), original_density=adb('shell', 'wm', 'density'))
    save(info)
    adb('shell', 'am', 'switch-user', user)
    adb('shell', 'settings', '--user', user, 'put', 'secure', 'user_setup_complete', '1')
    return user


def install(path):
    apk = Path(path).resolve(strict=True)
    if apk.suffix.lower() != '.apk':
        raise ValueError('Expected an APK')
    user = fresh_user()
    response = adb('install', '--user', user, '-r', '-t', str(apk), timeout=180)
    if 'Success' not in response:
        raise RuntimeError(response)
    info = state()
    info.update(apk=str(apk), apk_sha256=hashlib.sha256(apk.read_bytes()).hexdigest(), installed_at=time.time())
    save(info)
    print(response)


def launch(screen):
    info = state()
    if 'apk' not in info:
        raise RuntimeError('No parent-supplied APK has been installed by this helper')
    user = info['user']
    adb('shell', 'am', 'force-stop', '--user', user, PACKAGE)
    print(adb('shell', 'am', 'start', '--user', user, '-W', '-n', PACKAGE + '/.MainActivity',
              '--es', 'OPEN_SCREEN', screen))


def tap(label):
    root = ET.fromstring(dump())
    matches = [n for n in root.iter('node') if label in (n.get('text'), n.get('content-desc'))]
    if len(matches) != 1:
        raise RuntimeError(f'Expected one visible node {label!r}; got {len(matches)}. Inspect XML first.')
    node = matches[0]
    bounds = list(map(int, re.findall(r'\d+', node.get('bounds', ''))))
    if len(bounds) != 4:
        raise RuntimeError('Missing observed bounds')
    x1, y1, x2, y2 = bounds
    if x2 <= x1 or y2 <= y1:
        raise RuntimeError('Empty bounds')
    print(f'Tapping observed {label!r}: {bounds}')
    adb('shell', 'input', 'tap', (x1 + x2) // 2, (y1 + y2) // 2)


def geometry(preset, scale):
    user = state().get('user')
    if user is None:
        raise RuntimeError('Create the isolated test user by installing the supplied APK first')
    size, density = {'phone': ('780x1688', 320), 'narrow': ('640x1440', 320),
                     'tablet': ('800x1280', 160)}[preset]
    adb('shell', 'wm', 'size', size)
    adb('shell', 'wm', 'density', density)
    adb('shell', 'settings', '--user', user, 'put', 'system', 'font_scale', scale)
    print(f'{preset}: {size}px at {density}dpi, font scale {scale}')


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    subs = parser.add_subparsers(dest='command', required=True)
    subs.add_parser('status')
    subs.add_parser('dump')
    subs.add_parser('back')
    p = subs.add_parser('install'); p.add_argument('apk')
    p = subs.add_parser('launch'); p.add_argument('screen', choices=['home', 'settings', 'profiles', 'updates'])
    p = subs.add_parser('capture'); p.add_argument('name')
    p = subs.add_parser('tap'); p.add_argument('label')
    p = subs.add_parser('geometry'); p.add_argument('preset', choices=['phone', 'narrow', 'tablet']); p.add_argument('--scale', default='1.0', choices=['1.0', '1.5', '2.0'])
    args = parser.parse_args()
    verify_emulator()
    if args.command == 'status':
        print(json.dumps({'serial': SERIAL, 'boot_completed': True, 'abi': adb('shell', 'getprop', 'ro.product.cpu.abi'),
                          'session': state()}, indent=2))
    elif args.command == 'install': install(args.apk)
    elif args.command == 'launch': launch(args.screen)
    elif args.command == 'capture': capture(args.name)
    elif args.command == 'tap': tap(args.label)
    elif args.command == 'geometry': geometry(args.preset, args.scale)
    elif args.command == 'dump': print(dump())
    elif args.command == 'back': adb('shell', 'input', 'keyevent', '4')


if __name__ == '__main__':
    main()
