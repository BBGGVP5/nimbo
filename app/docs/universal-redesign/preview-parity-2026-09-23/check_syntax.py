from pathlib import Path
import subprocess
root=Path('C:/Users/Danila/AndroidStudioProjects/Nimbo')
out=root/'app/docs/universal-redesign/preview-parity-2026-09-23'
cache=Path('C:/Users/Danila/.gradle/caches/modules-2/files-2.1')
jars=[]
for group,name,version in [('org.jetbrains.kotlin','kotlin-compiler-embeddable','2.3.20'),('org.jetbrains.kotlin','kotlin-stdlib','2.3.20'),('org.jetbrains.kotlin','kotlin-script-runtime','2.3.20'),('org.jetbrains','annotations',None),('org.jetbrains.intellij.deps','trove4j',None),('org.jetbrains.kotlinx','kotlinx-coroutines-core-jvm',None)]:
 base=cache/group/name
 if version: base=base/version
 choices=list(base.rglob('*.jar'))
 if choices: jars.append(str(choices[-1]))
java=Path('C:/Program Files/Android/Android Studio/jbr/bin')
source=out/'KotlinSyntaxCheck.java'
source.write_text(source.read_text(encoding='utf-8-sig'),encoding='utf-8')
cp=';'.join(jars)
r=subprocess.run([str(java/'javac.exe'),'-cp',cp,str(source)],capture_output=True,text=True)
print(r.stdout,r.stderr)
if r.returncode: raise SystemExit(r.returncode)
r=subprocess.run([str(java/'java.exe'),'-cp',cp+';'+str(out),'KotlinSyntaxCheck',str(root/'app/src')],capture_output=True,text=True)
print(r.stdout,r.stderr)
(out/'syntax-check.txt').write_text(r.stdout+r.stderr,encoding='utf-8')
raise SystemExit(r.returncode)
