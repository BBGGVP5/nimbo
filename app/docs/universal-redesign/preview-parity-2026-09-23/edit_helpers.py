from pathlib import Path
import shutil
ROOT=Path('C:/Users/Danila/AndroidStudioProjects/Nimbo')
OUT=ROOT/'app/docs/universal-redesign/preview-parity-2026-09-23'
def read(rel): return (ROOT/rel).read_text(encoding='utf-8-sig')
def write(rel,text):
 p=ROOT/rel
 b=OUT/'baseline'/rel
 if p.exists() and not b.exists():
  b.parent.mkdir(parents=True,exist_ok=True); shutil.copy2(p,b)
 p.parent.mkdir(parents=True,exist_ok=True); p.write_text(text,encoding='utf-8',newline='\n')
def section(s,start,end,new):
 a=s.index(start); b=s.index(end,a); return s[:a]+new.rstrip()+'\n\n'+s[b:]
