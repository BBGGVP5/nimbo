from pathlib import Path
import xml.etree.ElementTree as ET
import hashlib,json
root=Path.cwd();app=root/'app';base=app/'docs/universal-redesign/baseline';src=app/'src/main/java/com/danila/nimbo'
ns='{http://schemas.android.com/apk/res/android}'
res=app/'src/main/res/drawable'
cloud=ET.parse(res/'nimbo_cloud.xml').getroot();paths=[x.attrib[ns+'pathData'] for x in cloud.iter('path')]
for name in ['nimbo_cloud','icon_quick_settings','icon_notification_nimbo_blue']:
 tree=ET.parse(res/(name+'.xml')).getroot()
 assert tree.tag=='vector'
 assert [x.attrib[ns+'pathData'] for x in tree.iter('path')]==paths
 assert all(x.attrib[ns+'fillColor']=='#FFFFFFFF' for x in tree.iter('path'))
 assert len(list(tree.iter('path')))==1
print('PASS QS/notification/brand vectors: same white-only single cloud path; no opaque launcher tile.')
for rel,old in [('QuickControlsActivity.kt','R.drawable.icon_quick_settings'),('utils/NotificationManager.kt','R.drawable.icon_notification_nimbo_blue'),('network/UpdateManager.kt','R.drawable.icon_notification_nimbo_blue')]:
 before=(base/rel).read_text(encoding='utf-8');now=(src/rel).read_text(encoding='utf-8')
 assert now==before.replace(old,'R.drawable.nimbo_cloud'),rel
print('PASS quick-control and notification/update manager changes are drawable references only.')
rel='ui/components/QrScannerScreen.kt';marker='        // Overlay & Back button'
assert (base/rel).read_text(encoding='utf-8').split('private const val QR_SCANNER_LOG_TAG')[1].split(marker)[0]==(src/rel).read_text(encoding='utf-8').split('private const val QR_SCANNER_LOG_TAG')[1].split(marker)[0]
print('PASS QR scanner camera/permissions/decoder/result callbacks unchanged.')
rel='ui/screens/CrossPlatformSyncScreen.kt';b=(base/rel).read_text(encoding='utf-8');n=(src/rel).read_text(encoding='utf-8')
start='    fun saveCategories(';end='    val effectiveLocalBundle'
assert b[b.index(start):b.index(end)]==n[n.index(start):n.index(end)]
print('PASS sync save/reset/scan/pair/transfer/import/sync/delete/permissions/scanner dispatch unchanged.')
hashes=json.loads((app/'docs/universal-redesign/baseline-hashes.json').read_text(encoding='utf-8-sig'))
protected=[x for x in hashes if '/sync/' in x['Path'].replace('\\','/') or x['Path'].replace('\\','/').endswith('utils/CustomAppIconManager.kt') or '/res/mipmap' in x['Path'].replace('\\','/')]
for entry in protected:
 p=root/entry['Path'];assert hashlib.sha256(p.read_bytes()).hexdigest()==entry['Hash'].lower(),str(p)
print(f'PASS {len(protected)} sync engine/test and launcher/custom icon source/resource hashes unchanged.')
