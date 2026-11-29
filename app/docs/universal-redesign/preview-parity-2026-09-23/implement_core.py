from edit_helpers import *
p='app/src/main/java/com/danila/nimbo/ui/screens/NimboMiniApp.kt'
s=read(p)
s=section(s,'private fun ColumnScope.ThemeSettingsSection(', '@Composable\nprivate fun ColumnScope.AppearanceSectionHeader', '''private fun ColumnScope.ThemeSettingsSection(
    preferencesManager: PreferencesManager,
    onAppIconClick: () -> Unit
) {
    UniversalAppearanceContent(preferencesManager, onAppIconClick)
}
''')
s=s.replace('private fun CustomThemeColorDialog(', 'internal fun CustomThemeColorDialog(')
s=section(s,'private fun NimboBackdrop()', '@Composable\nprivate fun MaterialYouEmojiLayer', '''private fun NimboBackdrop() {
    Box(Modifier.fillMaxSize().background(LocalNebulaColors.current.background))
}
''')
s=s.replace('    val connectButtonStyle by preferencesManager.connectButtonStyleState\n','')
s=s.replace('onConnectToggle, modifier = if (connectButtonStyle == 1) Modifier.fillMaxWidth() else Modifier,\n            compact = connectButtonStyle == 1, statusText = instruction)', 'onConnectToggle, statusText = instruction)')
s=s.replace('Text("nimbo", fontSize = 28.sp, fontWeight = FontWeight.SemiBold,','Text("nimbo", fontFamily = com.danila.nimbo.ui.theme.NimboHeadingFont, fontSize = 28.sp, fontWeight = FontWeight.ExtraBold,')
s=s.replace('Row(Modifier.weight(1f), verticalAlignment = Alignment.CenterVertically,\n                horizontalArrangement = Arrangement.spacedBy(8.dp)) {\n                Text("nimbo"', 'androidx.compose.foundation.layout.FlowRow(Modifier.weight(1f),\n                horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.Center) {\n                Text("nimbo"')
s=s.replace('}, fontSize = 25.sp, fontWeight = FontWeight.SemiBold, letterSpacing = (-0.7).sp,','}, fontFamily = com.danila.nimbo.ui.theme.NimboHeadingFont, fontSize = 25.sp, fontWeight = FontWeight.SemiBold, letterSpacing = (-0.7).sp,')
s=s.replace('''            SubscriptionOverviewPanel(onSelectServer, mainViewModel, preferencesManager, profile,
                selectedServer, onOpenProfiles, { onOpenServers(true) }, { onRefreshProfile(profile.url) },
                { onOpenSupport(profile) }, { onOpenSite(profile) })''','''            profiles.forEachIndexed { index, subscription ->
                if (index > 0) Spacer(Modifier.height(10.dp))
                SubscriptionOverviewPanel(onSelectServer, mainViewModel, preferencesManager, subscription,
                    selectedServer, onOpenProfiles, { onOpenServers(true) }, { onRefreshProfile(subscription.url) },
                    { onOpenSupport(subscription) }, { onOpenSite(subscription) })
            }''')
s=s.replace('''                    SettingsRow(Icons.Default.Dns, serverUiTitle(preferencesManager, server),
                        technicalServerSubtitle(server), { onSelectServer(server) })''','''                    val pingDisplayMode by preferencesManager.pingDisplayModeState
                    com.danila.nimbo.ui.components.NimboSubscriptionServerRow(
                        title = serverUiTitle(preferencesManager, server),
                        subtitle = technicalServerSubtitle(server),
                        selected = selectedServer?.matchesSelection(server) == true,
                        onClick = { onSelectServer(server) },
                        latency = { PingValueContent(server.ping ?: -1, pingDisplayMode, colors.textSecondary) }
                    )''')
# The preview's third destination is Activity. Application routing remains in Settings.
s=s.replace('Triple(MiniDestination.AppAccess, Icons.Default.Apps, t("Приложения", "Apps"))','Triple(MiniDestination.Connections, Icons.Default.ShowChart, t("Активность", "Activity"))')
s=s.replace('destination == MiniDestination.AppAccess ||\n            destination == MiniDestination.Settings','destination == MiniDestination.AppAccess ||\n            destination == MiniDestination.Connections ||\n            destination == MiniDestination.Settings')
s=s.replace('val edgeBurstAnimationsEnabled = LocalBackgroundAnimationEnabled.current && statusParticlesEnabled', 'val edgeBurstAnimationsEnabled = false')
write(p,s)
p='app/src/main/java/com/danila/nimbo/ui/screens/AppearanceSettingsScreen.kt'
write(p,'''package com.danila.nimbo.ui.screens

import androidx.compose.runtime.Composable
import com.danila.nimbo.ui.LocalPreferencesManager
import com.danila.nimbo.ui.i18n.t

/** Both navigation entry points render the same production appearance controls. */
@Composable
fun AppearanceSettingsScreen(onNavigateBack: () -> Unit, onNavigateToAppIconSettings: () -> Unit) {
    NimboSubPageScaffold(t("Внешний вид", "Appearance"), onBack = onNavigateBack) {
        UniversalAppearanceContent(LocalPreferencesManager.current, onNavigateToAppIconSettings)
    }
}
''')
p='app/src/main/java/com/danila/nimbo/ui/theme/Theme.kt'
s=read(p).replace('val backgroundMode = backgroundStyleModeForIndex(backgroundStyle)', 'val backgroundMode = BackgroundStyleMode.NONE').replace('val elementMode = ElementStyleMode.fromPersistedValue(elementStyle)', 'val elementMode = ElementStyleMode.SIGNAL')
s=s.replace('LocalGlobalBlurRadius provides globalBlur', 'LocalGlobalBlurRadius provides 0f')
s=s.replace('globalCorners * if (elementMode == ElementStyleMode.MANGA) 0.12f else 1f', '1f')
a=s.index('            typography = if (elementMode == ElementStyleMode.SIGNAL')
b=s.index('            shapes =',a)
s=s[:a]+'            typography = universalTypography(textScale),\n'+s[b:]
write(p,s)
