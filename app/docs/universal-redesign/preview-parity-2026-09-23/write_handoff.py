from edit_helpers import *
import hashlib,json,re,difflib
changed=[]
for b in sorted((OUT/'baseline/app/src').rglob('*')):
 if b.is_file():
  rel=b.relative_to(OUT/'baseline').as_posix(); p=ROOT/rel
  if b.read_bytes()!=p.read_bytes():
   changed.append({'path':rel,'kind':'modified','sha256':hashlib.sha256(p.read_bytes()).hexdigest()})
new=[ROOT/'app/src/main/java/com/danila/nimbo/ui/screens/UniversalAppearanceContent.kt']
new+=list((ROOT/'app/src/main/res/font').glob('*.ttf'))
new+=list((ROOT/'app/src/main/assets/font-licenses').glob('*'))
for p in new:
 changed.append({'path':p.relative_to(ROOT).as_posix(),'kind':'new','sha256':hashlib.sha256(p.read_bytes()).hexdigest()})
(OUT/'changed-files.json').write_text(json.dumps(changed,ensure_ascii=False,indent=2),encoding='utf-8')
# Read-only font-resource/import validation; complements the PSI parser, does not replace compilation.
issues=[]
for item in changed:
 p=ROOT/item['path']
 if p.suffix!='.kt':continue
 s=p.read_text(encoding='utf-8-sig')
 for name in re.findall(r'R\.font\.(\w+)',s):
  if not (ROOT/f'app/src/main/res/font/{name}.ttf').exists(): issues.append(f'{p.name}: missing font {name}')
 imports=re.findall(r'^import (.+)$',s,re.M)
 # Existing duplicate imports in the large source are not introduced by this change.
 if 'import androidx.compose.material.icons.filled.*' not in s:
  used=set(re.findall(r'Icons\.(?:Default|Filled)\.(\w+)',s))
  available=set(re.findall(r'import androidx\.compose\.material\.icons\.filled\.(\w+)',s))
  missing=used-available
  if missing:issues.append(f'{p.name}: icon imports {sorted(missing)}')
print(f'{len(changed)} source/resource files changed; source/resource issues: {issues}')
(OUT/'source-checks.txt').write_text(f'{len(changed)} source/resource files changed\nResource/import issues: {issues}\nNot compilation, runtime tests, or screenshot verification.\n',encoding='utf-8')
summary='''# Android universal-v2 — ready for unified compile

Status: implementation saved. **No Gradle run, APK installation, or native render performed.** This is a structural implementation handoff, not a claim of pixel parity or full runtime completion.

## What changed

- Native entry remains MainActivity → NimboMiniApp. Home is a centered, unboxed composition with the wordmark/version, circular theme/import actions, status/title, mandatory 118dp circle inside a 132dp outline, server divider, all subscriptions, independent expansion/info/ping/refresh actions, and connected-only live charts. Saved compact-button preferences no longer change the home composition.
- Settings is now a grouped navigation overview (Connection, Application, Profiles, Diagnostics) with standalone detail pages and Back. The former action grid and section tabs are no longer composed. All previous feature entry points remain available; app routing moved under Settings and Activity is the third bottom destination.
- Both appearance entry points render one implementation: system/light/dark/OLED, neutral/system/preset/custom colors, subscription branding, text scale, contrast, reduced motion, and launcher icon. Removed connection shape, decorative backgrounds, blur/transparency/corner geometry and alternative interface-style controls from those paths. Legacy persisted/synced layout choices cannot alter theme geometry.
- Bundled the user's nine approved static Golos Text/Manrope fonts, with OFL licenses. Typography uses Golos for body/controls and Manrope for headings/wordmark; monospace Signal labels are no longer the app typography. The fonts include Cyrillic.
- Provider info now has logo/identity, traffic/expiry/server/update facts, description only in info, and real provider links. Facts collapse to one column for narrow/large-font layouts and remain at most two columns on tablets.
- Shared settings rows, panel radii, actions, detail headers and dialogs now use the preview's neutral surfaces and density. Dialog title/close stays fixed above a scrolling body; import actions wrap and the editable configuration field can grow. Update popup is height-bounded/scrollable, update actions use the same button geometry, and sync labels no longer advertise removed glass/corner controls.

## Verification actually performed

- Inspected approved PNGs with view_image: android-preview, mobile-comparison, android-ping-320, ios-provider-info, desktop-settings; read app.js/style.css.
- Kotlin compiler PSI parser: **310 Kotlin files, zero syntax errors**. This checks Kotlin grammar only; it does not resolve APIs/types, compile Compose, generate resources or execute tests.
- Font resource references and explicit material icon imports checked; approved static font bytes copied directly, all nine include Cyrillic. Source checks are recorded separately.
- adb: no attached device/emulator. Available AVDs: Medium_Phone, Nebula_Post_Clean, Pixel_10_Pro, Pixel_7. None launched or installed to. No user's phone touched.
- Workspace has no Git metadata. Starting copies of modified source files are under baseline/; changed-files.json records current paths and SHA-256 digests. Edits stayed within app/src and this handoff directory.

## Runtime limitations and coordinator checks

1. Run the unified Android/shared Gradle compile, resources and relevant unit/instrumented tests after all workers finish. This handoff cannot certify compile success.
2. Render MainActivity on an emulator at 320dp, 390–412dp and tablet width; repeat at system font scales 1.0, 1.5 and 2.0 in dark/light/OLED. Capture actual Android screenshots and compare the referenced PNGs, including spacing, typography, nav clearance and dialog/IME behavior. Native screenshots have not yet been produced.
3. Home: empty/imported profiles, long names, two subscriptions, expand each, info, ping, refresh, selection, and connected/disconnected/recovery states. Connected cloud/power transition and chart visibility require a real authorized VPN session; no simulated VPN/data added.
4. Traverse Settings → every group/detail, Back/system Back, app routing/search/rules, DNS/TLS, ping method/timeout/display, logs/notifications/statistics/firewall, backup restore, provider settings, language and launcher icon. Check scroll reachability and TalkBack labels/focus at large fonts. Some legacy implementation helpers remain in source but no style chooser is composed by the active appearance paths.
5. Verify real update discovery/download/error/pause/install and cross-device pairing/transfer/conflict flows using test infrastructure. This worker did not trigger those external operations. Material icons remain Android-native rather than a complete Lucide icon port; final glyph/spacing differences need native visual review.

## Changed source/resource inventory

'''
summary+='\n'.join(f"- `{x['path']}` ({x['kind']})" for x in changed)+'\n'
(OUT/'HANDOFF.md').write_text(summary,encoding='utf-8')
print('\n'.join(x['path'] for x in changed if x['path'].endswith('.kt')))
