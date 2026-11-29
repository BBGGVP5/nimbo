from pathlib import Path
import hashlib,json,re,difflib
root=Path.cwd();folder=root/'app/docs/universal-redesign/nested-network-followup';base=json.loads((folder/'baseline-hashes.json').read_text())
rel='app/src/main/java/com/danila/nimbo/ui/screens/NimboMiniApp.kt';before=(folder/'baseline'/rel).read_text(encoding='utf-8');after=(root/rel).read_text(encoding='utf-8')
def body(s,name):
 a=s.index(name);b=s.index('\n}\n',a)+3;return s[a:b]
for name in ['private fun ColumnScope.AdvancedSettingsSection(', 'private fun SettingsStepperControl(']:
 assert body(before,name)==body(after,name),name
assign=lambda s:sorted(re.findall(r'preferencesManager\.(\w+)\s*=\s*([\w.]+)',s))
assert assign(before)==assign(after),'Preference assignment targets/values changed'
section='private fun ColumnScope.PingSettingsSection('
b=body(before,section);a=body(after,section)
assert re.findall(r'"https?://[^"]+"',a)==re.findall(r'"https?://[^"]+"',b)
for expression in ['PingProtocol.settingsOrder.forEach','PingDisplay.entries.forEach','ActiveProxyPing.validUrl(pingUrl)','onSecondsChange = { preferencesManager.pingTimeout = it }','checked = pingThroughProxy || pingProtocol == 5','enabled = pingProtocol != 5']:
 assert expression in a and expression in b,expression
allowed={rel,'app/src/main/java/com/danila/nimbo/ui/components/NetworkSettingsControls.kt','app/src/androidTest/java/com/danila/nimbo/ui/components/NetworkSettingsInteractionTest.kt','app/src/test/java/com/danila/nimbo/ui/components/NetworkSettingsLayoutTest.kt'}
changed=[];diff=[]
for p in sorted((root/'app/src').rglob('*')):
 if not p.is_file():continue
 key=p.relative_to(root).as_posix();h=hashlib.sha256(p.read_bytes()).hexdigest()
 if base.get(key)!=h:
  assert key in allowed,'Unrelated source changed since followup baseline: '+key
  changed.append({'path':key,'status':'modified' if key in base else 'new','sha256':h})
  original=(folder/'baseline'/key)
  old=original.read_text(encoding='utf-8').splitlines(True) if original.exists() else []
  diff.extend(difflib.unified_diff(old,p.read_text(encoding='utf-8-sig').splitlines(True),fromfile='before/'+key,tofile='after/'+key))
(folder/'changed-files.json').write_text(json.dumps(changed,indent=2),encoding='utf-8')
(folder/'followup.patch').write_text(''.join(diff),encoding='utf-8')
print(f'PASS followup scope: {len(changed)} allowed source/test files; every other baseline app file unchanged.')
print('PASS AdvancedSettingsSection state/callback bodies and stepper clamp/callback implementation unchanged.')
print('PASS preference assignment targets/values, protocol/display ordering, probe URLs/validation and timeout callback unchanged.')
