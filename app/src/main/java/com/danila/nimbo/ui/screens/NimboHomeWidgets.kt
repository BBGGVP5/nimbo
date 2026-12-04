@file:OptIn(androidx.compose.foundation.layout.ExperimentalLayoutApi::class)

package com.danila.nimbo.ui.screens

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.pager.HorizontalPager
import androidx.compose.foundation.pager.rememberPagerState
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.OpenInNew
import androidx.compose.material.icons.automirrored.filled.ShowChart
import androidx.compose.material.icons.filled.Add
import androidx.compose.material.icons.filled.ArrowDownward
import androidx.compose.material.icons.filled.ArrowUpward
import androidx.compose.material.icons.filled.AutoAwesome
import androidx.compose.material.icons.filled.Check
import androidx.compose.material.icons.filled.Delete
import androidx.compose.material.icons.filled.GridView
import androidx.compose.material.icons.filled.Language
import androidx.compose.material.icons.filled.Layers
import androidx.compose.material.icons.filled.Memory
import androidx.compose.material.icons.filled.PlayArrow
import androidx.compose.material.icons.filled.PowerSettingsNew
import androidx.compose.material.icons.filled.Public
import androidx.compose.material.icons.filled.Schedule
import androidx.compose.material.icons.filled.Settings
import androidx.compose.material.icons.filled.Tune
import androidx.compose.material.icons.filled.Wifi
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.FilterChip
import androidx.compose.material3.FilterChipDefaults
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalUriHandler
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LocalLifecycleOwner
import androidx.lifecycle.repeatOnLifecycle
import com.danila.nimbo.mihomo.MihomoGroupChoices
import com.danila.nimbo.mihomo.mihomoProxyGroups
import com.danila.nimbo.model.Server
import com.danila.nimbo.network.MihomoPingCache
import com.danila.nimbo.service.SubscriptionUpdateEvents
import com.danila.nimbo.ui.components.LocalFloatingNavHeight
import com.danila.nimbo.ui.components.NebulaMorphicDialog
import com.danila.nimbo.ui.components.NimboPanel
import com.danila.nimbo.ui.components.extractFlagEmoji
import com.danila.nimbo.ui.i18n.t
import com.danila.nimbo.ui.theme.LocalNebulaColors
import com.danila.nimbo.utils.PreferencesManager
import com.danila.nimbo.vpn.DpiBypassOverlay
import com.danila.nimbo.vpn.MyVpnService
import com.danila.nimbo.vpn.VpnManager
import com.danila.nimbo.vpn.VpnState
import com.google.gson.JsonObject
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

internal data class HomeWidgetSpec(
    val id: String,
    val titleRu: String,
    val titleEn: String,
    val descRu: String,
    val descEn: String,
    val icon: ImageVector
)

internal val HOME_WIDGET_CATALOG = listOf(
    HomeWidgetSpec(
        id = "server",
        titleRu = "Сервер и подключение",
        titleEn = "Server & connection",
        descRu = "Активный узел, пинг и кнопка подключения на Главной",
        descEn = "Active node, latency and connect control on Home",
        icon = Icons.Default.PowerSettingsNew
    ),
    HomeWidgetSpec(
        id = "mihomo_groups",
        titleRu = "Группы Mihomo (свайп)",
        titleEn = "Mihomo groups (swipe)",
        descRu = "Горизонтальный свайп между группами и выбор нод в 1 тап",
        descEn = "Swipe horizontally between selector groups and activate nodes in 1 tap",
        icon = Icons.Default.Tune
    ),
    HomeWidgetSpec(
        id = "subscriptions",
        titleRu = "Мои подписки и трафик",
        titleEn = "Subscriptions & quota",
        descRu = "Прогресс-бар трафика, процент остатка, срок действия и кнопка «Продлить»",
        descEn = "Traffic progress bar, remaining percentage, expiry and quick renew button",
        icon = Icons.Default.Layers
    ),
    HomeWidgetSpec(
        id = "timer",
        titleRu = "Время сессии (ВРЕМЯ)",
        titleEn = "Session timer",
        descRu = "Крупный цифровой счётчик длительности текущей VPN-сессии",
        descEn = "Large digital session duration clock in Glory style",
        icon = Icons.Default.Schedule
    ),
    HomeWidgetSpec(
        id = "network",
        titleRu = "Сеть и защита (СЕТЬ)",
        titleEn = "Network & status",
        descRu = "Статус VPN-туннеля, HTTP/SOCKS порты, шифрование и защита DNS",
        descEn = "Tunnel status, local proxy info, DNS and IPv6 protection badges",
        icon = Icons.Default.Wifi
    ),
    HomeWidgetSpec(
        id = "speed",
        titleRu = "Скорость и график",
        titleEn = "Speed & chart",
        descRu = "Живая скорость скачивания/отдачи, спарклайн и трафик за сессию",
        descEn = "Live download/upload rate, sparkline chart and session traffic counter",
        icon = Icons.AutoMirrored.Filled.ShowChart
    ),
    HomeWidgetSpec(
        id = "memory",
        titleRu = "Память ядра",
        titleEn = "Core memory",
        descRu = "График потребления оперативной памяти движком VPN",
        descEn = "Live memory footprint chart of the active VPN core",
        icon = Icons.Default.Memory
    )
)

internal fun resolveHomeWidgets(saved: List<String>): List<String> {
    val knownIds = HOME_WIDGET_CATALOG.map { it.id }.toSet()
    val filtered = saved.filter { it in knownIds }.distinct()
    return if (filtered.isEmpty()) listOf("server", "subscriptions", "speed") else filtered
}

/**
 * Dedicated «Виджеты» screen for configuring the Home dashboard layout and widget catalog.
 */
@Composable
internal fun NimboWidgetsScreen(
    preferencesManager: PreferencesManager,
    onOpenHome: () -> Unit,
    onBack: (() -> Unit)? = null
) {
    val colors = LocalNebulaColors.current
    val homeMapLayout by preferencesManager.homeMapLayoutState
    val compactButton by preferencesManager.compactConnectButtonState
    val savedWidgets by preferencesManager.nimboHomeWidgetsState
    val activeOrder = remember(savedWidgets) { resolveHomeWidgets(savedWidgets) }

    val presets = listOf(
        t("Классика Nimbo", "Nimbo Classic") to listOf("server", "subscriptions", "speed"),
        t("Дашборд Pro (Glory)", "Pro Dashboard (Glory)") to listOf(
            "server",
            "timer",
            "speed",
            "network",
            "subscriptions",
            "mihomo_groups"
        ),
        t("Mihomo + Сеть", "Mihomo + Network") to listOf(
            "mihomo_groups",
            "network",
            "timer",
            "subscriptions"
        ),
        t("Минимализм", "Minimal") to listOf("server", "subscriptions")
    )

    val catalogOrder = remember(activeOrder) {
        activeOrder + HOME_WIDGET_CATALOG.map { it.id }.filterNot { it in activeOrder }
    }

    Column(
        modifier = Modifier
            .fillMaxWidth()
            .statusBarsPadding()
            .verticalScroll(rememberScrollState())
            .padding(horizontal = 16.dp)
            .padding(top = 8.dp, bottom = LocalFloatingNavHeight.current + 20.dp),
        verticalArrangement = Arrangement.spacedBy(16.dp)
    ) {
        NimboSubPageHeader(
            title = t("Виджеты", "Widgets"),
            subtitle = t(
                "Настраивайте карточки Главного экрана и их порядок",
                "Customize Home screen cards and their display order"
            ),
            onBack = { onBack?.invoke() ?: onOpenHome() },
            showBack = onBack != null,
            horizontalPadding = 0.dp,
            trailing = {
                Button(
                    onClick = onOpenHome,
                    shape = RoundedCornerShape(14.dp),
                    contentPadding = PaddingValues(horizontal = 12.dp, vertical = 6.dp),
                    colors = ButtonDefaults.buttonColors(containerColor = colors.accent)
                ) {
                    Text(
                        t("На главную →", "To Home →"),
                        style = MaterialTheme.typography.labelMedium,
                        fontWeight = FontWeight.SemiBold,
                        color = Color.White
                    )
                }
            }
        )

        // Hero section switcher
        NimboPanel(Modifier.fillMaxWidth()) {
            Column(Modifier.padding(14.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
                Text(
                    t("Верхний блок Главной", "Home Hero Section"),
                    style = MaterialTheme.typography.titleSmall,
                    color = colors.textPrimary
                )
                Text(
                    t(
                        "На карте мира достаточно отдалить масштаб до конца (щипком или кнопкой «−»), чтобы она свернулась в вращаемый 3D-шар. Приближение возвращает плоскую карту.",
                        "On the world map, pinch or zoom all the way out («−») to fold it into an interactive 3D globe. Zoom in to expand back."
                    ),
                    style = MaterialTheme.typography.bodySmall,
                    color = colors.textSecondary
                )
                Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    HeroChoiceButton(
                        title = t("Карта и 3D-Шар", "Map & 3D Globe"),
                        icon = Icons.Default.Public,
                        selected = homeMapLayout,
                        onClick = { preferencesManager.homeMapLayout = true },
                        modifier = Modifier.weight(1f)
                    )
                    HeroChoiceButton(
                        title = t("Большая кнопка", "Connect Button"),
                        icon = Icons.Default.PowerSettingsNew,
                        selected = !homeMapLayout,
                        onClick = { preferencesManager.homeMapLayout = false },
                        modifier = Modifier.weight(1f)
                    )
                }
                if (!homeMapLayout) {
                    Row(
                        Modifier
                            .fillMaxWidth()
                            .clip(RoundedCornerShape(12.dp))
                            .clickable { preferencesManager.compactConnectButton = !compactButton }
                            .padding(horizontal = 4.dp, vertical = 4.dp),
                        verticalAlignment = Alignment.CenterVertically
                    ) {
                        Text(
                            t("Компактная кнопка подключения", "Compact connect button"),
                            style = MaterialTheme.typography.bodySmall,
                            color = colors.textPrimary,
                            modifier = Modifier.weight(1f)
                        )
                        androidx.compose.material3.Switch(
                            checked = compactButton,
                            onCheckedChange = { preferencesManager.compactConnectButton = it }
                        )
                    }
                }
            }
        }

        // Presets
        NimboPanel(Modifier.fillMaxWidth()) {
            Column(Modifier.padding(14.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
                Text(
                    t("Готовые наборы экрана", "Quick Layout Presets"),
                    style = MaterialTheme.typography.titleSmall,
                    color = colors.textPrimary
                )
                FlowRow(
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                    verticalArrangement = Arrangement.spacedBy(8.dp)
                ) {
                    presets.forEach { (title, list) ->
                        val active = activeOrder == list
                        FilterChip(
                            selected = active,
                            onClick = {
                                preferencesManager.nimboHomeWidgets = list
                                preferencesManager.showSpeed = "speed" in list
                                preferencesManager.memoryMonitoring = "memory" in list
                            },
                            label = { Text(title) },
                            colors = FilterChipDefaults.filterChipColors(
                                selectedContainerColor = colors.accent.copy(alpha = 0.18f),
                                selectedLabelColor = colors.accent
                            )
                        )
                    }
                }
            }
        }

        // Widget catalog & ordering
        NimboPanel(Modifier.fillMaxWidth()) {
            Column(Modifier.padding(14.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Icon(Icons.Default.GridView, null, Modifier.size(18.dp), tint = colors.accent)
                    Spacer(Modifier.width(8.dp))
                    Text(
                        t("Виджеты на Главной (${activeOrder.size})", "Home Widgets (${activeOrder.size})"),
                        style = MaterialTheme.typography.titleSmall,
                        color = colors.textPrimary
                    )
                }
                Text(
                    t(
                        "Включайте нужные карточки и настраивайте их порядок сверху вниз.",
                        "Enable cards you need and reorder how they appear on Home."
                    ),
                    style = MaterialTheme.typography.bodySmall,
                    color = colors.textSecondary
                )

                catalogOrder.forEach { widgetId ->
                    val spec = HOME_WIDGET_CATALOG.firstOrNull { it.id == widgetId } ?: return@forEach
                    val pos = activeOrder.indexOf(widgetId)
                    val enabled = pos >= 0
                    val shape = RoundedCornerShape(16.dp)
                    Column(
                        modifier = Modifier
                            .fillMaxWidth()
                            .clip(shape)
                            .background(
                                if (enabled) colors.accent.copy(alpha = 0.08f)
                                else colors.controlFill.copy(alpha = 0.45f)
                            )
                            .border(
                                1.dp,
                                if (enabled) colors.accent.copy(alpha = 0.42f) else colors.panelBorder,
                                shape
                            )
                            .padding(horizontal = 12.dp, vertical = 10.dp),
                        verticalArrangement = Arrangement.spacedBy(8.dp)
                    ) {
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            verticalAlignment = Alignment.CenterVertically
                        ) {
                            Box(
                                Modifier
                                    .size(34.dp)
                                    .background(
                                        if (enabled) colors.accent.copy(alpha = 0.16f) else colors.controlFill,
                                        RoundedCornerShape(10.dp)
                                    ),
                                contentAlignment = Alignment.Center
                            ) {
                                Icon(
                                    spec.icon,
                                    null,
                                    Modifier.size(17.dp),
                                    tint = if (enabled) colors.accent else colors.textSecondary
                                )
                            }
                            Spacer(Modifier.width(10.dp))
                            Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
                                Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                                    if (enabled) {
                                        Text(
                                            "#${pos + 1}",
                                            style = MaterialTheme.typography.labelSmall,
                                            fontWeight = FontWeight.Bold,
                                            color = colors.accent
                                        )
                                    }
                                    Text(
                                        t(spec.titleRu, spec.titleEn),
                                        style = MaterialTheme.typography.labelLarge,
                                        color = colors.textPrimary,
                                        maxLines = 1,
                                        overflow = TextOverflow.Ellipsis
                                    )
                                }
                                Text(
                                    t(spec.descRu, spec.descEn),
                                    style = MaterialTheme.typography.bodySmall,
                                    color = colors.textSecondary,
                                    maxLines = 2,
                                    overflow = TextOverflow.Ellipsis
                                )
                            }
                            if (enabled) {
                                IconButton(
                                    onClick = {
                                        if (pos > 0) {
                                            val next = activeOrder.toMutableList()
                                            next[pos] = next[pos - 1].also { next[pos - 1] = next[pos] }
                                            preferencesManager.nimboHomeWidgets = next
                                        }
                                    },
                                    enabled = pos > 0,
                                    modifier = Modifier.size(30.dp)
                                ) {
                                    Icon(Icons.Default.ArrowUpward, t("Выше", "Move up"), Modifier.size(16.dp))
                                }
                                IconButton(
                                    onClick = {
                                        if (pos + 1 < activeOrder.size) {
                                            val next = activeOrder.toMutableList()
                                            next[pos] = next[pos + 1].also { next[pos + 1] = next[pos] }
                                            preferencesManager.nimboHomeWidgets = next
                                        }
                                    },
                                    enabled = pos + 1 < activeOrder.size,
                                    modifier = Modifier.size(30.dp)
                                ) {
                                    Icon(Icons.Default.ArrowDownward, t("Ниже", "Move down"), Modifier.size(16.dp))
                                }
                                IconButton(
                                    onClick = {
                                        if (activeOrder.size > 1) {
                                            val next = activeOrder.filterNot { it == widgetId }
                                            preferencesManager.nimboHomeWidgets = next
                                            if (widgetId == "speed") preferencesManager.showSpeed = false
                                            if (widgetId == "memory") preferencesManager.memoryMonitoring = false
                                        }
                                    },
                                    enabled = activeOrder.size > 1,
                                    modifier = Modifier.size(30.dp)
                                ) {
                                    Icon(Icons.Default.Delete, t("Убрать", "Remove"), Modifier.size(16.dp), tint = colors.textSecondary)
                                }
                            } else {
                                OutlinedButton(
                                    onClick = {
                                        preferencesManager.nimboHomeWidgets = activeOrder + widgetId
                                        if (widgetId == "speed") preferencesManager.showSpeed = true
                                        if (widgetId == "memory") preferencesManager.memoryMonitoring = true
                                    },
                                    shape = RoundedCornerShape(10.dp),
                                    contentPadding = PaddingValues(horizontal = 10.dp, vertical = 4.dp),
                                    modifier = Modifier.height(32.dp)
                                ) {
                                    Icon(Icons.Default.Add, null, Modifier.size(15.dp))
                                    Spacer(Modifier.width(4.dp))
                                    Text(t("Добавить", "Add"), style = MaterialTheme.typography.labelSmall)
                                }
                            }
                        }
                        HomeWidgetMiniPreview(widgetId = widgetId)
                    }
                }
            }
        }
    }
}

@Composable
private fun HeroChoiceButton(
    title: String,
    icon: ImageVector,
    selected: Boolean,
    onClick: () -> Unit,
    modifier: Modifier = Modifier
) {
    val colors = LocalNebulaColors.current
    Surface(
        onClick = onClick,
        shape = RoundedCornerShape(14.dp),
        color = if (selected) colors.accent.copy(alpha = 0.16f) else colors.controlFill,
        border = BorderStroke(
            1.dp,
            if (selected) colors.accent else colors.panelBorder
        ),
        modifier = modifier
    ) {
        Row(
            Modifier.padding(horizontal = 12.dp, vertical = 10.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(8.dp)
        ) {
            Icon(
                icon,
                null,
                Modifier.size(18.dp),
                tint = if (selected) colors.accent else colors.textSecondary
            )
            Text(
                title,
                style = MaterialTheme.typography.labelMedium,
                fontWeight = if (selected) FontWeight.SemiBold else FontWeight.Medium,
                color = if (selected) colors.textPrimary else colors.textSecondary,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis
            )
        }
    }
}

@Composable
private fun HomeWidgetMiniPreview(widgetId: String) {
    val colors = LocalNebulaColors.current
    val shape = RoundedCornerShape(12.dp)
    Box(
        modifier = Modifier
            .fillMaxWidth()
            .clip(shape)
            .background(colors.background.copy(alpha = 0.65f))
            .border(1.dp, colors.panelBorder.copy(alpha = 0.7f), shape)
            .padding(horizontal = 10.dp, vertical = 8.dp)
    ) {
        when (widgetId) {
            "server" -> Row(
                Modifier.fillMaxWidth(),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(8.dp)
            ) {
                Text("🇳🇱", fontSize = 15.sp)
                Column(Modifier.weight(1f)) {
                    Text("Netherlands · NL-01", style = MaterialTheme.typography.labelMedium, color = colors.textPrimary)
                    Text("VLESS · 42 ms", style = MaterialTheme.typography.labelSmall, color = colors.textSecondary)
                }
                Box(
                    Modifier
                        .background(colors.accent.copy(alpha = 0.16f), RoundedCornerShape(8.dp))
                        .padding(horizontal = 8.dp, vertical = 4.dp)
                ) {
                    Text(t("Подключить", "Connect"), style = MaterialTheme.typography.labelSmall, color = colors.accent, fontWeight = FontWeight.SemiBold)
                }
            }
            "subscriptions" -> Column(Modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(5.dp)) {
                Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.SpaceBetween) {
                    Text("Nimbo Pro · 24 " + t("серв.", "srv."), style = MaterialTheme.typography.labelMedium, color = colors.textPrimary)
                    Text("151 / 186 GB", style = MaterialTheme.typography.labelSmall, color = colors.accent)
                }
                Box(Modifier.fillMaxWidth().height(5.dp).background(colors.controlFill, RoundedCornerShape(3.dp))) {
                    Box(Modifier.fillMaxWidth(0.76f).height(5.dp).background(colors.accent, RoundedCornerShape(3.dp)))
                }
            }
            "mihomo_groups" -> Column(Modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(6.dp)) {
                Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween, verticalAlignment = Alignment.CenterVertically) {
                    Text("Proxy · Auto", style = MaterialTheme.typography.labelMedium, color = colors.textPrimary)
                    Text("← " + t("свайп", "swipe") + " →", style = MaterialTheme.typography.labelSmall, color = colors.textSecondary)
                }
                Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                    listOf("🇳🇱 NL-01" to true, "🇩🇪 DE-02" to false, "🇫🇮 FI-01" to false).forEach { (chip, active) ->
                        Text(
                            chip,
                            style = MaterialTheme.typography.labelSmall,
                            color = if (active) colors.accent else colors.textSecondary,
                            modifier = Modifier
                                .background(if (active) colors.accent.copy(alpha = 0.16f) else colors.controlFill, RoundedCornerShape(8.dp))
                                .padding(horizontal = 7.dp, vertical = 3.dp)
                        )
                    }
                }
            }
            "timer" -> Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.SpaceBetween) {
                Column {
                    Text(t("ВРЕМЯ СЕССИИ", "SESSION TIME"), style = MaterialTheme.typography.labelSmall, color = colors.textSecondary, fontSize = 9.sp)
                    Text("00:42:17", style = MaterialTheme.typography.titleMedium, fontWeight = FontWeight.Bold, color = colors.textPrimary)
                }
                Icon(Icons.Default.Schedule, null, Modifier.size(18.dp), tint = colors.accent)
            }
            "network" -> Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.SpaceBetween) {
                Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
                    Text(t("СЕТЬ · Защищено", "NETWORK · Protected"), style = MaterialTheme.typography.labelMedium, color = colors.accent)
                    Text("TUN · DNS-over-HTTPS", style = MaterialTheme.typography.labelSmall, color = colors.textSecondary)
                }
                Row(horizontalArrangement = Arrangement.spacedBy(4.dp)) {
                    listOf("TUN", "AdBlock").forEach { tag ->
                        Text(
                            tag,
                            style = MaterialTheme.typography.labelSmall,
                            color = colors.textSecondary,
                            modifier = Modifier
                                .background(colors.controlFill, RoundedCornerShape(6.dp))
                                .padding(horizontal = 6.dp, vertical = 2.dp)
                        )
                    }
                }
            }
            "speed" -> Column(Modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
                    Text("↓ 12.6 MB/s", style = MaterialTheme.typography.labelMedium, color = colors.textPrimary, fontWeight = FontWeight.SemiBold)
                    Text("↑ 2.1 MB/s", style = MaterialTheme.typography.labelSmall, color = colors.textSecondary)
                }
                MiniSparklinePreview(values = listOf(0.25f, 0.42f, 0.36f, 0.68f, 0.55f, 0.85f, 0.72f, 0.90f), color = colors.accent)
            }
            "memory" -> Column(Modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
                    Text(t("Память ядра", "Core memory"), style = MaterialTheme.typography.labelMedium, color = colors.textPrimary)
                    Text("48.2 MB", style = MaterialTheme.typography.labelSmall, color = colors.accent, fontWeight = FontWeight.SemiBold)
                }
                MiniSparklinePreview(values = listOf(0.45f, 0.48f, 0.52f, 0.50f, 0.56f, 0.54f, 0.58f, 0.57f), color = colors.accent)
            }
        }
    }
}

@Composable
private fun MiniSparklinePreview(values: List<Float>, color: Color) {
    Canvas(Modifier.fillMaxWidth().height(20.dp)) {
        if (values.size < 2) return@Canvas
        val w = size.width
        val h = size.height
        val line = Path()
        val fill = Path()
        values.forEachIndexed { idx, v ->
            val x = (idx.toFloat() / (values.size - 1)) * w
            val y = h - (v.coerceIn(0.05f, 0.95f) * (h - 4f)) - 2f
            if (idx == 0) {
                line.moveTo(x, y)
                fill.moveTo(x, h)
                fill.lineTo(x, y)
            } else {
                line.lineTo(x, y)
                fill.lineTo(x, y)
            }
        }
        fill.lineTo(w, h)
        fill.close()
        drawPath(fill, Brush.verticalGradient(listOf(color.copy(alpha = 0.28f), color.copy(alpha = 0.02f))))
        drawPath(line, color = color, style = Stroke(width = 2.dp.toPx(), cap = StrokeCap.Round))
    }
}

/**
 * Top quick pills on Home: Discord · YouTube DPI bypass (with 5 built-in Xray strategies)
 * and + Gemini 1-tap.
 */
@Composable
internal fun HomeTopQuickPillsRow(
    preferencesManager: PreferencesManager,
    vpnState: VpnState,
    onConnectBypass: (Server) -> Unit,
    onDisconnect: () -> Unit
) {
    val context = LocalContext.current
    val uriHandler = LocalUriHandler.current
    val colors = LocalNebulaColors.current
    val bypassOn by preferencesManager.bypassYtDiscordState
    val bypassStrategy by preferencesManager.bypassStrategyState
    val geminiOn by preferencesManager.geminiRoutingEnabledState
    val connectedServer = VpnManager.connectedServer.value
    val standaloneActive = vpnState == VpnState.CONNECTED && DpiBypassOverlay.isLocalBypassServer(connectedServer)

    var showStrategies by rememberSaveable { mutableStateOf(false) }
    var showGeminiMenu by remember { mutableStateOf(false) }

    if (showStrategies) {
        NebulaMorphicDialog(
            onDismissRequest = { showStrategies = false },
            title = t("Discord · YouTube без VPN", "Discord · YouTube DPI bypass"),
            confirmButtonText = t("Готово", "Done"),
            cancelButtonText = null,
            onConfirm = { showStrategies = false }
        ) {
            Text(
                t(
                    "Выберите встроенную стратегию фрагментации TLS ClientHello (без сторонних приложений и расхода трафика VPN):",
                    "Select a built-in Xray TLS fragmentation strategy (zero external apps, no VPN traffic spent):"
                ),
                style = MaterialTheme.typography.bodySmall,
                color = colors.textSecondary
            )
            Spacer(Modifier.height(10.dp))
            DpiBypassOverlay.STRATEGIES.forEach { preset ->
                val selected = bypassStrategy == preset.id
                Surface(
                    onClick = {
                        preferencesManager.bypassStrategy = preset.id
                        if (bypassOn && vpnState == VpnState.CONNECTED) {
                            MyVpnService.requestConfigurationReload(context)
                        }
                    },
                    shape = RoundedCornerShape(12.dp),
                    color = if (selected) colors.accent.copy(alpha = 0.16f) else colors.controlFill,
                    border = BorderStroke(1.dp, if (selected) colors.accent else colors.panelBorder),
                    modifier = Modifier.fillMaxWidth().padding(vertical = 3.dp)
                ) {
                    Row(
                        Modifier.padding(horizontal = 12.dp, vertical = 10.dp),
                        verticalAlignment = Alignment.CenterVertically
                    ) {
                        Text(
                            t(preset.labelRu, preset.labelEn),
                            style = MaterialTheme.typography.bodySmall,
                            fontWeight = if (selected) FontWeight.SemiBold else FontWeight.Normal,
                            color = colors.textPrimary,
                            modifier = Modifier.weight(1f)
                        )
                        if (selected) {
                            Icon(Icons.Default.Check, null, Modifier.size(16.dp), tint = colors.accent)
                        }
                    }
                }
            }
        }
    }

    FlowRow(
        modifier = Modifier.fillMaxWidth().padding(top = 6.dp),
        horizontalArrangement = Arrangement.spacedBy(8.dp, Alignment.CenterHorizontally),
        verticalArrangement = Arrangement.spacedBy(6.dp),
        itemVerticalAlignment = Alignment.CenterVertically
    ) {
        val activeDot = when {
            standaloneActive || (bypassOn && vpnState == VpnState.CONNECTED) -> colors.accent
            bypassOn -> Color(0xFFF2A93B)
            else -> colors.textSecondary
        }
        Surface(
            modifier = Modifier.height(32.dp),
            shape = RoundedCornerShape(50),
            color = if (bypassOn) colors.accent.copy(alpha = 0.14f) else colors.surface,
            border = BorderStroke(1.dp, if (bypassOn) colors.accent.copy(alpha = 0.55f) else colors.panelBorder)
        ) {
            Row(Modifier.fillMaxHeight(), verticalAlignment = Alignment.CenterVertically) {
                Row(
                    Modifier
                        .fillMaxHeight()
                        .clickable {
                            val next = !bypassOn
                            preferencesManager.bypassYtDiscord = next
                            if (next) {
                                if (vpnState == VpnState.DISCONNECTED) {
                                    onConnectBypass(DpiBypassOverlay.localBypassServer())
                                } else if (vpnState == VpnState.CONNECTED) {
                                    MyVpnService.requestConfigurationReload(context)
                                }
                            } else {
                                if (standaloneActive) {
                                    onDisconnect()
                                } else if (vpnState == VpnState.CONNECTED) {
                                    MyVpnService.requestConfigurationReload(context)
                                }
                            }
                        }
                        .padding(start = 11.dp, end = 8.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(5.dp)
                ) {
                    Box(Modifier.size(6.dp).background(activeDot, CircleShape))
                    Icon(Icons.Default.PlayArrow, null, Modifier.size(13.dp), tint = if (bypassOn) colors.accent else colors.textSecondary)
                    Text(
                        "Discord · YouTube",
                        style = MaterialTheme.typography.labelSmall,
                        fontWeight = FontWeight.SemiBold,
                        color = if (bypassOn) colors.textPrimary else colors.textSecondary
                    )
                }
                Box(
                    Modifier
                        .width(1.dp)
                        .height(16.dp)
                        .background(colors.panelBorder)
                )
                Box(
                    Modifier
                        .fillMaxHeight()
                        .clickable { showStrategies = true }
                        .padding(start = 8.dp, end = 10.dp),
                    contentAlignment = Alignment.Center
                ) {
                    Icon(Icons.Default.Settings, t("Стратегия обхода", "Bypass strategy"), Modifier.size(13.dp), tint = colors.textSecondary)
                }
            }
        }

        Box {
            Surface(
                modifier = Modifier
                    .height(32.dp)
                    .clip(RoundedCornerShape(50))
                    .clickable { showGeminiMenu = true },
                shape = RoundedCornerShape(50),
                color = if (geminiOn) colors.accent.copy(alpha = 0.14f) else colors.surface,
                border = BorderStroke(1.dp, if (geminiOn) colors.accent.copy(alpha = 0.50f) else colors.panelBorder)
            ) {
                Row(
                    Modifier.fillMaxHeight().padding(horizontal = 11.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(5.dp)
                ) {
                    Icon(Icons.Default.AutoAwesome, null, Modifier.size(13.dp), tint = if (geminiOn) colors.accent else colors.textSecondary)
                    Text(
                        "+ Gemini",
                        style = MaterialTheme.typography.labelSmall,
                        fontWeight = FontWeight.SemiBold,
                        color = if (geminiOn) colors.textPrimary else colors.textSecondary
                    )
                }
            }
            DropdownMenu(
                expanded = showGeminiMenu,
                onDismissRequest = { showGeminiMenu = false },
                containerColor = colors.panelFill,
                shape = RoundedCornerShape(14.dp),
                border = BorderStroke(1.dp, colors.panelBorder)
            ) {
                DropdownMenuItem(
                    text = { Text("Gemini (gemini.google.com)") },
                    leadingIcon = { Icon(Icons.AutoMirrored.Filled.OpenInNew, null, Modifier.size(16.dp)) },
                    onClick = {
                        showGeminiMenu = false
                        uriHandler.openUri("https://gemini.google.com/")
                    }
                )
                DropdownMenuItem(
                    text = { Text("Google AI Studio") },
                    leadingIcon = { Icon(Icons.AutoMirrored.Filled.OpenInNew, null, Modifier.size(16.dp)) },
                    onClick = {
                        showGeminiMenu = false
                        uriHandler.openUri("https://aistudio.google.com/")
                    }
                )
                DropdownMenuItem(
                    text = {
                        Text(
                            if (geminiOn) t("Выключить маршрут Gemini через VPN", "Disable Gemini VPN routing")
                            else t("Включить маршрут Gemini через VPN", "Enable Gemini VPN routing")
                        )
                    },
                    leadingIcon = { Icon(Icons.Default.Language, null, Modifier.size(16.dp)) },
                    onClick = {
                        showGeminiMenu = false
                        preferencesManager.geminiRoutingEnabled = !geminiOn
                        if (vpnState == VpnState.CONNECTED) {
                            MyVpnService.requestConfigurationReload(context)
                        }
                    }
                )
            }
        }
    }
}

@Composable
internal fun HomeTimerCard(
    vpnState: VpnState,
    connectedSeconds: Int,
    modifier: Modifier = Modifier
) {
    val colors = LocalNebulaColors.current
    val formatted = remember(vpnState, connectedSeconds) {
        if (vpnState == VpnState.DISCONNECTED) "00:00:00"
        else {
            val h = connectedSeconds / 3600
            val m = (connectedSeconds % 3600) / 60
            val s = connectedSeconds % 60
            "%02d:%02d:%02d".format(java.util.Locale.ROOT, h, m, s)
        }
    }
    NimboPanel(modifier) {
        Row(
            Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 14.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.SpaceBetween
        ) {
            Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
                Text(
                    t("ВРЕМЯ СЕССИИ", "SESSION TIME"),
                    style = MaterialTheme.typography.labelSmall,
                    color = colors.textSecondary,
                    letterSpacing = 0.8.sp
                )
                Text(
                    formatted,
                    style = MaterialTheme.typography.headlineMedium,
                    fontWeight = FontWeight.Bold,
                    color = if (vpnState == VpnState.CONNECTED) colors.textPrimary else colors.textSecondary
                )
            }
            Box(
                Modifier
                    .size(40.dp)
                    .background(
                        if (vpnState == VpnState.CONNECTED) colors.accent.copy(alpha = 0.16f) else colors.controlFill,
                        RoundedCornerShape(12.dp)
                    ),
                contentAlignment = Alignment.Center
            ) {
                Icon(
                    Icons.Default.Schedule,
                    null,
                    Modifier.size(20.dp),
                    tint = if (vpnState == VpnState.CONNECTED) colors.accent else colors.textSecondary
                )
            }
        }
    }
}

@Composable
internal fun HomeNetworkCard(
    vpnState: VpnState,
    preferencesManager: PreferencesManager,
    server: Server?,
    modifier: Modifier = Modifier
) {
    val colors = LocalNebulaColors.current
    val active = vpnState == VpnState.CONNECTED
    val standalone = active && DpiBypassOverlay.isLocalBypassServer(server)
    val dnsMode = preferencesManager.vpnDnsMode
    val adBlock = preferencesManager.adBlockingEnabled
    val bypassOn by preferencesManager.bypassYtDiscordState

    NimboPanel(modifier) {
        Column(Modifier.fillMaxWidth().padding(16.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.SpaceBetween) {
                Text(
                    t("СЕТЬ", "NETWORK"),
                    style = MaterialTheme.typography.labelSmall,
                    color = colors.textSecondary,
                    letterSpacing = 0.8.sp
                )
                Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                    Box(
                        Modifier.size(7.dp).background(
                            if (active) colors.accent else colors.textSecondary.copy(alpha = 0.5f),
                            CircleShape
                        )
                    )
                    Text(
                        when {
                            standalone -> t("Обход DPI", "DPI Bypass")
                            active -> t("Защищено", "Protected")
                            vpnState == VpnState.CONNECTING -> t("Подключение", "Connecting")
                            else -> t("Ожидание", "Idle")
                        },
                        style = MaterialTheme.typography.labelMedium,
                        color = if (active) colors.accent else colors.textSecondary
                    )
                }
            }
            Text(
                when {
                    standalone -> t("Локальный обход DPI (TUN)", "Local DPI Bypass (TUN)")
                    server != null -> "${server.protocol.uppercase()} · ${server.name}"
                    else -> t("Android TUN интерфейс", "Android TUN interface")
                },
                style = MaterialTheme.typography.titleSmall,
                color = colors.textPrimary,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis
            )
            FlowRow(horizontalArrangement = Arrangement.spacedBy(6.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
                NetworkTagChip(t("DNS: $dnsMode", "DNS: $dnsMode"))
                if (adBlock) NetworkTagChip(t("AdBlock вкл", "AdBlock on"))
                if (bypassOn) NetworkTagChip("Discord · YT")
                NetworkTagChip(preferencesManager.vpnIpType.uppercase())
            }
        }
    }
}

@Composable
private fun NetworkTagChip(label: String) {
    val colors = LocalNebulaColors.current
    Text(
        label,
        style = MaterialTheme.typography.labelSmall,
        color = colors.textSecondary,
        modifier = Modifier
            .background(colors.controlFill, RoundedCornerShape(8.dp))
            .border(1.dp, colors.panelBorder, RoundedCornerShape(8.dp))
            .padding(horizontal = 8.dp, vertical = 4.dp)
    )
}

/**
 * Swipeable Mihomo groups card on Home: swipe left/right between selector groups
 * and activate nodes directly from Home.
 */
@Composable
internal fun HomeMihomoGroupsCard(
    onOpenMihomo: () -> Unit,
    modifier: Modifier = Modifier
) {
    val context = LocalContext.current
    val colors = LocalNebulaColors.current
    val lifecycle = LocalLifecycleOwner.current.lifecycle
    val scope = rememberCoroutineScope()
    val ui = remember(context) { MihomoProfilesUi(context.applicationContext) }
    var choicesVersion by remember { mutableIntStateOf(0) }

    LaunchedEffect(ui, lifecycle) {
        lifecycle.repeatOnLifecycle(Lifecycle.State.STARTED) {
            ui.load(false)
            launch { SubscriptionUpdateEvents.updates.collect { ui.load(false) } }
            while (true) {
                delay(4000)
                ui.poll()
            }
        }
    }

    val row = ui.profiles.firstOrNull { it.profile.url == ui.selectedUrl } ?: ui.profiles.firstOrNull()
    val live = ui.runtime?.takeIf { it.session.controls(row?.sourceHash.orEmpty()) }
    val choices = remember(row?.sourceHash, choicesVersion) {
        row?.let { MihomoGroupChoices.read(context, it.sourceHash) }.orEmpty()
    }
    val groups = remember(row?.inspection, live?.snapshot, choices) {
        mihomoProxyGroups(row?.inspection, live?.snapshot, choices)
    }
    val declaredProxies = remember(row?.inspection) {
        row?.inspection?.getAsJsonObject("declaredGraph")?.getAsJsonArray("proxies")
            ?.mapNotNull { element ->
                val proxy = element.takeIf { it.isJsonObject }?.asJsonObject ?: return@mapNotNull null
                val name = proxy["name"]?.takeIf { it.isJsonPrimitive && it.asJsonPrimitive.isString }?.asString ?: return@mapNotNull null
                name to proxy
            }?.toMap().orEmpty()
    }
    val nodeFingerprints = remember(declaredProxies) {
        declaredProxies.mapValues { (_, proxy) -> MihomoPingCache.fingerprint(proxy.toString()) }
    }

    NimboPanel(modifier) {
        Column(Modifier.fillMaxWidth().padding(14.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
            Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
                Text(
                    t("Группы Mihomo", "Mihomo Groups"),
                    style = MaterialTheme.typography.titleSmall,
                    color = colors.textPrimary,
                    modifier = Modifier.weight(1f)
                )
                Text(
                    t("Все →", "All →"),
                    style = MaterialTheme.typography.labelSmall,
                    color = colors.accent,
                    modifier = Modifier
                        .clip(RoundedCornerShape(8.dp))
                        .clickable(onClick = onOpenMihomo)
                        .padding(horizontal = 8.dp, vertical = 4.dp)
                )
            }

            if (row == null || groups.isEmpty()) {
                Text(
                    t(
                        "Импортируйте профиль Mihomo для переключения групп свайпом.",
                        "Import a Mihomo profile to swipe and switch proxy groups from Home."
                    ),
                    style = MaterialTheme.typography.bodySmall,
                    color = colors.textSecondary
                )
                return@Column
            }

            val pagerState = rememberPagerState(pageCount = { groups.size })
            if (groups.size > 1) {
                Row(
                    Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.spacedBy(6.dp),
                    verticalAlignment = Alignment.CenterVertically
                ) {
                    Text(
                        "${pagerState.currentPage + 1}/${groups.size}",
                        style = MaterialTheme.typography.labelSmall,
                        color = colors.textSecondary
                    )
                    Text(
                        t("свайп ← / →", "swipe ← / →"),
                        style = MaterialTheme.typography.labelSmall,
                        color = colors.textSecondary.copy(alpha = 0.7f)
                    )
                }
            }

            HorizontalPager(
                state = pagerState,
                modifier = Modifier.fillMaxWidth()
            ) { pageIndex ->
                val group = groups[pageIndex]
                Column(
                    Modifier.fillMaxWidth(),
                    verticalArrangement = Arrangement.spacedBy(8.dp)
                ) {
                    Row(
                        Modifier.fillMaxWidth(),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.SpaceBetween
                    ) {
                        Text(
                            group.name,
                            style = MaterialTheme.typography.labelLarge,
                            color = colors.textPrimary,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                            modifier = Modifier.weight(1f)
                        )
                        Text(
                            group.selected.ifBlank { "—" },
                            style = MaterialTheme.typography.labelSmall,
                            color = colors.accent,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis
                        )
                    }
                    FlowRow(
                        horizontalArrangement = Arrangement.spacedBy(6.dp),
                        verticalArrangement = Arrangement.spacedBy(6.dp)
                    ) {
                        group.members.take(10).forEach { member ->
                            val selected = group.selected == member
                            val flag = extractFlagEmoji(member)
                            FilterChip(
                                selected = selected,
                                enabled = group.selectable && !ui.busy,
                                onClick = {
                                    scope.launch {
                                        ui.perform {
                                            if (ui.selectedUrl != row.profile.url ||
                                                VpnManager.selectedServer?.profileUrl != row.profile.url ||
                                                VpnManager.selectedServer?.protocol != "mihomo"
                                            ) {
                                                ui.select(row.profile)
                                            }
                                            if (live != null) {
                                                ui.control(
                                                    live.session,
                                                    "select",
                                                    JsonObject().apply {
                                                        addProperty("group", group.name)
                                                        addProperty("name", member)
                                                    }
                                                )
                                            }
                                            withContext(Dispatchers.IO) {
                                                MihomoGroupChoices.write(
                                                    context,
                                                    row.sourceHash,
                                                    group.name,
                                                    member,
                                                    nodeFingerprints[member]
                                                )
                                            }
                                            choicesVersion++
                                        }
                                    }
                                },
                                label = {
                                    Text(
                                        if (flag.isNotEmpty()) "$flag ${member.removePrefix(flag).trim()}" else member,
                                        maxLines = 1,
                                        overflow = TextOverflow.Ellipsis
                                    )
                                },
                                colors = FilterChipDefaults.filterChipColors(
                                    selectedContainerColor = colors.accent.copy(alpha = 0.20f),
                                    selectedLabelColor = colors.accent
                                )
                            )
                        }
                    }
                }
            }
        }
    }
}
