from pathlib import Path
root=Path.cwd()
ui=root/'shared/src/commonMain/kotlin/com/danila/nimbo/shared/ui'
def edit(p,fn):
 s=p.read_text(encoding='utf-8-sig'); t=fn(s); assert t!=s,str(p); p.write_text(t,encoding='utf-8')
# One production layout regardless of legacy host input.
p=ui/'NimboAppShell.kt'
def shell(s):
 s=s.replace('LocalNimboElementStyle provides NimboElementStyle.fromKey(state.elementStyle)', 'LocalNimboElementStyle provides NimboElementStyle.NIMBO_GLASS')
 s=s.replace('val appearance = state.appearance.normalized()', 'val appearance = state.appearance.normalized().copy(brightness = 1f, transparency = 0f, corners = 1f)')
 start=s.index('            // Ровно тот же фон')
 end=s.index('            AnimatedContent(',start)
 s=s[:start]+'            // Universal-v2 has one matte canvas; persisted legacy styles cannot replace it.\n            Box(Modifier.fillMaxSize().background(NimboPalette.Background))\n\n'+s[end:]
 start=s.index('            // Частицы рисуются')
 end=s.index('            // Сообщение висит',start)
 s=s[:start]+s[end:]
 return s
edit(p,shell)
edit(ui/'NimboSettingsScreen.kt',lambda s:s[:s.index('    SettingsSection("Оформление")')]+'''    SettingsSection("Движение") {
        AppearanceToggle("Анимация значков", state.navIconMotion) { actions.onSetAppearance("navIconMotion", it.toString()) }
    }
}

'''+s[s.index('private fun pingMethodTitle'):])
edit(ui/'NimboAppearanceControls.kt',lambda s:s[:s.index('    SettingsSection("Детали стиля")')]+s[s.index('    SettingsSection("Текст")'):])
edit(ui/'NimboUniversalComponents.kt',lambda s:s.replace('''        if (state.connectStyle == "compact") {
            NimboPrimaryAction(actionLabel, toggle, Modifier.fillMaxWidth().padding(horizontal = 24.dp), !state.connectionBusy, state.connectionIcon)
        } else {
''','''        run {
''').replace('"СОЕДИНЕНИЕ УСТАНОВЛЕНО"','"ЗАЩИЩЁННОЕ СОЕДИНЕНИЕ"'))
# iOS must neither load nor write the retired geometry/style preferences.
p=root/'shared/src/iosMain/kotlin/com/danila/nimbo/shared/ui/IosComposeController.kt'
def bridge(s):
 s=s.replace('    brightness = appearanceFloat("brightness", 1f),\n','').replace('    transparency = appearanceFloat("transparency", 0f),\n','').replace('    corners = appearanceFloat("corners", 1f),\n','')
 for key,expr in [('backgroundStyle','0'),('backgroundPalette','0'),('backgroundMotion','false'),('elementStyle','"glass"'),('connectStyle','"classic"'),('statusParticles','false')]:
  import re
  s=re.sub(rf'{key} = appearance(?:Int|Flag|Text)\("{key}", [^\n]+?\)',f'{key} = {expr}',s)
 s=s.replace('private fun applyAppearanceChange(key: String, value: String) {','''private fun applyAppearanceChange(key: String, value: String) {
    if (key !in setOf("themeMode", "accentHex", "textScale", "haptics", "navIconMotion",
            "showSpeedWidget", "showMemoryWidget", "serverSort", "favoritesFirst",
            "pingOnLaunch", "pingAfterRefresh", "refreshOnLaunch")) return''')
 s=s.replace('"brightness", "transparency", "corners", "textScale" -> {','"textScale" -> {')
 start=s.index('            val range = when (key)')
 end=s.index('            defaults.setDouble',start)
 s=s[:start]+'            val range = 0.85..1.25\n'+s[end:]
 s=s.replace('        "backgroundStyle", "backgroundPalette" ->\n            defaults.setInteger(value.toLongOrNull() ?: 0L, AppearanceDefaultsPrefix + key)\n','')
 s=s.replace('"elementStyle", "serverSort", "connectStyle", "themeMode", "accentHex"','"serverSort", "themeMode", "accentHex"')
 start=s.index('    // Нативная нижняя панель живёт вне Compose.')
 end=s.index('\n}',start)
 s=s[:start]+s[end:]
 return s
edit(p,bridge)
# Existing shared geometry preferences cannot affect future layouts either.
edit(ui/'NimboDesignSystem.kt',lambda s:s.replace(' * Стили интерфейса — те же, что на Android, с теми же названиями. Ключи\n * совпадают с андроидными индексами `ElementStyleMode`, поэтому смысл\n * сохранённого значения на обеих платформах одинаковый.', ' * Legacy style vocabulary retained for source compatibility. Production\n * NimboAppShell always provides the universal surface style.'))
# Native shell does not observe legacy style keys.
p=root/'iosApp/Nimbo/RootView.swift'
def rootview(s):
 a=s.index('    @State private var elementStyle'); b=s.index('    @State private var metricsRequestInFlight',a);s=s[:a]+s[b:]
 s=s.replace('            .ignoresSafeArea(.container, edges: .top)\n','').replace('NimboTabBar(selection: $selectedTab, elementStyle: elementStyle)','NimboTabBar(selection: $selectedTab)')
 a=s.index('            .onReceive(NotificationCenter.default.publisher(for: .nimboAppearanceChanged))'); b=s.index('\n    }',a);s=s[:a]+s[b:]
 return s
edit(p,rootview)
edit(root/'iosApp/Nimbo/LegacyComposeShell.swift',lambda s:s.replace('            .ignoresSafeArea(.container, edges: .top)\n','').replace('NimboTabBar(selection: $selectedTab, elementStyle: "glass")','NimboTabBar(selection: $selectedTab)'))
edit(root/'iosApp/Nimbo/NimboTabBar.swift',lambda s:s.replace('    // Retained bridge parameter; legacy decoration does not change universal chrome.\n    let elementStyle: String\n','').replace('    @AppStorage("com.nimbo.appearance.refraction") private var refraction = true\n','').replace(' || !refraction','').replace('selection == tab','selection.navigationTab == tab').replace('Text(selection.title)','Text(selection.navigationTab.title)').replace('private var selectedFill: Color {\n        guard let hex = customAccent else { return NimboNative.accent }','private var selectedFill: Color {\n        guard let hex = customAccent else { return NimboNative.ink.opacity(0.12) }').replace('guard let hex = customAccent else { return NimboNative.onAccent }','guard let hex = customAccent else { return NimboNative.ink }').replace('RoundedRectangle(cornerRadius: 18)','RoundedRectangle(cornerRadius: 28)').replace('RoundedRectangle(cornerRadius: 24)','RoundedRectangle(cornerRadius: 34)'))
# Backups use an explicit allowed list; old files are still readable.
p=root/'iosApp/Nimbo/NimboBackup.swift'
def backup(s):
 for key in ['backgroundStyle','backgroundPalette','backgroundMotion','elementStyle','brightness','transparency','corners','refraction','statusParticles','connectStyle']:
  s=s.replace(f'        "com.nimbo.appearance.{key}",\n','')
 return s.replace('"themeMode", "elementStyle", "connectStyle", "serverSort"','"themeMode", "serverSort"')
edit(p,backup)
p=root/'iosApp/Nimbo/NimboSyncEngine.swift'
def sync(s):
 s=s.replace('uiStyle: defaults.string(forKey: "com.nimbo.appearance.elementStyle") ?? "glass",','uiStyle: "glass", // Compatibility field; the interface has a single composition.')
 s=s.replace('?? "75A7FF"','?? "E8E8E8"')
 s=s.replace('panelBrightness: Int(((defaults.object(forKey: "com.nimbo.appearance.brightness") as? NSNumber)?.doubleValue ?? 1) * 100),','panelBrightness: 100,').replace('transparency: Int(defaults.double(forKey: "com.nimbo.appearance.transparency") * 100),','transparency: 0,').replace('rounding: Int(((defaults.object(forKey: "com.nimbo.appearance.corners") as? NSNumber)?.doubleValue ?? 1) * 100),','rounding: 100,')
 a=s.index('            // Стили именуются');b=s.index('            if ["system"',a);s=s[:a]+'            // Keep theme and color; incoming legacy layout fields are ignored.\n'+s[b:]
 s='\n'.join(line for line in s.split('\n') if not ('defaults.set' in line and any(x in line for x in ['appearance.panelBrightness','appearance.transparency','appearance.rounding'])))
 return s
edit(p,sync)
