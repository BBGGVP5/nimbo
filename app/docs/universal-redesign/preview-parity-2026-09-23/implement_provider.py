from edit_helpers import *
p='app/src/main/java/com/danila/nimbo/ui/screens/SubscriptionDetailsDialog.kt'
s=read(p).replace('import androidx.compose.material.icons.filled.SupportAgent','import androidx.compose.material.icons.filled.SupportAgent\nimport androidx.compose.material.icons.filled.Dns\nimport androidx.compose.material.icons.filled.Refresh\nimport androidx.compose.foundation.background\nimport androidx.compose.foundation.shape.RoundedCornerShape\nimport androidx.compose.ui.platform.LocalDensity\nimport com.danila.nimbo.ui.LocalPreferencesManager\nimport com.danila.nimbo.ui.components.SubscriptionBrandLogo\nimport com.danila.nimbo.ui.components.NimboToolActions')
a=s.index('@Composable\ninternal fun SubscriptionDetailsDialog')
s=s[:a]+'''@Composable
internal fun SubscriptionDetailsDialog(profile: SubscriptionProfile, onDismiss: () -> Unit,
    onSupport: () -> Unit, onSite: () -> Unit) {
    val colors = LocalNebulaColors.current
    val preferences = LocalPreferencesManager.current
    val lastUpdate = preferences.getLastSubscriptionUpdateTime(profile.url)
    val updated = if (lastUpdate > 0) DateFormat.getTimeInstance(DateFormat.SHORT).format(Date(lastUpdate)) else t("Нет данных", "No data")
    NebulaMorphicDialog(onDismissRequest = onDismiss, title = t("О подписке", "About subscription"),
        confirmButtonText = null, cancelButtonText = null, onConfirm = onDismiss) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            if (preferences.showSubscriptionLogo && !profile.brandLogo.isNullOrBlank()) {
                SubscriptionBrandLogo(profile.brandLogo!!, profile.brandLogoCache, size = 51.dp)
            } else Box(Modifier.size(51.dp).background(colors.textPrimary, RoundedCornerShape(14.dp)), contentAlignment = Alignment.Center) {
                Text(profile.displayName.take(2).uppercase(), color = colors.background, style = MaterialTheme.typography.titleLarge)
            }
            Spacer(Modifier.width(13.dp))
            Column(Modifier.weight(1f)) {
                Text(profile.displayName, style = MaterialTheme.typography.titleLarge, color = colors.textPrimary)
                Text(profile.originalName?.takeIf { it.isNotBlank() && it != profile.displayName }
                    ?: t("Подписка", "Subscription"), style = MaterialTheme.typography.bodySmall, color = colors.textSecondary)
            }
        }
        Spacer(Modifier.height(6.dp))
        NimboToolActions(minCellDp = 120f) {
            ProviderFact(Icons.Default.SignalCellularAlt,
                if (profile.totalTraffic > 0) formatBytes((profile.totalTraffic - profile.usedTraffic).coerceAtLeast(0)) +
                    t(" из ", " of ") + formatBytes(profile.totalTraffic) else t("Без лимита", "Unlimited"),
                t("Доступный трафик", "Available traffic"), Modifier.weight(1f))
            ProviderFact(Icons.Default.CalendarMonth,
                if (profile.expireTime > 0) DateFormat.getDateInstance(DateFormat.MEDIUM).format(Date(profile.expireTime * 1000))
                else t("Не указан", "Not specified"), t("Срок действия", "Expiry"), Modifier.weight(1f))
            ProviderFact(Icons.Default.Dns, profile.servers.size.toString(), t("Серверы", "Servers"), Modifier.weight(1f))
            ProviderFact(Icons.Default.Refresh, updated, t("Последнее обновление", "Last updated"), Modifier.weight(1f))
        }
        HorizontalDivider(Modifier.padding(vertical = 8.dp), color = colors.divider)
        Text(t("Устройства: ", "Devices: ") + "${profile.deviceCount} / " +
            if (profile.deviceLimit > 0) profile.deviceLimit.toString() else "∞",
            style = MaterialTheme.typography.bodyMedium, color = colors.textSecondary)
        profile.username?.takeIf(String::isNotBlank)?.let {
            Text(t("Аккаунт: ", "Account: ") + it, style = MaterialTheme.typography.bodyMedium, color = colors.textSecondary)
        }
        Text(profile.announce?.trim()?.takeIf(String::isNotEmpty) ?: t("Описание отсутствует", "No description"),
            style = MaterialTheme.typography.bodyMedium, color = colors.textSecondary)
        HorizontalDivider(Modifier.padding(vertical = 8.dp), color = colors.divider)
        NimboToolActions {
            if (!profile.supportUrl.isNullOrBlank()) NimboAction(Icons.Default.SupportAgent, t("Поддержка", "Support"),
                onSupport, Modifier.weight(1f))
            if (!profile.websiteUrl.isNullOrBlank()) NimboAction(Icons.Default.Public, t("Сайт провайдера", "Provider website"),
                onSite, Modifier.weight(1f))
        }
    }
}

@Composable
private fun ProviderFact(icon: androidx.compose.ui.graphics.vector.ImageVector, value: String, label: String,
    modifier: Modifier = Modifier) {
    val colors = LocalNebulaColors.current
    Surface(modifier, shape = RoundedCornerShape(10.dp), color = colors.controlFill) {
        Column(Modifier.padding(13.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            Icon(icon, null, Modifier.size(17.dp), tint = colors.textSecondary)
            Text(value, style = MaterialTheme.typography.titleMedium, color = colors.textPrimary)
            Text(label, style = MaterialTheme.typography.bodySmall, color = colors.textSecondary)
        }
    }
}
'''
s='@file:OptIn(androidx.compose.foundation.layout.ExperimentalLayoutApi::class)\n\n'+s
write(p,s)
# Keep the modal title/close fixed while its body and actions scroll in short/IME windows.
p='app/src/main/java/com/danila/nimbo/ui/components/NebulaMorphicDialog.kt'
s=read(p).replace('Column(Modifier.verticalScroll(rememberScrollState()).padding(16.dp),','Column(Modifier.padding(16.dp),')
s=s.replace('                if (!description.isNullOrBlank()) Text(description, color = colors.textSecondary,','                HorizontalDivider(color = colors.divider)\n                Column(Modifier.weight(1f, fill = false).verticalScroll(rememberScrollState()),\n                    verticalArrangement = Arrangement.spacedBy(12.dp)) {\n                if (!description.isNullOrBlank()) Text(description, color = colors.textSecondary,')
s=s.replace('''                }
            }
        }
    }
}''','''                }
                }
            }
        }
    }
}''')
write(p,s)
