package com.danila.nimbo.ui.screens

import androidx.compose.foundation.layout.*
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Public
import androidx.compose.material.icons.filled.SignalCellularAlt
import androidx.compose.material.icons.filled.CalendarMonth
import androidx.compose.ui.Alignment
import androidx.compose.material.icons.filled.SupportAgent
import androidx.compose.material3.*
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import com.danila.nimbo.ui.components.NebulaMorphicDialog
import com.danila.nimbo.ui.components.NimboAction
import com.danila.nimbo.ui.i18n.t
import com.danila.nimbo.ui.theme.LocalNebulaColors
import com.danila.nimbo.utils.formatBytes
import java.text.DateFormat
import java.util.Date

@OptIn(ExperimentalLayoutApi::class)
@Composable
internal fun SubscriptionQuotaSummary(profile: SubscriptionProfile) {
    val colors = LocalNebulaColors.current
    Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
        FlowRow(horizontalArrangement = Arrangement.spacedBy(14.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(5.dp)) {
                Icon(Icons.Default.SignalCellularAlt, null, Modifier.size(14.dp), tint = colors.textSecondary)
                Text(if (profile.totalTraffic > 0)
                    formatBytes((profile.totalTraffic - profile.usedTraffic).coerceAtLeast(0)) + t(" осталось", " remaining")
                    else t("Без лимита", "Unlimited"), style = MaterialTheme.typography.labelSmall, color = colors.textSecondary)
            }
            if (profile.expireTime > 0) Row(verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(5.dp)) {
                Icon(Icons.Default.CalendarMonth, null, Modifier.size(14.dp), tint = colors.textSecondary)
                Text(t("До ", "Until ") + DateFormat.getDateInstance(DateFormat.MEDIUM).format(Date(profile.expireTime * 1000)),
                    style = MaterialTheme.typography.labelSmall, color = colors.textSecondary)
            }
        }
        if (profile.totalTraffic > 0) LinearProgressIndicator(
            progress = { (profile.usedTraffic.toFloat() / profile.totalTraffic).coerceIn(0f, 1f) },
            modifier = Modifier.fillMaxWidth().height(2.dp), color = colors.accent, trackColor = colors.controlFill)
        else HorizontalDivider(color = colors.divider)
    }
}

@Composable
internal fun SubscriptionDetailsDialog(profile: SubscriptionProfile, onDismiss: () -> Unit,
    onSupport: () -> Unit, onSite: () -> Unit) {
    val colors = LocalNebulaColors.current
    NebulaMorphicDialog(onDismissRequest = onDismiss, title = profile.displayName,
        confirmButtonText = t("Готово", "Done"), cancelButtonText = null, onConfirm = onDismiss) {
        Text(t("Информация о подписке", "Subscription information"), style = MaterialTheme.typography.titleMedium,
            fontWeight = FontWeight.SemiBold, color = colors.textPrimary)
        Spacer(Modifier.height(12.dp))
        SubscriptionQuotaSummary(profile)
        Text(t("Использовано: ", "Used: ") + formatBytes(profile.usedTraffic),
            color = colors.textSecondary, modifier = Modifier.padding(top = 8.dp))
        Text(t("Устройства: ", "Devices: ") + "${profile.deviceCount} / " +
            if (profile.deviceLimit > 0) profile.deviceLimit.toString() else "∞", color = colors.textSecondary)
        profile.originalName?.takeIf { it.isNotBlank() && it != profile.displayName }?.let {
            Text(t("Провайдер: ", "Provider: ") + it, color = colors.textSecondary)
        }
        profile.username?.takeIf(String::isNotBlank)?.let {
            Text(t("Аккаунт: ", "Account: ") + it, color = colors.textSecondary)
        }
        HorizontalDivider(Modifier.padding(vertical = 16.dp), color = colors.divider)
        Text(t("Описание", "Description"), style = MaterialTheme.typography.titleSmall, color = colors.textPrimary)
        Text(profile.announce?.trim()?.takeIf(String::isNotEmpty) ?: t("Описание отсутствует", "No description"),
            color = colors.textSecondary, modifier = Modifier.padding(top = 8.dp))
        if (!profile.supportUrl.isNullOrBlank()) NimboAction(Icons.Default.SupportAgent, t("Поддержка", "Support"),
            onSupport, Modifier.fillMaxWidth().padding(top = 16.dp))
        if (!profile.websiteUrl.isNullOrBlank()) NimboAction(Icons.Default.Public, t("Сайт провайдера", "Provider website"),
            onSite, Modifier.fillMaxWidth().padding(top = 8.dp))
    }
}
