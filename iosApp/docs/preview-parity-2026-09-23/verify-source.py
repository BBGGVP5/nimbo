"""Local source/asset audit. This is NOT Swift typechecking or a rendered iOS test."""
from pathlib import Path
import sys,json,hashlib,re,difflib
ROOT=Path(__file__).resolve().parents[3]
OUT=ROOT/'iosApp/docs/preview-parity-2026-09-23'
SHARED=ROOT/'shared/docs/preview-parity-2026-09-23'
sys.dont_write_bytecode=True
sys.path.insert(0,str(ROOT/'iosApp/build/universal-redesign/python-deps'))
from tree_sitter import Language,Parser
import tree_sitter_swift
parser=Parser(Language(tree_sitter_swift.language()))
def text(path): return path.read_text(encoding='utf-8-sig')
def nodes(node):
 yield node
 for child in node.children:yield from nodes(child)
def errors(p):
 if not p.exists():return []
 return [n.text.decode() for n in nodes(parser.parse(p.read_bytes()).root_node) if n.type=='ERROR' or n.is_missing]
checks=[]
def check(name,ok,details=None):checks.append(dict(name=name,passed=bool(ok),details=details))
baseline={x['path']:x['sha256'] for x in json.loads((SHARED/'baseline.json').read_text())}
files=list((ROOT/'shared/src').rglob('*'))+list((ROOT/'iosApp/Nimbo').rglob('*'))
changed=[]
diffs=[]
for p in files:
 if not p.is_file():continue
 rel=p.relative_to(ROOT).as_posix()
 if hashlib.sha256(p.read_bytes()).hexdigest()!=baseline.get(rel):
  # baseline tracks Swift/Kotlin; assets existing before this pass are excluded here.
  if rel not in baseline and not (p.suffix in ['.kt','.swift','.ttf'] or 'composeResources' in rel or '/Fonts/' in rel):continue
  changed.append(rel)
  if p.suffix in ['.kt','.swift']:
   old=SHARED/'baseline'/rel
   diffs.extend(difflib.unified_diff(text(old).splitlines(True) if old.exists() else [],text(p).splitlines(True),fromfile='a/'+rel,tofile='b/'+rel))
  if p.suffix=='.swift':
   old=errors(SHARED/'baseline'/rel);new=errors(p)
   unexpected=[x for x in new if x not in old]
   check('Swift grammar '+rel,not unexpected,unexpected)
ui=ROOT/'shared/src/commonMain/kotlin/com/danila/nimbo/shared/ui'
ios=ROOT/'iosApp/Nimbo'
bridge=text(ROOT/'shared/src/iosMain/kotlin/com/danila/nimbo/shared/ui/IosComposeController.kt')
shell=text(ui/'NimboAppShell.kt');root=text(ios/'RootView.swift');settings=text(ui/'NimboSettingsScreen.kt')
check('Production shell forces universal canvas','LocalNimboElementStyle provides NimboElementStyle.NIMBO_GLASS' in shell and 'fromKey(state.elementStyle)' not in shell)
check('Connection composition cannot restore compact button','state.connectStyle' not in text(ui/'NimboUniversalComponents.kt'))
check('Legacy styles are not selectable',all('"'+key+'"' not in settings for key in ['elementStyle','connectStyle','backgroundStyle','backgroundPalette']))
check('iOS does not load retired preferences',all(not re.search(r'appearance(?:Int|Text|Flag)\("'+key+'"',bridge) for key in ['elementStyle','connectStyle','backgroundStyle','backgroundPalette','backgroundMotion','statusParticles']))
backup=text(ios/'NimboBackup.swift');sync=text(ios/'NimboSyncEngine.swift')
check('Backup cannot restore layout keys',all('com.nimbo.appearance.'+key not in backup for key in ['elementStyle','connectStyle','backgroundStyle','corners']))
check('Sync ignores old style and preserves theme/color','defaults.set(appearance.uiStyle' not in sync and 'defaults.set(appearance.themeMode' in sync and 'accentHex' in sync)
check('Four preview native destinations','[.home, .profiles, .stats, .settings]' in text(ios/'NimboTab.swift'))
check('Native glass respects accessibility','glassEffect(.regular' in text(ios/'NimboTabBar.swift') and 'reduceTransparency || contrast == .increased' in text(ios/'NimboTabBar.swift'))
check('Top safe area belongs to native host','ignoresSafeArea(.container, edges: .top)' not in root)
check('Native provider limits/links supplied','NimboUpdateIosSubscriptionDetails(' in root and 'websiteUrl: meta.websiteUrl' in root and 'supportUrl: meta.supportUrl' in root)
check('Refresh preserves update/metrics state','iosUiState.value = NimboUiState(' not in bridge)
check('Seconds input stores milliseconds','pingTimeoutMillisFromSeconds' in settings and 'Таймаут в секундах' in settings and 'actions.onSetPing("timeoutMs", it.toString())' in settings)
for font in json.loads((SHARED/'fonts.json').read_text()):
 for folder in [ROOT/'shared/src/commonMain/composeResources/font',ios/'Fonts']:
  p=folder/font['file'];check('Font asset '+str(p.relative_to(ROOT)),hashlib.sha256(p.read_bytes()).hexdigest()==font['sha256'])
# Check forwarding against real notifications after removal of the old style-only event.
definitions=set(re.findall(r'Notification.Name\("(com.nimbo.action.[^"]+)"\)',root))
constants=set(re.findall(r'private const val \w+Action = "(com.nimbo.action.[^"]+)"',bridge))
check('Swift/Kotlin action vocabulary agrees',definitions==constants,{'swiftOnly':list(definitions-constants),'kotlinOnly':list(constants-definitions)})
# Core operational source functions outside changed presentation state remain intact.
for name in ['VpnController.swift','NimboConfigurationStore.swift','NimboSubscriptionImporter.swift','NimboSubscriptionRepository.swift','NimboPingService.swift','NimboUpdateChecker.swift']:
 check('Unchanged operational file '+name,(ios/name).read_bytes()==(SHARED/'baseline/iosApp/Nimbo'/name).read_bytes())
(OUT/'source-checks.json').write_text(json.dumps(checks,indent=2,ensure_ascii=False),encoding='utf-8')
(SHARED/'changed-paths.json').write_text(json.dumps(sorted(changed),indent=2),encoding='utf-8')
(SHARED/'source.patch').write_text(''.join(diffs),encoding='utf-8')
for c in checks:
 if not c['passed']:print('FAIL',c)
print(f"{sum(c['passed'] for c in checks)}/{len(checks)} source/asset checks passed; NOT Swift compilation or UI rendering")
sys.exit(any(not c['passed'] for c in checks))
