from edit_helpers import *
from urllib.request import urlopen
base='https://raw.githubusercontent.com/google/fonts/main/ofl/'
for name,filename in [('golostext','GolosText%5Bwght%5D.ttf'),('manrope','Manrope%5Bwght%5D.ttf')]:
 p=ROOT/f'app/src/main/res/font/{name}.ttf'; p.parent.mkdir(parents=True,exist_ok=True)
 data=urlopen(base+name+'/'+filename,timeout=30).read()
 assert data[:4] in (b'\x00\x01\x00\x00',b'OTTO')
 p.write_bytes(data)
 license=urlopen(base+name+'/OFL.txt',timeout=30).read().decode()
 write(f'app/src/main/assets/font-licenses/{name}-OFL.txt',license)
 print(name,len(data))
p='app/src/main/java/com/danila/nimbo/ui/theme/Type.kt'
s=read(p)
s=s.replace('import androidx.compose.ui.text.font.FontFamily','import androidx.compose.ui.text.font.Font\nimport androidx.compose.ui.text.font.FontVariation\nimport com.danila.nimbo.R\nimport androidx.compose.ui.text.font.FontFamily')
s+='''
// Bundled with OFL licenses. No runtime font download and no locale-dependent fallback for Cyrillic.
val NimboBodyFont = FontFamily(
    Font(R.font.golostext, FontWeight.Normal, variationSettings = FontVariation.Settings(FontVariation.weight(400))),
    Font(R.font.golostext, FontWeight.Medium, variationSettings = FontVariation.Settings(FontVariation.weight(500))),
    Font(R.font.golostext, FontWeight.SemiBold, variationSettings = FontVariation.Settings(FontVariation.weight(600))),
    Font(R.font.golostext, FontWeight.Bold, variationSettings = FontVariation.Settings(FontVariation.weight(700)))
)
val NimboHeadingFont = FontFamily(
    Font(R.font.manrope, FontWeight.Normal, variationSettings = FontVariation.Settings(FontVariation.weight(400))),
    Font(R.font.manrope, FontWeight.Medium, variationSettings = FontVariation.Settings(FontVariation.weight(500))),
    Font(R.font.manrope, FontWeight.SemiBold, variationSettings = FontVariation.Settings(FontVariation.weight(600))),
    Font(R.font.manrope, FontWeight.Bold, variationSettings = FontVariation.Settings(FontVariation.weight(700))),
    Font(R.font.manrope, FontWeight.ExtraBold, variationSettings = FontVariation.Settings(FontVariation.weight(800)))
)

/** Preview hierarchy, scaled by the app preference and then by Android's font scale. */
fun universalTypography(scale: Float): Typography {
    fun body(size: Int, line: Int, weight: FontWeight = FontWeight.Normal) = TextStyle(
        fontFamily = NimboBodyFont, fontWeight = weight, fontSize = size.sp, lineHeight = line.sp,
        letterSpacing = 0.sp).scaledBy(scale)
    fun heading(size: Int, line: Int) = TextStyle(fontFamily = NimboHeadingFont,
        fontWeight = FontWeight.SemiBold, fontSize = size.sp, lineHeight = line.sp,
        letterSpacing = (-0.7).sp).scaledBy(scale)
    return Typography(
        displayLarge = heading(40, 48), displayMedium = heading(34, 42), displaySmall = heading(30, 38),
        headlineLarge = heading(28, 36), headlineMedium = heading(25, 33), headlineSmall = heading(22, 30),
        titleLarge = heading(20, 28), titleMedium = body(14, 21, FontWeight.Medium),
        titleSmall = body(13, 19, FontWeight.Medium), bodyLarge = body(14, 21),
        bodyMedium = body(12, 19), bodySmall = body(11, 17), labelLarge = body(12, 18, FontWeight.Medium),
        labelMedium = body(11, 16), labelSmall = body(10, 15)
    )
}
'''
write(p,s)
p='app/src/main/java/com/danila/nimbo/ui/theme/UniversalTheme.kt'
s=read(p).replace('0xFFF5F4F1','0xFFF6F6F2').replace('0xFFEEEDE9','0xFFEEEFEA').replace('0xFF202020','0xFF272C27').replace('0xFFDEDEDB','0xFFE0E4DC')
write(p,s)
