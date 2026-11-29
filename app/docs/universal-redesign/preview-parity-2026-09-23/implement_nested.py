from edit_helpers import *
p='app/src/main/java/com/danila/nimbo/ui/screens/NimboMiniApp.kt';s=read(p)
s=s.replace('import androidx.compose.material.icons.filled.Layers','import androidx.compose.material.icons.filled.Article\nimport androidx.compose.material.icons.filled.NetworkCheck\nimport androidx.compose.material.icons.filled.Policy\nimport androidx.compose.material.icons.filled.Route\nimport androidx.compose.material.icons.filled.Layers')
s=s.replace('''MiniDestination.AppAccess -> AppProxySettingsScreen(
                    onNavigateBack = { navigateBackInMiniApp() },
                    showBack = false''','''MiniDestination.AppAccess -> AppProxySettingsScreen(
                    onNavigateBack = { navigateBackInMiniApp() },
                    showBack = true''')
s=s.replace('val selected = destination == target\n                Surface', 'val selected = destination == target || (target == MiniDestination.Settings && destination == MiniDestination.AppAccess)\n                Surface')
# List header actions wrap rather than competing with a provider name at large text sizes.
s=s.replace('''            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                NimboAction(Icons.Default.SignalCellularAlt, t("Пинг", "Ping"), onPingAll, Modifier.weight(1f), isPinging)
                NimboAction(Icons.Default.Refresh, t("Обновить", "Refresh"), onRefresh, Modifier.weight(1f), profile.isLoading)
            }''','''            androidx.compose.foundation.layout.FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp),
                verticalArrangement = Arrangement.spacedBy(8.dp)) {
                NimboAction(Icons.Default.SignalCellularAlt, t("Пинг", "Ping"), onPingAll, busy = isPinging)
                NimboAction(Icons.Default.Refresh, t("Обновить", "Refresh"), onRefresh, busy = profile.isLoading)
            }''')
# The activity tab needs a scroll tail past the floating bar.
write(p,s)
p='app/src/main/java/com/danila/nimbo/ui/screens/NetworkIntelligenceScreen.kt';s=read(p)
s=s.replace('title = loc("Соединения", "Connections")', 'title = loc("Активность", "Activity")')
# Make the entire scaffold tail account for navigation for all scaffold users.
write(p,s)
p='app/src/main/java/com/danila/nimbo/ui/screens/NimboMiniApp.kt';s=read(p)
s=s.replace('.padding(top = 8.dp, bottom = 16.dp), content = content)', '.padding(top = 8.dp, bottom = LocalFloatingNavHeight.current + 16.dp), content = content)')
s=s.replace('                Spacer(Modifier.height(LocalFloatingNavHeight.current))\n', '')
write(p,s)
p='app/src/main/java/com/danila/nimbo/ui/screens/CrossPlatformSyncScreen.kt';s=read(p)
a=s.index('        item {\n            Row(verticalAlignment',s.index('    LazyColumn('));b=s.index('        if (pairedDevices.isNotEmpty())',a)
s=s[:a]+'''        item {
            NimboSubPageHeader(t("Синхронизация", "Sync"),
                t("Телефоны и компьютеры Nimbo", "Nimbo phones and computers"), onBack)
        }

'''+s[b:]
s=s.replace('Тема, акцент, стекло и скругления', 'Тема и акцентный цвет').replace('Theme, accent, glass and rounding', 'Theme and accent color')
write(p,s)
p='app/src/main/java/com/danila/nimbo/ui/screens/UpdateScreen.kt';s=read(p)
s=section(s,'private fun NimboUpdateButton(', '@Composable\nprivate fun SystemInfoBlock', '''private fun NimboUpdateButton(label: String, icon: androidx.compose.ui.graphics.vector.ImageVector,
    primary: Boolean, enabled: Boolean, onClick: () -> Unit) {
    val colors = LocalNebulaColors.current
    val fill = if (primary) colors.accent else colors.controlFill
    Button(onClick, modifier = Modifier.fillMaxWidth().heightIn(min = 48.dp), enabled = enabled,
        shape = RoundedCornerShape(9.dp),
        colors = ButtonDefaults.buttonColors(containerColor = fill,
            contentColor = if (primary) contrastingLabel(fill) else colors.textPrimary)) {
        Icon(icon, null, Modifier.size(18.dp))
        Spacer(Modifier.width(8.dp))
        Text(label, style = MaterialTheme.typography.labelLarge)
    }
}
''')
# Remove an unconstrained fillMaxSize child inside a wrap-content update card.
s=s.replace('            UpdateStatusBackdrop(isChecking = isChecking, hasUpdate = hasUpdate)\n','')
s=s.replace('modifier = Modifier.padding(top = 2.dp),\n                        maxLines = 1','modifier = Modifier.padding(top = 2.dp)')
write(p,s)
p='app/src/main/java/com/danila/nimbo/ui/screens/AppProxySettingsScreen.kt';s=read(p)
a=s.index('            Row(verticalAlignment = Alignment.CenterVertically) {',s.index('    PullToRefreshBox('));b=s.index('            Spacer(Modifier.height(16.dp))',a)
s=s[:a]+'''            NimboSubPageHeader(t("Маршрутизация по приложениям", "App routing"), onBack = onNavigateBack)

'''+s[b:]
write(p,s)
p='app/src/main/java/com/danila/nimbo/ui/screens/LogsScreen.kt';s=read(p)
a=s.index('        Row(\n',s.index('    Column(\n        modifier = Modifier\n            .fillMaxSize()'));b=s.index('        Column(\n',a)
s=s[:a]+'''        NimboSubPageHeader(t("Журнал", "Logs"), onBack = onNavigateBack)

'''+s[b:]
write(p,s)
