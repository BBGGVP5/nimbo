package com.danila.nimbo.ui.components

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.border
import androidx.compose.ui.draw.rotate
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.KeyboardArrowDown
import androidx.compose.material.icons.filled.Info
import androidx.compose.material.icons.filled.PowerSettingsNew
import androidx.compose.material.icons.filled.MoreVert
import androidx.compose.material.icons.filled.Star
import androidx.compose.material.icons.filled.StarBorder
import androidx.compose.material.icons.filled.SignalCellularAlt
import androidx.compose.material3.*
import androidx.compose.runtime.Composable
import androidx.compose.runtime.compositionLocalOf
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.luminance
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.semantics.*
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.res.painterResource
import com.danila.nimbo.R
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import com.danila.nimbo.ui.i18n.t
import com.danila.nimbo.ui.theme.LocalNebulaColors

/** Measured floating navigation extent, including system inset and scaled labels. */
val LocalFloatingNavHeight = compositionLocalOf { 132.dp }

/** Shared native surfaces. Feature owners supply state and callbacks, never demo data. */
@Composable
fun NimboPanel(modifier: Modifier = Modifier, content: @Composable () -> Unit) {
    val colors = LocalNebulaColors.current
    Surface(modifier, shape = RoundedCornerShape(18.dp), color = colors.panelFill,
        contentColor = colors.textPrimary, border = BorderStroke(1.dp, colors.panelBorder),
        tonalElevation = 0.dp, content = content)
}

fun contrastingLabel(fill: Color): Color = if (fill.luminance() > 0.179f) Color(0xFF121212) else Color.White

@Composable
fun NimboAction(icon: ImageVector, label: String, onClick: () -> Unit,
    modifier: Modifier = Modifier, busy: Boolean = false) {
    val colors = LocalNebulaColors.current
    OutlinedButton(onClick, modifier.heightIn(min = 48.dp), enabled = !busy,
        shape = RoundedCornerShape(12.dp), border = BorderStroke(1.dp, colors.panelBorder),
        colors = ButtonDefaults.outlinedButtonColors(contentColor = colors.textPrimary,
            containerColor = colors.controlFill)) {
        if (busy) CircularProgressIndicator(Modifier.size(18.dp), strokeWidth = 2.dp, color = colors.textPrimary)
        else Icon(icon, null, Modifier.size(18.dp))
        Spacer(Modifier.width(8.dp))
        Text(label, style = MaterialTheme.typography.labelLarge)
    }
}

/** A transition must never advertise an established connection. */
internal fun usesConnectedCloud(connected: Boolean, connecting: Boolean, disconnecting: Boolean = false): Boolean =
    connected && !connecting && !disconnecting

@Composable
fun NimboConnectionIcon(connected: Boolean, connecting: Boolean, modifier: Modifier = Modifier,
    disconnecting: Boolean = false, tint: Color = LocalContentColor.current,
    contentDescription: String? = null) {
    if (usesConnectedCloud(connected, connecting, disconnecting)) {
        Icon(painterResource(R.drawable.nimbo_cloud), contentDescription,
            modifier.testTag("connection-cloud"), tint = tint)
    } else {
        Icon(Icons.Default.PowerSettingsNew, contentDescription,
            modifier.testTag("connection-power"), tint = tint)
    }
}

@Composable
fun NimboConnectionControl(connected: Boolean, connecting: Boolean, onClick: () -> Unit,
    modifier: Modifier = Modifier, compact: Boolean = false, disconnecting: Boolean = false,
    statusText: String? = null) {
    val colors = LocalNebulaColors.current
    val label = when {
        disconnecting -> t("Отключение", "Disconnecting")
        connecting -> t("Отменить подключение", "Cancel connection")
        connected -> t("Отключить", "Disconnect")
        else -> t("Подключить", "Connect")
    }
    val stateLabel = when {
        disconnecting -> t("Отключение", "Disconnecting")
        connecting -> t("Подключение", "Connecting")
        connected -> t("Подключено", "Connected")
        else -> t("Отключено", "Disconnected")
    }
    val controlSemantics = Modifier.testTag("connection-control").semantics {
        contentDescription = label
        role = Role.Button
        stateDescription = stateLabel
    }
    if (compact) {
        Column(modifier, horizontalAlignment = Alignment.CenterHorizontally) {
        OutlinedButton(onClick, Modifier.fillMaxWidth().heightIn(min = 48.dp).then(controlSemantics),
            enabled = !disconnecting, shape = RoundedCornerShape(12.dp),
            border = BorderStroke(1.dp, colors.panelBorder),
            colors = ButtonDefaults.outlinedButtonColors(contentColor = colors.textPrimary,
                containerColor = colors.controlFill)) {
            NimboConnectionIcon(connected, connecting, Modifier.size(22.dp), disconnecting)
            if (connecting || disconnecting) {
                Spacer(Modifier.width(8.dp))
                CircularProgressIndicator(Modifier.size(18.dp).testTag("connection-progress"),
                    strokeWidth = 2.dp, color = colors.textPrimary)
            }
            Spacer(Modifier.width(8.dp))
            Text(statusText ?: label, style = MaterialTheme.typography.labelLarge)
        }
        NimboOperationPhrase(NimboOperation.Connection, connecting && !disconnecting, Modifier.padding(top = 8.dp))
        }
    } else {
        Column(modifier, horizontalAlignment = Alignment.CenterHorizontally) {
            Box(Modifier.size(132.dp).testTag("connection-ring").border(1.dp, colors.panelBorder, CircleShape), contentAlignment = Alignment.Center) {
            Surface(onClick = onClick, enabled = !disconnecting,
                modifier = Modifier.size(118.dp).then(controlSemantics),
                shape = CircleShape, color = colors.accent, contentColor = contrastingLabel(colors.accent),
                border = BorderStroke(1.dp, colors.background)) {
                Box(contentAlignment = Alignment.Center) {
                    if (connecting || disconnecting) CircularProgressIndicator(
                        Modifier.size(100.dp).testTag("connection-progress"),
                        color = contrastingLabel(colors.accent), strokeWidth = 2.dp)
                    NimboConnectionIcon(connected, connecting, Modifier.size(38.dp), disconnecting)
                }
            }
            }
            Text(statusText ?: label, color = colors.textSecondary, style = MaterialTheme.typography.bodySmall,
                textAlign = androidx.compose.ui.text.style.TextAlign.Center,
                modifier = Modifier.padding(top = 15.dp))
            NimboOperationPhrase(NimboOperation.Connection, connecting && !disconnecting, Modifier.padding(top = 8.dp))
        }
    }
}

/** The header alone owns expansion; info and action buttons are sibling hit targets. */
@Composable
fun NimboSubscriptionHeader(title: String, subtitle: String, expanded: Boolean,
    onToggle: () -> Unit, onInfo: () -> Unit, logo: @Composable () -> Unit,
    trailing: @Composable () -> Unit = {}) {
    val colors = LocalNebulaColors.current
    val expansionLabel = if (expanded) t("Развёрнуто", "Expanded") else t("Свёрнуто", "Collapsed")
    Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
        Surface(onClick = onToggle, color = Color.Transparent,
            modifier = Modifier.weight(1f).heightIn(min = 48.dp).testTag("subscription-toggle").semantics {
                stateDescription = expansionLabel
            }) {
            Row(Modifier.padding(vertical = 8.dp), verticalAlignment = Alignment.CenterVertically) {
                logo()
                Spacer(Modifier.width(10.dp))
                Column(Modifier.weight(1f)) {
                    Text(title, style = MaterialTheme.typography.titleSmall, fontWeight = FontWeight.Bold, color = colors.textPrimary)
                    Text(subtitle, style = MaterialTheme.typography.bodySmall, color = colors.textSecondary)
                }
                Icon(Icons.Default.KeyboardArrowDown, null, Modifier.size(18.dp).rotate(if (expanded) 180f else 0f), tint = colors.textSecondary)
            }
        }
        IconButton(onInfo, Modifier.size(48.dp).testTag("subscription-info")) {
            Icon(Icons.Default.Info, t("Информация о подписке", "Subscription information"), tint = colors.textSecondary)
        }
        trailing()
    }
}

@Composable
fun NimboServerRow(title: String, subtitle: String, selected: Boolean, favorite: Boolean,
    onSelect: () -> Unit, onPing: () -> Unit, onFavorite: () -> Unit,
    menu: @Composable () -> Unit, ping: @Composable () -> Unit) {
    val colors = LocalNebulaColors.current
    val pingLabel = t("Проверить пинг", "Check ping")
    Column(Modifier.fillMaxWidth().padding(horizontal = 12.dp, vertical = 6.dp)) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Surface(onClick = onSelect, modifier = Modifier.weight(1f).heightIn(min = 48.dp)
                .semantics { this.selected = selected }, color = Color.Transparent) {
                Column(Modifier.padding(vertical = 6.dp)) {
                    Text(title, style = MaterialTheme.typography.titleSmall,
                        fontWeight = if (selected) FontWeight.Bold else FontWeight.Medium, color = colors.textPrimary)
                    Text(subtitle, style = MaterialTheme.typography.bodySmall, color = colors.textSecondary)
                }
            }
            menu()
        }
        Row(verticalAlignment = Alignment.CenterVertically) {
            Surface(onClick = onPing, color = colors.controlFill, shape = RoundedCornerShape(12.dp),
                modifier = Modifier.heightIn(min = 48.dp).testTag("server-ping").semantics {
                    contentDescription = pingLabel
                }) {
                Row(Modifier.padding(horizontal = 12.dp, vertical = 8.dp), verticalAlignment = Alignment.CenterVertically) {
                    Icon(Icons.Default.SignalCellularAlt, null, Modifier.size(18.dp), tint = colors.textSecondary)
                    Spacer(Modifier.width(8.dp))
                    ping()
                }
            }
            Spacer(Modifier.weight(1f))
            if (selected) Text(t("Выбран", "Selected"), color = colors.textSecondary, style = MaterialTheme.typography.labelSmall)
            IconButton(onFavorite, Modifier.size(48.dp).testTag("server-favorite").semantics { this.selected = favorite }) {
                Icon(if (favorite) Icons.Default.Star else Icons.Default.StarBorder,
                    if (favorite) t("Убрать из избранного", "Remove favorite") else t("В избранное", "Add favorite"),
                    tint = colors.textSecondary)
            }
        }
    }
}
