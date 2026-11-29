from edit_helpers import *
p='app/src/main/java/com/danila/nimbo/ui/components/UniversalPrimitives.kt'
s=read(p).replace('RoundedCornerShape(18.dp), color = colors.panelFill','RoundedCornerShape(15.dp), color = colors.panelFill').replace('shape = RoundedCornerShape(12.dp), border = BorderStroke(1.dp, colors.panelBorder),','shape = RoundedCornerShape(9.dp), border = BorderStroke(1.dp, colors.panelBorder),')
s+='''
/** Full-width choices grow with text; the row owns a single accessible radio target. */
@Composable
fun NimboChoiceRow(title: String, selected: Boolean, onClick: () -> Unit,
    subtitle: String? = null, divider: Boolean = true, leading: (@Composable () -> Unit)? = null) {
    val colors = LocalNebulaColors.current
    Column {
        Surface(onClick = onClick, color = if (selected) colors.controlFill else Color.Transparent,
            modifier = Modifier.fillMaxWidth().heightIn(min = 60.dp).semantics {
                this.selected = selected
                role = Role.RadioButton
            }) {
            Row(Modifier.padding(horizontal = 14.dp, vertical = 12.dp), verticalAlignment = Alignment.CenterVertically) {
                if (leading != null) { leading(); Spacer(Modifier.width(10.dp)) }
                Column(Modifier.weight(1f)) {
                    Text(title, style = MaterialTheme.typography.titleSmall, color = colors.textPrimary)
                    if (!subtitle.isNullOrBlank()) Text(subtitle, style = MaterialTheme.typography.bodySmall,
                        color = colors.textSecondary, modifier = Modifier.padding(top = 4.dp))
                }
                Spacer(Modifier.width(8.dp))
                RadioButton(selected, onClick = null)
            }
        }
        if (divider) HorizontalDivider(color = colors.divider)
    }
}

/** Preview accordion server row: selection and latency in one compact, wrapping row. */
@Composable
fun NimboSubscriptionServerRow(title: String, subtitle: String, selected: Boolean,
    onClick: () -> Unit, latency: @Composable () -> Unit) {
    val colors = LocalNebulaColors.current
    Surface(onClick = onClick, shape = RoundedCornerShape(9.dp),
        color = if (selected) colors.controlFill else Color.Transparent,
        modifier = Modifier.fillMaxWidth().heightIn(min = 57.dp).semantics { this.selected = selected }) {
        Row(Modifier.padding(horizontal = 8.dp, vertical = 10.dp), verticalAlignment = Alignment.CenterVertically) {
            Icon(androidx.compose.material.icons.Icons.Default.SignalCellularAlt, null,
                Modifier.size(20.dp), tint = colors.textSecondary)
            Spacer(Modifier.width(10.dp))
            Column(Modifier.weight(1f)) {
                Text(title, style = MaterialTheme.typography.titleSmall, color = colors.textPrimary)
                Text(subtitle, style = MaterialTheme.typography.bodySmall, color = colors.textSecondary)
            }
            Spacer(Modifier.width(8.dp))
            Column(horizontalAlignment = Alignment.End) {
                latency()
                if (selected) Text(t("Выбран", "Selected"), style = MaterialTheme.typography.labelSmall, color = colors.textSecondary)
            }
        }
    }
}
'''
write(p,s)
# Native settings rows are the same geometry on every nested page.
p='app/src/main/java/com/danila/nimbo/ui/components/SettingsComponents.kt'
s=read(p)
a=s.index('@Composable\nfun SettingsSwitch('); b=s.index('@Composable\nfun NebulaInputField(',a)
s=s[:a]+'''@Composable
private fun SettingsEntry(icon: ImageVector, title: String, subtitle: String?,
    onClick: (() -> Unit)? = null, enabled: Boolean = true, trailing: @Composable () -> Unit = {}) {
    val colors = LocalNebulaColors.current
    Row(Modifier.fillMaxWidth().heightIn(min = 64.dp)
        .then(if (onClick != null) Modifier.clickable(enabled = enabled, onClick = onClick) else Modifier)
        .padding(horizontal = 14.dp, vertical = 12.dp), verticalAlignment = Alignment.CenterVertically) {
        Box(Modifier.size(34.dp).background(colors.controlFill, RoundedCornerShape(9.dp)), contentAlignment = Alignment.Center) {
            Icon(icon, null, Modifier.size(18.dp), tint = colors.textSecondary)
        }
        Spacer(Modifier.width(12.dp))
        Column(Modifier.weight(1f)) {
            Text(title, style = MaterialTheme.typography.titleSmall,
                color = if (enabled) colors.textPrimary else colors.textSecondary)
            if (!subtitle.isNullOrBlank()) Text(subtitle, style = MaterialTheme.typography.bodySmall,
                color = colors.textSecondary, modifier = Modifier.padding(top = 4.dp))
        }
        Spacer(Modifier.width(8.dp))
        trailing()
    }
}

@Composable
fun SettingsSwitch(icon: ImageVector, title: String, subtitle: String, checked: Boolean,
    enabled: Boolean = true, onCheckedChange: (Boolean) -> Unit) {
    SettingsEntry(icon, title, subtitle, enabled = enabled) {
        Switch(checked, onCheckedChange, enabled = enabled,
            modifier = Modifier.semantics { contentDescription = title })
    }
}

@Composable
fun SettingsItem(icon: ImageVector, title: String, subtitle: String) {
    SettingsEntry(icon, title, subtitle)
}

@Composable
fun SettingsNavigationItem(icon: ImageVector, title: String, subtitle: String, onClick: () -> Unit) {
    SettingsEntry(icon, title, subtitle, onClick) {
        Icon(Icons.AutoMirrored.Filled.KeyboardArrowRight, null, Modifier.size(18.dp), tint = LocalNebulaColors.current.textSecondary)
    }
}

@Composable
fun SettingsLinkItem(icon: ImageVector, title: String, onClick: () -> Unit) {
    SettingsEntry(icon, title, null, onClick) {
        Icon(Icons.AutoMirrored.Filled.OpenInNew, null, Modifier.size(18.dp), tint = LocalNebulaColors.current.textSecondary)
    }
}

'''+s[b:]
s=s.replace('import androidx.compose.ui.Alignment','import androidx.compose.ui.semantics.semantics\nimport androidx.compose.ui.semantics.contentDescription\nimport androidx.compose.ui.Alignment')
write(p,s)
