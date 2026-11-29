from pathlib import Path
import re
base=Path('app/docs/universal-redesign/baseline/MainActivity.kt').read_text(encoding='utf-8');now=Path('app/src/main/java/com/danila/nimbo/MainActivity.kt').read_text(encoding='utf-8')
anchor='    private fun requestNotificationPermission()'
assert base[base.index(anchor):] == now[now.index(anchor):]
start='    private fun ensureNimboDefaults()'
assert base[:base.index(start)] == now[:now.index(start)]
print('MainActivity: all permission, connect/disconnect, VPN service and deep-link methods byte-equivalent after line ending normalization.')
for rel in ['ui/screens/NimboMiniApp.kt','ui/components/PostUpdateDialog.kt','ui/theme/Theme.kt']:
 b=Path('app/docs/universal-redesign/baseline')/rel;p=Path('app/src/main/java/com/danila/nimbo')/rel
 names=lambda s:set(re.findall(r'^(?:private |internal )?fun (?:\w+\.)?(\w+)\(',s,re.M))
 removed=names(b.read_text(encoding='utf-8'))-names(p.read_text(encoding='utf-8'))
 print(rel+': removed top-level function declarations='+str(sorted(removed)))
