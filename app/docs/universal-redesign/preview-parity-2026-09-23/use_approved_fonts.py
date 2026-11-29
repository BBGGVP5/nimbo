from edit_helpers import *
source=Path('C:/Users/Danila/Desktop/nimbo-app-main/apps/ui/src/assets/fonts')
weights=['Normal','Medium','SemiBold','Bold','Normal','Medium','SemiBold','Bold','ExtraBold']
names=[]
for i,w in enumerate(weights,1):
 family='golostext' if i<5 else 'manrope'
 name=f'{family}_{w.lower()}'
 names.append(name)
 shutil.copy2(source/f'font-{i}.ttf', ROOT/f'app/src/main/res/font/{name}.ttf')
for name in ['golostext','manrope']:
 p=ROOT/f'app/src/main/res/font/{name}.ttf'
 if p.exists(): p.unlink() # Only variable fonts created by this task; replaced by user's approved static weights.
p='app/src/main/java/com/danila/nimbo/ui/theme/Type.kt';s=read(p).replace('import androidx.compose.ui.text.font.FontVariation\n','')
a=s.index('val NimboBodyFont =');b=s.index('/** Preview hierarchy',a)
body='val NimboBodyFont = FontFamily(\n'+',\n'.join(f'    Font(R.font.{names[i]}, FontWeight.{weights[i]})' for i in range(4))+'\n)\n'
body+='val NimboHeadingFont = FontFamily(\n'+',\n'.join(f'    Font(R.font.{names[i]}, FontWeight.{weights[i]})' for i in range(4,9))+'\n)\n\n'
write(p,s[:a]+body+s[b:])
