@file:OptIn(androidx.compose.foundation.layout.ExperimentalLayoutApi::class)

package com.danila.nimbo.ui.screens

import com.danila.nimbo.shared.ui.nimboIconLens
import com.danila.nimbo.shared.ui.nimboLens
import com.danila.nimbo.shared.ui.nimboSwitchLens
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.detectVerticalDragGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.IntrinsicSize
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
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
import androidx.compose.material.icons.automirrored.filled.KeyboardArrowRight
import androidx.compose.material.icons.automirrored.filled.OpenInNew
import androidx.compose.material.icons.automirrored.filled.ShowChart
import androidx.compose.material.icons.filled.Add
import androidx.compose.material.icons.filled.AutoAwesome
import androidx.compose.material.icons.filled.Check
import androidx.compose.material.icons.filled.Close
import androidx.compose.material.icons.filled.GridView
import androidx.compose.material.icons.filled.Home
import androidx.compose.material.icons.filled.Language
import androidx.compose.material.icons.filled.Layers
import androidx.compose.material.icons.filled.Memory
import androidx.compose.material.icons.filled.RestartAlt
import androidx.compose.material.icons.filled.PlayArrow
import androidx.compose.material.icons.filled.PowerSettingsNew
import androidx.compose.material.icons.filled.Public
import androidx.compose.material.icons.filled.Schedule
import androidx.compose.material.icons.filled.Settings
import androidx.compose.material.icons.filled.Tune
import androidx.compose.material.icons.filled.Wifi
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
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.PathEffect
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.luminance
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalUriHandler
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.zIndex
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LocalLifecycleOwner
import androidx.lifecycle.repeatOnLifecycle
import com.danila.nimbo.mihomo.MihomoGroupChoices
import com.danila.nimbo.mihomo.mihomoProxyGroups
import com.danila.nimbo.model.Server
import com.danila.nimbo.network.MihomoPingCache
import com.danila.nimbo.service.SubscriptionUpdateEvents
import com.danila.nimbo.shared.ui.NimboSectionButton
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

@Composable
internal fun HomeSectionButton(
    label: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    icon: ImageVector = Icons.AutoMirrored.Filled.KeyboardArrowRight
) {
    val colors = LocalNebulaColors.current
    NimboSectionButton(
        label, onClick, modifier, icon,
        accent = colors.accent, surface = colors.surface,
        textStyle = MaterialTheme.typography.labelMedium.copy(color = colors.textPrimary)
    )
}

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
        titleRu = "Быстрый выбор сервера",
        titleEn = "Quick server selection",
        descRu = "Избранное, недавние серверы и проверка сети",
        descEn = "Favorites, recent servers and network check",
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

internal fun resolveHomeWidgets(saved: List<String>): List<String> =
    parseHomeWidgetSlots(saved).flatten()

private fun contrastOnAccent(accent: Color): Color =
    if (accent.luminance() > 0.45f) Color(0xFF0E1117) else Color.White

/**
 * Dedicated «Виджеты» screen for configuring the Home dashboard hero, presets,
 * layout density/grid, widget sizes, and drag-and-drop card ordering.
 */
@Composable
internal fun NimboWidgetsScreen(
    preferencesManager: PreferencesManager,
    onOpenHome: () -> Unit,
    onBack: (() -> Unit)? = null
) {
    val colors = LocalNebulaColors.current
    val onAccent = contrastOnAccent(colors.accent)
    val homeMapLayout by preferencesManager.homeMapLayoutState
    val compactButton by preferencesManager.compactConnectButtonState
    val savedWidgets by preferencesManager.nimboHomeWidgetsState
    val widgetLayoutMode by preferencesManager.homeWidgetLayoutModeState
    val widgetDensity by preferencesManager.homeWidgetDensityState
    val widgetSizes by preferencesManager.homeWidgetSizesState
    val activeOrder = remember(savedWidgets) { resolveHomeWidgets(savedWidgets) }

    val presets = listOf(
        t("Классика Nimbo", "Nimbo Classic") to listOf("server", "subscriptions", "speed"),
        t("Умная стопка", "Smart Stack") to listOf("server", "timer+network+speed", "subscriptions"),
        t("Дашборд Pro (Glory)", "Pro Dashboard (Glory)") to listOf(
            "server",
            "timer",
            "network",
            "speed",
            "subscriptions",
            "mihomo_groups"
        ),
        t("Минимализм", "Minimal") to listOf("server", "subscriptions")
    )
    val encodedSlots = remember(savedWidgets) { encodeHomeWidgetSlots(parseHomeWidgetSlots(savedWidgets)) }

    val catalogOrder = remember(activeOrder) {
        activeOrder + HOME_WIDGET_CATALOG.map { it.id }.filterNot { it in activeOrder }
    }

    var draggedId by remember { mutableStateOf<String?>(null) }
    var dragStartIndex by remember { mutableIntStateOf(-1) }
    var dragTargetIndex by remember { mutableIntStateOf(-1) }
    var dragOffsetY by remember { mutableFloatStateOf(0f) }
    val itemHeights = remember { mutableStateMapOf<String, Int>() }
    val latestActiveOrder = androidx.compose.runtime.rememberUpdatedState(activeOrder)
    val density = androidx.compose.ui.platform.LocalDensity.current
    val itemSpacingPx = with(density) { 10.dp.toPx() }
    val scrollState = rememberScrollState()

    Column(
        modifier = Modifier
            .fillMaxWidth()
            .statusBarsPadding()
            .verticalScroll(scrollState, enabled = draggedId == null)
            .padding(horizontal = 16.dp)
            .padding(top = 8.dp, bottom = LocalFloatingNavHeight.current + 20.dp),
        verticalArrangement = Arrangement.spacedBy(16.dp)
    ) {
        NimboSubPageHeader(
            title = t("Виджеты", "Widgets"),
            subtitle = t(
                "Настраивайте карточки Главного экрана, размер и порядок",
                "Customize Home screen cards, layout, sizes & order"
            ),
            onBack = { onBack?.invoke() ?: onOpenHome() },
            showBack = onBack != null,
            horizontalPadding = 0.dp,
            trailing = {
                HomeSectionButton(t("На главную", "To Home"), onOpenHome, icon = Icons.Default.Home)
            }
        )

        // Hero section switcher with mini visual previews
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
                Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                    HeroChoiceCard(
                        title = t("Карта и 3D-Шар", "Map & 3D Globe"),
                        icon = Icons.Default.Public,
                        isMap = true,
                        selected = homeMapLayout,
                        onClick = { preferencesManager.homeMapLayout = true },
                        modifier = Modifier.weight(1f)
                    )
                    HeroChoiceCard(
                        title = t("Подключение", "Connection"),
                        icon = Icons.Default.PowerSettingsNew,
                        isMap = false,
                        selected = !homeMapLayout,
                        onClick = { preferencesManager.homeMapLayout = false },
                        modifier = Modifier.weight(1f)
                    )
                }
                if (!homeMapLayout) {
                    Row(
                        Modifier
                            .fillMaxWidth()
                            .nimboLens(RoundedCornerShape(12.dp)).clip(RoundedCornerShape(12.dp))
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
                        androidx.compose.material3.Switch(modifier = Modifier.nimboSwitchLens(),
                            checked = compactButton,
                            onCheckedChange = { preferencesManager.compactConnectButton = it }
                        )
                    }
                }
            }
        }

        // Layout & Density card
        NimboPanel(Modifier.fillMaxWidth()) {
            Column(Modifier.padding(14.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
                Text(
                    t("Компоновка и плотность", "Layout & Density"),
                    style = MaterialTheme.typography.titleSmall,
                    color = colors.textPrimary
                )
                Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                    LayoutChoiceCard(
                        title = t("Лента (1 колонка)", "Stack (1 col)"),
                        isGrid = false,
                        selected = widgetLayoutMode != "grid",
                        onClick = { preferencesManager.homeWidgetLayoutMode = "stack" },
                        modifier = Modifier.weight(1f)
                    )
                    LayoutChoiceCard(
                        title = t("Сетка (2 колонки)", "Grid (2 cols)"),
                        isGrid = true,
                        selected = widgetLayoutMode == "grid",
                        onClick = { preferencesManager.homeWidgetLayoutMode = "grid" },
                        modifier = Modifier.weight(1f)
                    )
                }
                Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    DensityPill(
                        label = t("Обычные отступы", "Comfortable"),
                        selected = widgetDensity != "compact",
                        onClick = { preferencesManager.homeWidgetDensity = "comfortable" },
                        modifier = Modifier.weight(1f)
                    )
                    DensityPill(
                        label = t("Компактно", "Compact"),
                        selected = widgetDensity == "compact",
                        onClick = { preferencesManager.homeWidgetDensity = "compact" },
                        modifier = Modifier.weight(1f)
                    )
                }
            }
        }

        // Presets with visual mini layout previews
        NimboPanel(Modifier.fillMaxWidth()) {
            Column(Modifier.padding(14.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
                Text(
                    t("Готовые наборы экрана", "Quick Layout Presets"),
                    style = MaterialTheme.typography.titleSmall,
                    color = colors.textPrimary
                )
                presets.chunked(2).forEach { rowPresets ->
                    Row(
                        Modifier
                            .fillMaxWidth()
                            .height(IntrinsicSize.Max),
                        horizontalArrangement = Arrangement.spacedBy(10.dp)
                    ) {
                        rowPresets.forEach { (title, list) ->
                            val active = encodedSlots == list
                            val flatPreset = parseHomeWidgetSlots(list).flatten()
                            Surface(
                                modifier = Modifier
                                    .weight(1f)
                                    .fillMaxHeight()
                                    .nimboLens(RoundedCornerShape(14.dp)).clip(RoundedCornerShape(14.dp))
                                    .clickable {
                                        preferencesManager.nimboHomeWidgets = list
                                        preferencesManager.showSpeed = "speed" in flatPreset
                                        preferencesManager.memoryMonitoring = "memory" in flatPreset
                                    }.nimboLens(RoundedCornerShape(14.dp)),
                                shape = RoundedCornerShape(14.dp),
                                color = if (active) colors.accent.copy(alpha = 0.14f) else colors.controlFill,
                                border = BorderStroke(
                                    width = if (active) 1.5.dp else 1.dp,
                                    color = if (active) colors.accent else colors.panelBorder
                                )
                            ) {
                                Column(
                                    Modifier.fillMaxHeight().padding(10.dp),
                                    verticalArrangement = Arrangement.spacedBy(8.dp)
                                ) {
                                    Row(
                                        Modifier.fillMaxWidth(),
                                        verticalAlignment = Alignment.CenterVertically,
                                        horizontalArrangement = Arrangement.SpaceBetween
                                    ) {
                                        Text(
                                            title,
                                            style = MaterialTheme.typography.labelMedium,
                                            fontWeight = if (active) FontWeight.Bold else FontWeight.SemiBold,
                                            color = colors.textPrimary,
                                            maxLines = 1,
                                            overflow = TextOverflow.Ellipsis,
                                            modifier = Modifier.weight(1f)
                                        )
                                        Text(
                                            "${list.size}",
                                            style = MaterialTheme.typography.labelSmall,
                                            fontWeight = FontWeight.Bold,
                                            color = if (active) onAccent else colors.textSecondary,
                                            modifier = Modifier
                                                .background(
                                                    if (active) colors.accent else colors.panelFill,
                                                    RoundedCornerShape(6.dp)
                                                )
                                                .padding(horizontal = 6.dp, vertical = 2.dp)
                                        )
                                    }
                                    PresetLayoutMiniPreview(list = list, isGrid = widgetLayoutMode == "grid")
                                }
                            }
                        }
                    }
                }
            }
        }

        // Widget catalog with drag-and-drop & per-widget sizing
        NimboPanel(Modifier.fillMaxWidth()) {
            Column(Modifier.padding(14.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.SpaceBetween
                ) {
                    Row(verticalAlignment = Alignment.CenterVertically, modifier = Modifier.weight(1f)) {
                        Icon(Icons.Default.GridView, null, Modifier.size(18.dp), tint = colors.accent)
                        Spacer(Modifier.width(8.dp))
                        Text(
                            t("Виджеты на Главной (${activeOrder.size})", "Home Widgets (${activeOrder.size})"),
                            style = MaterialTheme.typography.titleSmall,
                            color = colors.textPrimary,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis
                        )
                    }
                    Surface(modifier = Modifier.nimboLens(RoundedCornerShape(50)),
                        onClick = { preferencesManager.resetHomeWidgetsLayout() },
                        shape = RoundedCornerShape(50),
                        color = colors.controlFill,
                        border = BorderStroke(1.dp, colors.panelBorder)
                    ) {
                        Row(
                            Modifier.padding(horizontal = 9.dp, vertical = 4.dp),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(4.dp)
                        ) {
                            Icon(Icons.Default.RestartAlt, null, Modifier.size(13.dp), tint = colors.textSecondary)
                            Text(
                                t("Сбросить", "Reset"),
                                style = MaterialTheme.typography.labelSmall,
                                color = colors.textSecondary
                            )
                        }
                    }
                }
                Text(
                    t(
                        "Менять размер до 4 клеток и складывать виджеты стопкой можно прямо на Главной — нажмите «Настроить» или удерживайте любой виджет.",
                        "Resize up to 4 cells and stack widgets directly on Home — tap «Edit» or long-press any widget."
                    ),
                    style = MaterialTheme.typography.bodySmall,
                    color = colors.textSecondary
                )

                for (widgetId in catalogOrder) {
                    val spec = HOME_WIDGET_CATALOG.firstOrNull { it.id == widgetId } ?: continue
                    androidx.compose.runtime.key(widgetId) {
                        val pos = activeOrder.indexOf(widgetId)
                        val enabled = pos >= 0
                        val isDragging = draggedId == widgetId
                        val draggedH = (draggedId?.let { itemHeights[it] } ?: 160).toFloat() + itemSpacingPx
                        val targetShiftY = when {
                            isDragging || !enabled || draggedId == null || dragStartIndex < 0 || dragTargetIndex < 0 -> 0f
                            pos in (dragStartIndex + 1)..dragTargetIndex -> -draggedH
                            pos in dragTargetIndex until dragStartIndex -> draggedH
                            else -> 0f
                        }
                        val animatedShiftY by animateFloatAsState(targetValue = targetShiftY, label = "widget-shift-$widgetId")
                        val shape = RoundedCornerShape(16.dp)
                        Column(
                            modifier = Modifier
                                .fillMaxWidth()
                                .zIndex(if (isDragging) 10f else 0f)
                                .graphicsLayer {
                                    if (isDragging) {
                                        translationY = dragOffsetY
                                        scaleX = 1.02f
                                        scaleY = 1.02f
                                    } else {
                                        translationY = animatedShiftY
                                    }
                                }
                                .onSizeChanged { itemHeights[widgetId] = it.height }
                                .clip(shape)
                                .background(
                                    when {
                                        isDragging -> colors.panelFill
                                        enabled -> colors.accent.copy(alpha = 0.08f)
                                        else -> colors.controlFill.copy(alpha = 0.45f)
                                    }
                                )
                                .border(
                                    width = if (isDragging) 1.5.dp else 1.dp,
                                    color = when {
                                        isDragging -> colors.accent
                                        enabled -> colors.accent.copy(alpha = 0.42f)
                                        else -> colors.panelBorder
                                    },
                                    shape = shape
                                )
                                .padding(horizontal = 10.dp, vertical = 10.dp),
                            verticalArrangement = Arrangement.spacedBy(8.dp)
                        ) {
                            Row(
                                modifier = Modifier.fillMaxWidth(),
                                verticalAlignment = Alignment.CenterVertically
                            ) {
                                if (enabled) {
                                    Box(
                                        modifier = Modifier
                                            .size(34.dp, 44.dp)
                                            .pointerInput(widgetId) {
                                                detectVerticalDragGestures(
                                                    onDragStart = {
                                                        val order = latestActiveOrder.value
                                                        val start = order.indexOf(widgetId)
                                                        if (start >= 0) {
                                                            draggedId = widgetId
                                                            dragStartIndex = start
                                                            dragTargetIndex = start
                                                            dragOffsetY = 0f
                                                        }
                                                    },
                                                    onDragEnd = {
                                                        val order = latestActiveOrder.value
                                                        val from = dragStartIndex
                                                        val to = dragTargetIndex
                                                        if (from in order.indices && to in order.indices && from != to) {
                                                            val next = order.toMutableList()
                                                            val moved = next.removeAt(from)
                                                            next.add(to, moved)
                                                            preferencesManager.nimboHomeWidgets = next
                                                        }
                                                        draggedId = null
                                                        dragStartIndex = -1
                                                        dragTargetIndex = -1
                                                        dragOffsetY = 0f
                                                    },
                                                    onDragCancel = {
                                                        draggedId = null
                                                        dragStartIndex = -1
                                                        dragTargetIndex = -1
                                                        dragOffsetY = 0f
                                                    },
                                                    onVerticalDrag = { change, dragAmount ->
                                                        change.consume()
                                                        val order = latestActiveOrder.value
                                                        val start = dragStartIndex
                                                        if (start !in order.indices) return@detectVerticalDragGestures
                                                        dragOffsetY += dragAmount
                                                        var target = start
                                                        if (dragOffsetY > 0f) {
                                                            var acc = 0f
                                                            for (i in (start + 1) until order.size) {
                                                                val h = (itemHeights[order[i]] ?: 160).toFloat() + itemSpacingPx
                                                                if (dragOffsetY > acc + h * 0.48f) {
                                                                    target = i
                                                                    acc += h
                                                                } else break
                                                            }
                                                        } else if (dragOffsetY < 0f) {
                                                            var acc = 0f
                                                            for (i in (start - 1) downTo 0) {
                                                                val h = (itemHeights[order[i]] ?: 160).toFloat() + itemSpacingPx
                                                                if (-dragOffsetY > acc + h * 0.48f) {
                                                                    target = i
                                                                    acc += h
                                                                } else break
                                                            }
                                                        }
                                                        dragTargetIndex = target
                                                    }
                                                )
                                            },
                                        contentAlignment = Alignment.Center
                                    ) {
                                        DragGripDots(color = if (isDragging) colors.accent else colors.textSecondary)
                                    }
                                    Spacer(Modifier.width(4.dp))
                                }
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
                                            if (activeOrder.size > 1) {
                                                val next = activeOrder.filterNot { it == widgetId }
                                                preferencesManager.nimboHomeWidgets = next
                                                if (widgetId == "speed") preferencesManager.showSpeed = false
                                                if (widgetId == "memory") preferencesManager.memoryMonitoring = false
                                            }
                                        },
                                        enabled = activeOrder.size > 1,
                                        modifier = Modifier.size(30.dp).nimboIconLens()
                                    ) {
                                        Icon(Icons.Default.Close, t("Убрать", "Remove"), Modifier.size(16.dp), tint = colors.textSecondary)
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
                                        modifier = Modifier.height(32.dp).nimboLens(RoundedCornerShape(10.dp))
                                    ) {
                                        Icon(Icons.Default.Add, null, Modifier.size(15.dp))
                                        Spacer(Modifier.width(4.dp))
                                        Text(t("Добавить", "Add"), style = MaterialTheme.typography.labelSmall)
                                    }
                                }
                            }
                            if (enabled) {
                                val (c, r) = parseWidgetCells(widgetSizes, widgetId)
                                Row(
                                    Modifier.fillMaxWidth(),
                                    verticalAlignment = Alignment.CenterVertically,
                                    horizontalArrangement = Arrangement.SpaceBetween
                                ) {
                                    Text(
                                        t("Размер сетки (меняется на Главной):", "Grid size (drag on Home):"),
                                        style = MaterialTheme.typography.labelSmall,
                                        color = colors.textSecondary
                                    )
                                    Text(
                                        "${c}×${r}",
                                        style = MaterialTheme.typography.labelSmall,
                                        fontWeight = FontWeight.Bold,
                                        color = colors.accent,
                                        modifier = Modifier
                                            .background(colors.accent.copy(alpha = 0.14f), RoundedCornerShape(7.dp))
                                            .padding(horizontal = 8.dp, vertical = 2.dp)
                                    )
                                }
                            }
                            HomeWidgetMiniPreview(widgetId = widgetId, widgetSize = widgetSizeBucket(
                                parseWidgetCells(widgetSizes, widgetId).first,
                                parseWidgetCells(widgetSizes, widgetId).second,
                                widgetDensity == "compact"
                            ))
                        }
                    }
                }
            }
        }
    }
}

@Composable
private fun DragGripDots(color: Color) {
    Canvas(Modifier.size(14.dp, 20.dp)) {
        val r = 1.6.dp.toPx()
        val colGap = 5.dp.toPx()
        val rowGap = 5.dp.toPx()
        val startX = (size.width - colGap) / 2f
        val startY = (size.height - rowGap * 2f) / 2f
        for (row in 0..2) {
            for (col in 0..1) {
                drawCircle(
                    color = color,
                    radius = r,
                    center = Offset(startX + col * colGap, startY + row * rowGap)
                )
            }
        }
    }
}

@Composable
private fun HeroChoiceCard(
    title: String,
    icon: ImageVector,
    isMap: Boolean,
    selected: Boolean,
    onClick: () -> Unit,
    modifier: Modifier = Modifier
) {
    val colors = LocalNebulaColors.current
    val shape = RoundedCornerShape(14.dp)
    Surface(
        modifier = modifier.clip(shape).clickable(onClick = onClick).nimboLens(shape),
        shape = shape,
        color = if (selected) colors.accent.copy(alpha = 0.14f) else colors.controlFill,
        border = BorderStroke(if (selected) 1.5.dp else 1.dp, if (selected) colors.accent else colors.panelBorder)
    ) {
        Column(
            Modifier.padding(10.dp),
            verticalArrangement = Arrangement.spacedBy(8.dp)
        ) {
            HeroMiniPreview(isMap = isMap, accent = colors.accent, ink = colors.textPrimary, dim = colors.textSecondary, bg = colors.background)
            Row(
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(6.dp)
            ) {
                Icon(
                    icon,
                    null,
                    Modifier.size(16.dp),
                    tint = if (selected) colors.accent else colors.textSecondary
                )
                Text(
                    title,
                    style = MaterialTheme.typography.labelMedium,
                    fontWeight = if (selected) FontWeight.Bold else FontWeight.Medium,
                    color = colors.textPrimary,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis
                )
            }
        }
    }
}

@Composable
private fun HeroMiniPreview(isMap: Boolean, accent: Color, ink: Color, dim: Color, bg: Color) {
    val colors = LocalNebulaColors.current
    Canvas(
        Modifier
            .fillMaxWidth()
            .height(54.dp)
            .clip(RoundedCornerShape(10.dp))
            .background(bg.copy(alpha = 0.85f))
            .border(1.dp, colors.panelBorder.copy(alpha = 0.6f), RoundedCornerShape(10.dp))
    ) {
        val w = size.width
        val h = size.height
        if (isMap) {
            for (r in 0..4) {
                for (c in 0..11) {
                    val keep = (c in 1..3 && r in 1..3) || (c in 5..9 && r in 0..3) || (c in 9..10 && r == 4)
                    if (keep) {
                        drawCircle(
                            color = dim.copy(alpha = 0.35f),
                            radius = 1.6.dp.toPx(),
                            center = Offset(w * (0.09f + c * 0.075f), h * (0.18f + r * 0.16f))
                        )
                    }
                }
            }
            val p1 = Offset(w * 0.30f, h * 0.56f)
            val p2 = Offset(w * 0.72f, h * 0.34f)
            drawLine(
                color = accent,
                start = p1,
                end = p2,
                strokeWidth = 1.6.dp.toPx(),
                pathEffect = PathEffect.dashPathEffect(floatArrayOf(6f, 5f))
            )
            drawCircle(accent.copy(alpha = 0.25f), radius = 6.dp.toPx(), center = p1)
            drawCircle(accent, radius = 3.dp.toPx(), center = p1)
            drawCircle(ink.copy(alpha = 0.9f), radius = 3.dp.toPx(), center = p2)
        } else {
            val c = Offset(w / 2f, h / 2f)
            drawCircle(accent.copy(alpha = 0.14f), radius = 21.dp.toPx(), center = c)
            drawCircle(accent.copy(alpha = 0.35f), radius = 15.dp.toPx(), center = c, style = Stroke(1.2.dp.toPx()))
            drawCircle(colors.panelFill, radius = 12.dp.toPx(), center = c)
            drawArc(
                color = accent,
                startAngle = -55f,
                sweepAngle = 290f,
                useCenter = false,
                topLeft = Offset(c.x - 5.dp.toPx(), c.y - 5.dp.toPx()),
                size = androidx.compose.ui.geometry.Size(10.dp.toPx(), 10.dp.toPx()),
                style = Stroke(1.8.dp.toPx(), cap = StrokeCap.Round)
            )
            drawLine(accent, Offset(c.x, c.y - 7.dp.toPx()), Offset(c.x, c.y - 1.dp.toPx()), strokeWidth = 1.8.dp.toPx(), cap = StrokeCap.Round)
        }
    }
}

@Composable
private fun LayoutChoiceCard(
    title: String,
    isGrid: Boolean,
    selected: Boolean,
    onClick: () -> Unit,
    modifier: Modifier = Modifier
) {
    val colors = LocalNebulaColors.current
    val shape = RoundedCornerShape(12.dp)
    Surface(
        modifier = modifier.clip(shape).clickable(onClick = onClick).nimboLens(shape),
        shape = shape,
        color = if (selected) colors.accent.copy(alpha = 0.14f) else colors.controlFill,
        border = BorderStroke(if (selected) 1.5.dp else 1.dp, if (selected) colors.accent else colors.panelBorder)
    ) {
        Row(
            Modifier.padding(horizontal = 10.dp, vertical = 9.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(8.dp)
        ) {
            Column(
                Modifier
                    .size(26.dp, 22.dp)
                    .background(colors.background.copy(alpha = 0.7f), RoundedCornerShape(6.dp))
                    .padding(3.dp),
                verticalArrangement = Arrangement.spacedBy(2.dp)
            ) {
                Box(Modifier.fillMaxWidth().height(4.dp).background(if (selected) colors.accent else colors.textSecondary, RoundedCornerShape(2.dp)))
                if (isGrid) {
                    Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(2.dp)) {
                        Box(Modifier.weight(1f).height(6.dp).background(if (selected) colors.accent.copy(alpha = 0.65f) else colors.textSecondary.copy(alpha = 0.55f), RoundedCornerShape(2.dp)))
                        Box(Modifier.weight(1f).height(6.dp).background(if (selected) colors.accent.copy(alpha = 0.65f) else colors.textSecondary.copy(alpha = 0.55f), RoundedCornerShape(2.dp)))
                    }
                } else {
                    Box(Modifier.fillMaxWidth().height(4.dp).background(if (selected) colors.accent.copy(alpha = 0.65f) else colors.textSecondary.copy(alpha = 0.55f), RoundedCornerShape(2.dp)))
                }
            }
            Text(
                title,
                style = MaterialTheme.typography.labelMedium,
                fontWeight = if (selected) FontWeight.Bold else FontWeight.Medium,
                color = colors.textPrimary,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis
            )
        }
    }
}

@Composable
private fun DensityPill(
    label: String,
    selected: Boolean,
    onClick: () -> Unit,
    modifier: Modifier = Modifier
) {
    val colors = LocalNebulaColors.current
    val onAccent = contrastOnAccent(colors.accent)
    Box(
        modifier = modifier
            .nimboLens(RoundedCornerShape(10.dp)).clip(RoundedCornerShape(10.dp))
            .background(if (selected) colors.accent else colors.controlFill)
            .border(1.dp, if (selected) colors.accent else colors.panelBorder, RoundedCornerShape(10.dp))
            .clickable(onClick = onClick)
            .padding(vertical = 7.dp),
        contentAlignment = Alignment.Center
    ) {
        Text(
            label,
            style = MaterialTheme.typography.labelSmall,
            fontWeight = if (selected) FontWeight.Bold else FontWeight.Medium,
            color = if (selected) onAccent else colors.textSecondary
        )
    }
}

@Composable
private fun PresetLayoutMiniPreview(list: List<String>, isGrid: Boolean) {
    val colors = LocalNebulaColors.current
    Column(
        Modifier
            .fillMaxWidth()
            .background(colors.background.copy(alpha = 0.7f), RoundedCornerShape(8.dp))
            .border(1.dp, colors.panelBorder.copy(alpha = 0.6f), RoundedCornerShape(8.dp))
            .padding(6.dp),
        verticalArrangement = Arrangement.spacedBy(4.dp)
    ) {
        val visible = list.take(5)
        var i = 0
        while (i < visible.size) {
            val id = visible[i]
            val next = visible.getOrNull(i + 1)
            val pairable = setOf("timer", "network", "speed", "memory")
            if (isGrid && id in pairable && next in pairable) {
                Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(4.dp)) {
                    PresetMiniBlock(id, Modifier.weight(1f))
                    PresetMiniBlock(next!!, Modifier.weight(1f))
                }
                i += 2
            } else {
                PresetMiniBlock(id, Modifier.fillMaxWidth())
                i += 1
            }
        }
    }
}

@Composable
private fun PresetMiniBlock(widgetId: String, modifier: Modifier) {
    val colors = LocalNebulaColors.current
    val parts = widgetId.split('+').filter { it.isNotBlank() }
    val isStack = parts.size > 1
    val lead = parts.firstOrNull().orEmpty()
    val label = if (isStack) {
        t("Стопка · ${parts.size}", "Stack · ${parts.size}")
    } else when (lead) {
        "server" -> t("Сервер", "Server")
        "subscriptions" -> t("Подписки", "Subs")
        "mihomo_groups" -> "Mihomo"
        "timer" -> t("Время", "Time")
        "network" -> t("Сеть", "Net")
        "speed" -> t("Скорость", "Speed")
        else -> t("Память", "RAM")
    }
    Row(
        modifier
            .background(colors.surface.copy(alpha = 0.9f), RoundedCornerShape(5.dp))
            .border(0.7.dp, colors.panelBorder.copy(alpha = 0.7f), RoundedCornerShape(5.dp))
            .padding(horizontal = 6.dp, vertical = 3.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.SpaceBetween
    ) {
        Text(label, fontSize = 9.sp, lineHeight = 10.sp, color = colors.textSecondary, maxLines = 1)
        Box(
            Modifier
                .size(if (widgetId == "subscriptions") 20.dp else 10.dp, 3.dp)
                .background(colors.accent.copy(alpha = 0.6f), RoundedCornerShape(2.dp))
        )
    }
}

@Composable
private fun HomeWidgetMiniPreview(widgetId: String, widgetSize: String = "medium") {
    val colors = LocalNebulaColors.current
    val shape = RoundedCornerShape(12.dp)
    val verticalPad = when (widgetSize) {
        "compact" -> 5.dp
        "large" -> 12.dp
        else -> 8.dp
    }
    val sparkHeight = when (widgetSize) {
        "compact" -> 12.dp
        "large" -> 30.dp
        else -> 20.dp
    }
    Box(
        modifier = Modifier
            .fillMaxWidth()
            .clip(shape)
            .background(colors.background.copy(alpha = 0.65f))
            .border(1.dp, colors.panelBorder.copy(alpha = 0.7f), shape)
            .padding(horizontal = 10.dp, vertical = verticalPad)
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
                    if (widgetSize != "compact") {
                        Text("VLESS · 42 ms", style = MaterialTheme.typography.labelSmall, color = colors.textSecondary)
                    }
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
                if (widgetSize != "compact") {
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
            }
            "timer" -> Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.SpaceBetween) {
                Column {
                    Text(t("ВРЕМЯ СЕССИИ", "SESSION TIME"), style = MaterialTheme.typography.labelSmall, color = colors.textSecondary, fontSize = 9.sp)
                    Text(
                        "00:42:17",
                        style = if (widgetSize == "compact") MaterialTheme.typography.titleSmall else MaterialTheme.typography.titleMedium,
                        fontWeight = FontWeight.Bold,
                        color = colors.textPrimary
                    )
                }
                Icon(Icons.Default.Schedule, null, Modifier.size(18.dp), tint = colors.accent)
            }
            "network" -> Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.SpaceBetween) {
                Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
                    Text(t("СЕТЬ · Защищено", "NETWORK · Protected"), style = MaterialTheme.typography.labelMedium, color = colors.accent)
                    if (widgetSize != "compact") {
                        Text("TUN · DNS-over-HTTPS", style = MaterialTheme.typography.labelSmall, color = colors.textSecondary)
                    }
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
                MiniSparklinePreview(values = listOf(0.25f, 0.42f, 0.36f, 0.68f, 0.55f, 0.85f, 0.72f, 0.90f), color = colors.accent, chartHeight = sparkHeight)
            }
            "memory" -> Column(Modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
                    Text(t("Память ядра", "Core memory"), style = MaterialTheme.typography.labelMedium, color = colors.textPrimary)
                    Text("48.2 MB", style = MaterialTheme.typography.labelSmall, color = colors.accent, fontWeight = FontWeight.SemiBold)
                }
                MiniSparklinePreview(values = listOf(0.45f, 0.48f, 0.52f, 0.50f, 0.56f, 0.54f, 0.58f, 0.57f), color = colors.accent, chartHeight = sparkHeight)
            }
        }
    }
}

@Composable
private fun MiniSparklinePreview(values: List<Float>, color: Color, chartHeight: androidx.compose.ui.unit.Dp = 20.dp) {
    Canvas(Modifier.fillMaxWidth().height(chartHeight)) {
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
                    modifier = Modifier.fillMaxWidth().padding(vertical = 3.dp).nimboLens(RoundedCornerShape(12.dp))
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
            modifier = Modifier.height(32.dp).nimboLens(RoundedCornerShape(50), interactive = false),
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
                    .clickable { showGeminiMenu = true }.nimboLens(RoundedCornerShape(50)),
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
    modifier: Modifier = Modifier,
    widgetSize: String = "medium"
) {
    val colors = LocalNebulaColors.current
    val compact = widgetSize == "compact"
    val large = widgetSize == "large"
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
        Box(
            modifier = Modifier
                .fillMaxSize()
                .padding(
                    horizontal = if (compact) 12.dp else 16.dp,
                    vertical = if (compact) 8.dp else 12.dp
                ),
            contentAlignment = Alignment.CenterStart
        ) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.SpaceBetween
            ) {
                Column(
                    modifier = Modifier.weight(1f),
                    verticalArrangement = Arrangement.spacedBy(if (compact) 2.dp else 6.dp)
                ) {
                    Text(
                        t("ВРЕМЯ СЕССИИ", "SESSION TIME"),
                        style = MaterialTheme.typography.labelSmall,
                        color = colors.textSecondary,
                        letterSpacing = 0.8.sp,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis
                    )
                    Text(
                        formatted,
                        style = when {
                            compact -> MaterialTheme.typography.titleLarge
                            large -> MaterialTheme.typography.displaySmall
                            else -> MaterialTheme.typography.headlineMedium
                        },
                        fontWeight = FontWeight.Bold,
                        color = if (vpnState == VpnState.CONNECTED) colors.textPrimary else colors.textSecondary,
                        maxLines = 1
                    )
                    if (large) {
                        Text(
                            if (vpnState == VpnState.CONNECTED) t("Активная сессия VPN", "Active VPN session")
                            else t("Ожидание подключения", "Waiting for connection"),
                            style = MaterialTheme.typography.labelSmall,
                            color = if (vpnState == VpnState.CONNECTED) colors.accent else colors.textSecondary,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis
                        )
                    }
                }
                Spacer(Modifier.width(8.dp))
                Box(
                    Modifier
                        .size(if (compact) 30.dp else if (large) 44.dp else 36.dp)
                        .background(
                            if (vpnState == VpnState.CONNECTED) colors.accent.copy(alpha = 0.16f) else colors.controlFill,
                            RoundedCornerShape(if (compact) 9.dp else 12.dp)
                        ),
                    contentAlignment = Alignment.Center
                ) {
                    Icon(
                        Icons.Default.Schedule,
                        null,
                        Modifier.size(if (compact) 15.dp else if (large) 22.dp else 18.dp),
                        tint = if (vpnState == VpnState.CONNECTED) colors.accent else colors.textSecondary
                    )
                }
            }
        }
    }
}

@Composable
internal fun HomeNetworkCard(
    vpnState: VpnState,
    preferencesManager: PreferencesManager,
    server: Server?,
    modifier: Modifier = Modifier,
    widgetSize: String = "medium"
) {
    val colors = LocalNebulaColors.current
    val compact = widgetSize == "compact"
    val large = widgetSize == "large"
    val active = vpnState == VpnState.CONNECTED
    val standalone = active && DpiBypassOverlay.isLocalBypassServer(server)
    val dnsMode = preferencesManager.vpnDnsMode
    val adBlock = preferencesManager.adBlockingEnabled
    val bypassOn by preferencesManager.bypassYtDiscordState

    NimboPanel(modifier) {
        Column(
            Modifier
                .fillMaxSize()
                .padding(horizontal = if (compact) 12.dp else 15.dp, vertical = if (compact) 9.dp else 13.dp),
            verticalArrangement = if (large) Arrangement.SpaceBetween else Arrangement.Center
        ) {
            Column(verticalArrangement = Arrangement.spacedBy(if (compact) 3.dp else 6.dp)) {
                Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.SpaceBetween) {
                    Text(
                        t("СЕТЬ", "NETWORK"),
                        style = MaterialTheme.typography.labelSmall,
                        color = colors.textSecondary,
                        letterSpacing = 0.8.sp
                    )
                    Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(5.dp)) {
                        Box(
                            Modifier.size(6.dp).background(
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
                            style = MaterialTheme.typography.labelSmall,
                            color = if (active) colors.accent else colors.textSecondary,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis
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
            }
            if (!compact) {
                Spacer(Modifier.height(6.dp))
                FlowRow(horizontalArrangement = Arrangement.spacedBy(6.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
                    NetworkTagChip(t("DNS: $dnsMode", "DNS: $dnsMode"))
                    if (adBlock) NetworkTagChip(t("AdBlock вкл", "AdBlock on"))
                    if (bypassOn) NetworkTagChip("Discord · YT")
                    NetworkTagChip(preferencesManager.vpnIpType.uppercase())
                }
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
    modifier: Modifier = Modifier,
    widgetSize: String = "medium"
) {
    val compact = widgetSize == "compact"
    val maxChips = when (widgetSize) {
        "compact" -> 6
        "large" -> 16
        else -> 10
    }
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
        Column(Modifier.fillMaxWidth().padding(if (compact) 11.dp else 14.dp), verticalArrangement = Arrangement.spacedBy(if (compact) 7.dp else 10.dp)) {
            Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
                Text(
                    t("Группы Mihomo", "Mihomo Groups"),
                    style = MaterialTheme.typography.titleSmall,
                    color = colors.textPrimary,
                    modifier = Modifier.weight(1f)
                )
                HomeSectionButton(t("Все", "All"), onOpenMihomo)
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
                        group.members.take(maxChips).forEach { member ->
                            val selected = group.selected == member
                            val flag = extractFlagEmoji(member)
                            FilterChip(modifier = Modifier.nimboLens(androidx.compose.material3.MaterialTheme.shapes.small, visualHeight = 32.dp),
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
