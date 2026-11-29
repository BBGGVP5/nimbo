from pathlib import Path
import hashlib,json,difflib
root=Path.cwd(); app=root/'app';base=json.loads((app/'docs/universal-redesign/baseline-hashes.json').read_text(encoding='utf-8-sig'));old={x['Path'].replace('\\','/'):x['Hash'].lower() for x in base};changed=[]
for p in sorted((app/'src').rglob('*')):
 if p.is_file():
  rel=p.relative_to(root).as_posix();h=hashlib.sha256(p.read_bytes()).hexdigest()
  if old.get(rel)!=h:changed.append({'path':rel,'status':'modified' if rel in old else 'new','sha256':h})
(app/'docs/universal-redesign/changed-files.json').write_text(json.dumps(changed,ensure_ascii=False,indent=2),encoding='utf-8')
print('\n'.join(x['status']+' '+x['path'] for x in changed))
original=app/'docs/universal-redesign/baseline';diff=[]
for p in sorted(original.rglob('*.kt')):
 live=app/'src/main/java/com/danila/nimbo'/p.relative_to(original)
 diff.extend(difflib.unified_diff(p.read_text(encoding='utf-8').splitlines(True),live.read_text(encoding='utf-8').splitlines(True),fromfile='before/'+str(p.relative_to(original)),tofile=str(live.relative_to(root))))
(app/'docs/universal-redesign/android.patch').write_text(''.join(diff),encoding='utf-8')
