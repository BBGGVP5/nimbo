from edit_helpers import *
p='app/src/main/java/com/danila/nimbo/ui/components/UniversalPrimitives.kt'
s=read(p)
s='@file:OptIn(androidx.compose.foundation.layout.ExperimentalLayoutApi::class)\n\n'+s
s=s.replace('import androidx.compose.runtime.Composable','import androidx.compose.runtime.getValue\nimport androidx.compose.material.icons.filled.Add\nimport androidx.compose.material.icons.filled.DarkMode\nimport androidx.compose.material.icons.filled.LightMode\nimport androidx.compose.ui.unit.sp\nimport com.danila.nimbo.BuildConfig\nimport com.danila.nimbo.ui.LocalPreferencesManager\nimport com.danila.nimbo.ui.theme.NimboHeadingFont\nimport androidx.compose.runtime.Composable')
s+='''
val LocalNimboImportAction = compositionLocalOf<(() -> Unit)?> { null }

@Composable
fun NimboBrandHeader(onImport: (() -> Unit)? = LocalNimboImportAction.current) {
    val colors = LocalNebulaColors.current
    val preferences = LocalPreferencesManager.current
    Row(Modifier.fillMaxWidth().padding(vertical = 6.dp), verticalAlignment = Alignment.CenterVertically) {
        FlowRow(Modifier.weight(1f), horizontalArrangement = Arrangement.spacedBy(8.dp),
            verticalArrangement = Arrangement.Center) {
            Text("nimbo", fontFamily = NimboHeadingFont, fontSize = 28.sp,
                fontWeight = FontWeight.ExtraBold, letterSpacing = (-1).sp, color = colors.textPrimary)
            Text("v${BuildConfig.VERSION_NAME}", style = MaterialTheme.typography.labelSmall,
                color = colors.textSecondary, modifier = Modifier.align(Alignment.CenterVertically))
        }
        Surface(onClick = { preferences.themeMode = if (colors.isLight) 2 else 1 },
            modifier = Modifier.size(48.dp), shape = CircleShape, color = colors.panelFill,
            border = BorderStroke(1.dp, colors.panelBorder)) {
            Box(contentAlignment = Alignment.Center) {
                Icon(if (colors.isLight) Icons.Default.DarkMode else Icons.Default.LightMode,
                    t("Переключить тему", "Toggle theme"), Modifier.size(20.dp), tint = colors.textPrimary)
            }
        }
        if (onImport != null) {
            Spacer(Modifier.width(8.dp))
            Surface(onClick = onImport, modifier = Modifier.size(48.dp), shape = CircleShape,
                color = colors.panelFill, border = BorderStroke(1.dp, colors.panelBorder)) {
                Box(contentAlignment = Alignment.Center) {
                    Icon(Icons.Default.Add, t("Добавить подписку", "Add subscription"), Modifier.size(22.dp), tint = colors.textPrimary)
                }
            }
        }
    }
}
'''
write(p,s)
p='app/src/main/java/com/danila/nimbo/ui/screens/NimboMiniApp.kt'
s=read(p)
s=s.replace('CompositionLocalProvider(LocalNetworkEdgeBurstEmitter provides edgeBurstEmitter, LocalFloatingNavHeight provides floatingNavHeight)', 'CompositionLocalProvider(com.danila.nimbo.ui.components.LocalNimboImportAction provides onNeedSubscriptionRemembered, LocalNetworkEdgeBurstEmitter provides edgeBurstEmitter, LocalFloatingNavHeight provides floatingNavHeight)')
a=s.index('        Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically)',s.index('private fun NimboHomeScreen(')); b=s.index('        Spacer(Modifier.height(24.dp))',a)
s=s[:a]+'        com.danila.nimbo.ui.components.NimboBrandHeader(onNeedSubscription)\n'+s[b:]
a=s.index('        Text(t("Настройки", "Settings"),', s.index('private fun NimboSettingsScreen('))
s=s[:a]+'        com.danila.nimbo.ui.components.NimboBrandHeader()\n        Spacer(Modifier.height(20.dp))\n'+s[a:]
a=s.index('    Column(Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 8.dp))',s.index('internal fun NimboSubPageHeader('))
s=s[:a]+s[a:].replace('''    Column(Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 8.dp)) {
        Row''','''    Column(Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 8.dp)) {
        com.danila.nimbo.ui.components.NimboBrandHeader()
        Row''',1)
# Replace legacy import chrome, retain its existing launchers and validation callbacks.
a=s.index('    Dialog(\n',s.index('private fun NimboAddSubscriptionDialog(')); b=s.index('@Composable\nprivate fun AddDialogMethodTile',a)
s=s[:a]+'''    com.danila.nimbo.ui.components.NebulaMorphicDialog(
        onDismissRequest = onDismiss, title = t("Добавить профиль", "Add profile"),
        description = t("Подписка или отдельный сервер", "Subscription or a single server"),
        confirmButtonText = null, cancelButtonText = null, onConfirm = { onAdd(url.trim()) }
    ) {
        OutlinedTextField(value = url, onValueChange = { url = it }, modifier = Modifier.fillMaxWidth(),
            label = { Text(t("Ссылка или конфигурация", "Link or configuration")) },
            placeholder = { Text("https://… / vless://…") },
            shape = RoundedCornerShape(10.dp), minLines = 2, maxLines = 5)
        Button(onClick = { onAdd(url.trim()) }, enabled = url.isNotBlank(),
            modifier = Modifier.fillMaxWidth().heightIn(min = 48.dp), shape = RoundedCornerShape(9.dp)) {
            Text(t("Импортировать", "Import"))
        }
        HorizontalDivider(color = nebulaColors.divider)
        com.danila.nimbo.ui.components.NimboToolActions(minCellDp = 120f) {
            NimboAction(Icons.Default.ContentPaste, t("Буфер", "Clipboard"), ::pasteFromClipboard, Modifier.weight(1f))
            NimboAction(Icons.Default.FolderOpen, t("Файл", "File"),
                { fileLauncher.launch(arrayOf("text/*", "application/json", "application/octet-stream", "*/*")) }, Modifier.weight(1f))
            NimboAction(Icons.Default.QrCodeScanner, t("QR-код", "QR code"), onQr, Modifier.weight(1f))
        }
    }
}

'''+s[b:]
# Language options use the same radio list as appearance and ping.
a=s.index('private fun LanguageRow('); b=s.index('@Composable\nprivate fun NimboAboutScreen',a)
s=s[:a]+'''private fun LanguageRow(title: String, subtitle: String, flag: String?, selected: Boolean, onClick: () -> Unit) {
    NimboPanel(Modifier.fillMaxWidth()) {
        com.danila.nimbo.ui.components.NimboChoiceRow(title, selected, onClick, subtitle, divider = false)
    }
}

'''+s[b:]
write(p,s)
# Secondary legacy navigation screens use the same unboxed heading.
p='app/src/main/java/com/danila/nimbo/ui/components/GlassHeader.kt'
write(p,'''package com.danila.nimbo.ui.components

import androidx.compose.foundation.layout.*
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material3.*
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.unit.dp
import com.danila.nimbo.ui.i18n.t
import com.danila.nimbo.ui.theme.LocalNebulaColors

@Composable
fun GlassHeader(title: String, icon: ImageVector, iconColor: Color, subtitle: String? = null,
    onBack: (() -> Unit)? = null, actions: @Composable (RowScope.() -> Unit)? = null, bordered: Boolean = true) {
    val colors = LocalNebulaColors.current
    Column(Modifier.fillMaxWidth().statusBarsPadding().padding(horizontal = 16.dp, vertical = 8.dp)) {
        NimboBrandHeader()
        Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
            if (onBack != null) TextButton(onBack, contentPadding = PaddingValues(0.dp)) {
                Icon(Icons.AutoMirrored.Filled.ArrowBack, null, Modifier.size(18.dp))
                Spacer(Modifier.width(8.dp))
                Text(t("Назад", "Back"), style = MaterialTheme.typography.bodySmall)
            }
            Spacer(Modifier.weight(1f))
            actions?.invoke(this)
        }
        Text(title, style = MaterialTheme.typography.headlineMedium, color = colors.textPrimary)
        if (!subtitle.isNullOrBlank()) Text(subtitle, style = MaterialTheme.typography.bodySmall,
            color = colors.textSecondary, modifier = Modifier.padding(top = 6.dp))
        Spacer(Modifier.height(12.dp))
    }
}
''')
