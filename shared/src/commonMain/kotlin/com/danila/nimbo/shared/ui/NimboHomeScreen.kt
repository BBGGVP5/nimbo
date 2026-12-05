package com.danila.nimbo.shared.ui

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicText
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.DarkMode
import androidx.compose.material3.Icon
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp

@Composable
internal fun NimboHomeScreen(
    state: NimboUiState,
    actions: NimboUiActions,
    onOpenProfiles: () -> Unit
) {
    var expanded by rememberSaveable(state.activeProfileName) { mutableStateOf(false) }
    var boardLocked by remember { mutableStateOf(false) }

    NimboPullRefresh(
        refreshing = state.profileRefreshing,
        enabled = state.profileCount > 0 && !boardLocked,
        onRefresh = actions.onRefreshProfile,
        modifier = Modifier.fillMaxSize()
    ) {
        LazyColumn(
            modifier = Modifier.fillMaxSize().nimboScreenPadding(),
            userScrollEnabled = !boardLocked,
            contentPadding = PaddingValues(
                top = LocalNimboContentTop.current,
                bottom = LocalNimboContentBottom.current
            ),
            verticalArrangement = Arrangement.spacedBy(10.dp)
        ) {
            item(key = "home-header") { HomeHeader(state, actions) }
            item(key = "home-hero") { NimboConnectionPanel(state, actions) }
            item(key = "home-widget-board") {
                NimboSharedInteractiveWidgetBoard(
                    savedWidgets = state.homeWidgets,
                    widgetSizes = state.homeWidgetSizes,
                    layoutMode = state.homeWidgetLayoutMode,
                    dense = state.homeWidgetDensity == "compact",
                    onSaveWidgets = { list ->
                        actions.onSetAppearance("homeWidgets", encodeSharedHomeWidgets(list))
                    },
                    onSaveSizes = { map ->
                        actions.onSetAppearance("homeWidgetSizes", encodeSharedHomeWidgetSizes(map))
                    },
                    onResetLayout = {
                        actions.onSetAppearance("resetHomeWidgets", "true")
                    },
                    onInteractionLockChange = { locked -> boardLocked = locked }
                ) { widgetId, cols, rows, inStack, modifier ->
                    when (widgetId) {
                        "subscriptions" -> HomeSubscriptionsWidget(
                            state = state,
                            actions = actions,
                            expanded = expanded,
                            onToggleExpand = { expanded = !expanded },
                            onOpenProfiles = onOpenProfiles,
                            cols = cols,
                            inStack = inStack,
                            modifier = modifier
                        )
                        "timer" -> HomeTimerWidget(
                            state = state,
                            cols = cols,
                            rows = rows,
                            modifier = modifier
                        )
                        "network" -> HomeNetworkWidget(
                            state = state,
                            cols = cols,
                            rows = rows,
                            modifier = modifier
                        )
                        "speed" -> HomeSpeedWidget(
                            state = state,
                            cols = cols,
                            rows = rows,
                            modifier = modifier
                        )
                        "memory" -> HomeMemoryWidget(
                            state = state,
                            cols = cols,
                            rows = rows,
                            modifier = modifier
                        )
                        "server" -> HomeQuickServerWidget(
                            state = state,
                            actions = actions,
                            onOpenProfiles = onOpenProfiles,
                            cols = cols,
                            inStack = inStack,
                            modifier = modifier
                        )
                    }
                }
            }
        }
    }
}

@Composable
private fun HomeHeader(state: NimboUiState, actions: NimboUiActions) {
    val dark = LocalNimboDark.current
    val fontScale = LocalDensity.current.fontScale
    val controls: @Composable () -> Unit = {
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            Box(
                Modifier.size(44.dp).clip(CircleShape).border(1.dp, NimboPalette.Border, CircleShape)
                    .background(NimboPalette.Surface).semantics { contentDescription = "Переключить тему" }
                    .nimboClickable { actions.onSetAppearance("themeMode", if (dark) "light" else "dark") },
                contentAlignment = Alignment.Center
            ) {
                Icon(Icons.Default.DarkMode, null, Modifier.size(20.dp), tint = NimboPalette.Text)
            }
            Box(
                Modifier.size(44.dp).clip(CircleShape).border(1.dp, NimboPalette.Border, CircleShape)
                    .background(NimboPalette.Surface).semantics { contentDescription = "Добавить" }
                    .nimboClickable(onClick = actions.onAddProfile),
                contentAlignment = Alignment.Center
            ) {
                NimboIcon(NimboIconName.ADD, Modifier.size(22.dp))
            }
        }
    }
    val brand: @Composable (Modifier) -> Unit = { modifier ->
        Column(modifier, verticalArrangement = Arrangement.spacedBy(2.dp)) {
            BasicText("nimbo", style = NimboTitleStyle.copy(fontWeight = FontWeight.Bold))
            BasicText(
                "v${state.appVersion.removePrefix("v").replace("-beta.", " β")}",
                style = NimboBodyStyle.copy(fontSize = 11.sp, lineHeight = 14.sp)
            )
        }
    }
    BoxWithConstraints(Modifier.fillMaxWidth()) {
        if (maxWidth < (170 + 25 * fontScale).dp) {
            Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
                brand(Modifier.fillMaxWidth())
                Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.End) { controls() }
            }
        } else {
            Row(
                Modifier.fillMaxWidth(),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(12.dp)
            ) {
                brand(Modifier.weight(1f))
                controls()
            }
        }
    }
}

@Composable
private fun HomeSubscriptionsWidget(
    state: NimboUiState,
    actions: NimboUiActions,
    expanded: Boolean,
    onToggleExpand: () -> Unit,
    onOpenProfiles: () -> Unit,
    cols: Int,
    inStack: Boolean,
    modifier: Modifier = Modifier
) {
    val content: @Composable () -> Unit = {
        Column(
            modifier = Modifier.fillMaxWidth(),
            verticalArrangement = Arrangement.spacedBy(8.dp)
        ) {
            if (!inStack && cols >= 3) {
                Row(
                    Modifier.fillMaxWidth().heightIn(min = 32.dp),
                    verticalAlignment = Alignment.CenterVertically
                ) {
                    BasicText(
                        "Мои подписки",
                        Modifier.weight(1f).alignByBaseline(),
                        style = NimboSectionTitleStyle,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis
                    )
                    Box(
                        Modifier.alignByBaseline()
                            .nimboClickable(onClick = onOpenProfiles)
                            .padding(vertical = 6.dp)
                    ) {
                        BasicText("Все профили ↗", style = NimboBodyStyle.copy(fontSize = 12.sp))
                    }
                }
            }
            if (state.profileCount == 0) {
                NimboAddProfileCard(actions)
            } else {
                NimboSubscriptionHeader(state, actions, expanded, onToggleExpand)
                if (expanded) {
                    AutoFastestCard(
                        servers = state.servers,
                        searching = state.pingInProgress,
                        onConnect = actions.onConnectFastest,
                        autoSelected = state.activeServerId == "nimbo:auto"
                    )
                    state.servers.forEach { server ->
                        ProfileServerCard(
                            server = server,
                            favorite = server.id in state.favoriteServerIds,
                            onSelect = actions.onSelectServer,
                            onToggleFavorite = actions.onToggleFavorite,
                            onPing = actions.onPingServer
                        )
                    }
                }
            }
        }
    }

    if (inStack) {
        MonitorPanel(modifier = modifier) {
            Box(Modifier.fillMaxWidth().padding(10.dp)) { content() }
        }
    } else {
        Box(modifier = modifier) { content() }
    }
}

@Composable
private fun HomeTimerWidget(
    state: NimboUiState,
    cols: Int,
    rows: Int,
    modifier: Modifier = Modifier
) {
    val connected = state.vpnState == "connected"
    val connecting = state.vpnState == "connecting" || state.vpnState == "preparing"
    val duration = state.connectionDuration.ifBlank { "00:00:00" }
    val statusLabel = when {
        connected -> "Активная сессия"
        connecting -> "Подключение…"
        else -> "Ожидание"
    }
    val statusColor = when {
        connected -> NimboPalette.Green
        connecting -> NimboPalette.Accent
        else -> NimboPalette.TextTertiary
    }

    MonitorPanel(modifier = modifier) {
        Column(
            modifier = Modifier
                .fillMaxSize()
                .padding(horizontal = if (cols <= 2) 12.dp else 16.dp, vertical = if (rows <= 1) 10.dp else 14.dp),
            verticalArrangement = Arrangement.SpaceBetween
        ) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.SpaceBetween
            ) {
                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(5.dp)
                ) {
                    Box(Modifier.size(7.dp).background(statusColor, CircleShape))
                    BasicText(
                        text = if (cols <= 1) "ВРЕМЯ" else "ВРЕМЯ СЕССИИ",
                        style = NimboBodyStyle.copy(
                            fontSize = 10.sp,
                            fontWeight = FontWeight.SemiBold,
                            color = NimboPalette.TextSecondary
                        ),
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis
                    )
                }
                if (cols >= 2) {
                    NimboIcon(NimboIconName.TIMER, Modifier.size(15.dp), statusColor)
                }
            }
            BasicText(
                text = duration,
                style = NimboTitleStyle.copy(
                    fontSize = when {
                        cols <= 1 -> 15.sp
                        rows >= 2 -> 28.sp
                        else -> 21.sp
                    },
                    lineHeight = if (rows >= 2) 32.sp else 24.sp,
                    fontWeight = FontWeight.Bold,
                    color = if (connected) NimboPalette.Text else NimboPalette.TextSecondary
                ),
                maxLines = 1,
                overflow = TextOverflow.Ellipsis
            )
            if (rows >= 2) {
                BasicText(
                    text = statusLabel,
                    style = NimboBodyStyle.copy(fontSize = 12.sp, color = statusColor),
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis
                )
            }
        }
    }
}

@Composable
private fun HomeNetworkWidget(
    state: NimboUiState,
    cols: Int,
    rows: Int,
    modifier: Modifier = Modifier
) {
    val connected = state.vpnState == "connected"
    val dnsLabel = when (state.routingDns.lowercase()) {
        "google" -> "Google DNS"
        "adguard" -> "AdGuard"
        "system" -> "Системный"
        else -> "Cloudflare"
    }
    val activeServer = state.servers.firstOrNull { it.id == state.activeServerId }
    val protoLabel = activeServer?.protocol?.uppercase()?.takeIf { it.isNotBlank() } ?: "TUN"
    val badgeColor = if (connected) NimboPalette.Green else NimboPalette.TextTertiary

    MonitorPanel(modifier = modifier) {
        Column(
            modifier = Modifier
                .fillMaxSize()
                .padding(horizontal = if (cols <= 2) 12.dp else 16.dp, vertical = if (rows <= 1) 10.dp else 14.dp),
            verticalArrangement = Arrangement.SpaceBetween
        ) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.SpaceBetween
            ) {
                BasicText(
                    text = if (cols <= 1) "СЕТЬ" else "СЕТЬ И ЗАЩИТА",
                    style = NimboBodyStyle.copy(
                        fontSize = 10.sp,
                        fontWeight = FontWeight.SemiBold,
                        color = NimboPalette.TextSecondary
                    ),
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis
                )
                NimboIcon(NimboIconName.NETWORK, Modifier.size(15.dp), badgeColor)
            }

            Column(verticalArrangement = Arrangement.spacedBy(3.dp)) {
                BasicText(
                    text = if (connected) "Туннель защищён" else "Туннель выключен",
                    style = NimboSectionTitleStyle.copy(
                        fontSize = if (cols <= 2) 13.sp else 15.sp,
                        color = if (connected) NimboPalette.Text else NimboPalette.TextSecondary
                    ),
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis
                )
                val summary = buildList {
                    add(protoLabel)
                    if (cols >= 2) add(dnsLabel)
                    if (state.adBlockingEnabled) add("AdBlock")
                }.joinToString(" · ")
                BasicText(
                    text = summary,
                    style = NimboBodyStyle.copy(fontSize = 11.sp, color = NimboPalette.TextSecondary),
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis
                )
            }

            if (rows >= 2) {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.spacedBy(6.dp)
                ) {
                    NetworkChip(if (state.routingBypassLocal) "Локальные: напрямую" else "Всё через VPN")
                    if (state.adBlockingEnabled) {
                        NetworkChip("Реклама: блок")
                    }
                }
            }
        }
    }
}

@Composable
private fun NetworkChip(label: String) {
    Box(
        modifier = Modifier
            .clip(RoundedCornerShape(8.dp))
            .background(NimboPalette.Control)
            .border(1.dp, NimboPalette.Border, RoundedCornerShape(8.dp))
            .padding(horizontal = 8.dp, vertical = 4.dp)
    ) {
        BasicText(
            text = label,
            style = NimboBodyStyle.copy(fontSize = 10.sp, color = NimboPalette.TextSecondary),
            maxLines = 1,
            overflow = TextOverflow.Ellipsis
        )
    }
}

@Composable
private fun HomeQuickServerWidget(
    state: NimboUiState,
    actions: NimboUiActions,
    onOpenProfiles: () -> Unit,
    cols: Int,
    inStack: Boolean,
    modifier: Modifier = Modifier
) {
    val activeServer = state.servers.firstOrNull { it.id == state.activeServerId }
    val title = activeServer?.name ?: state.activeServerName.ifBlank { "Выберите сервер" }
    val subtitle = activeServer?.connectionLabel?.takeIf { it.isNotBlank() }
        ?: if (state.serverCount > 0) "${state.serverCount} серверов" else "Добавьте подписку"
    val pingText = activeServer?.pingLabel ?: "—"

    MonitorPanel(
        modifier = modifier,
        onClick = { if (state.profileCount == 0) actions.onAddProfile() else onOpenProfiles() }
    ) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 14.dp, vertical = if (inStack) 14.dp else 12.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(10.dp)
        ) {
            Box(
                modifier = Modifier
                    .size(34.dp)
                    .clip(CircleShape)
                    .background(NimboPalette.Control)
                    .border(1.dp, NimboPalette.Border, CircleShape),
                contentAlignment = Alignment.Center
            ) {
                NimboIcon(
                    NimboIconName.PROFILES,
                    Modifier.size(18.dp),
                    if (state.vpnState == "connected") NimboPalette.Accent else NimboPalette.TextSecondary
                )
            }
            Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
                BasicText(
                    text = title,
                    style = NimboSectionTitleStyle.copy(fontSize = 14.sp),
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis
                )
                BasicText(
                    text = subtitle,
                    style = NimboBodyStyle.copy(fontSize = 11.sp),
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis
                )
            }
            if (cols >= 3) {
                BasicText(
                    text = pingText,
                    style = NimboBodyStyle.copy(
                        fontSize = 12.sp,
                        fontWeight = FontWeight.SemiBold,
                        color = NimboPalette.Text
                    )
                )
            }
            BasicText("›", style = NimboSectionTitleStyle.copy(color = NimboPalette.TextSecondary))
        }
    }
}

internal val NimboUiState.showHomeSpeedMonitor: Boolean
    get() = vpnState == "connected" && showSpeedWidget

internal val NimboUiState.showHomeMemoryMonitor: Boolean
    get() = vpnState == "connected" && showMemoryWidget && memoryMb > 0

@Composable
private fun HomeSpeedWidget(
    state: NimboUiState,
    cols: Int,
    rows: Int,
    modifier: Modifier = Modifier
) {
    val download = if (state.vpnState == "connected") state.downloadSpeed else 0L
    val upload = if (state.vpnState == "connected") state.uploadSpeed else 0L
    val samples = if (state.vpnState == "connected") state.speedSamples else emptyList()

    MonitorPanel(modifier = modifier) {
        if (rows <= 1) {
            Column(
                modifier = Modifier.fillMaxSize().padding(horizontal = 12.dp, vertical = 10.dp),
                verticalArrangement = Arrangement.SpaceBetween
            ) {
                BasicText(
                    text = if (cols <= 1) "СКОРОСТЬ" else "Скорость соединения",
                    style = NimboBodyStyle.copy(
                        fontSize = 11.sp,
                        fontWeight = FontWeight.SemiBold,
                        color = NimboPalette.TextSecondary
                    ),
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis
                )
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.spacedBy(10.dp),
                    verticalAlignment = Alignment.Bottom
                ) {
                    Column(Modifier.weight(1f)) {
                        BasicText("↓ Загрузка", style = NimboBodyStyle.copy(fontSize = 10.sp))
                        BasicText(
                            formatSpeed(download),
                            style = NimboSectionTitleStyle.copy(fontSize = if (cols <= 2) 14.sp else 17.sp),
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis
                        )
                    }
                    if (cols >= 2) {
                        Column(Modifier.weight(1f)) {
                            BasicText("↑ Отдача", style = NimboBodyStyle.copy(fontSize = 10.sp))
                            BasicText(
                                formatSpeed(upload),
                                style = NimboSectionTitleStyle.copy(
                                    fontSize = if (cols <= 2) 14.sp else 17.sp,
                                    color = NimboPalette.TextSecondary
                                ),
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis
                            )
                        }
                    }
                }
            }
        } else {
            Column(
                modifier = Modifier.fillMaxSize().padding(horizontal = 14.dp, vertical = 12.dp),
                verticalArrangement = Arrangement.spacedBy(8.dp)
            ) {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically
                ) {
                    BasicText("Скорость соединения", style = NimboSectionTitleStyle.copy(fontSize = 14.sp))
                    BasicText(
                        "↓ ${formatBytes(state.downloadTotal)} · ↑ ${formatBytes(state.uploadTotal)}",
                        style = NimboBodyStyle.copy(fontSize = 10.sp),
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis
                    )
                }
                Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                    Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
                        BasicText("↓ Загрузка", style = NimboBodyStyle.copy(fontSize = 11.sp))
                        BasicText(
                            formatSpeed(download),
                            style = NimboSectionTitleStyle.copy(fontSize = 18.sp, fontWeight = FontWeight.SemiBold),
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis
                        )
                    }
                    Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
                        BasicText("↑ Отдача", style = NimboBodyStyle.copy(fontSize = 11.sp))
                        BasicText(
                            formatSpeed(upload),
                            style = NimboSectionTitleStyle.copy(
                                fontSize = 18.sp,
                                fontWeight = FontWeight.SemiBold,
                                color = NimboPalette.TextSecondary
                            ),
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis
                        )
                    }
                }
                SpeedChartCanvas(samples, Modifier.fillMaxWidth().weight(1f))
                ChartAxis()
            }
        }
    }
}

@Composable
internal fun SpeedChartCanvas(samples: List<NimboSpeedSample>, modifier: Modifier = Modifier) {
    val colors = LocalNimboColors.current
    Canvas(modifier = modifier) {
        for (fraction in listOf(0f, .5f, 1f)) {
            drawLine(
                colors.border,
                Offset(0f, size.height * fraction),
                Offset(size.width, size.height * fraction),
                strokeWidth = 1f
            )
        }
        if (!hasMeasuredHistory(samples.size)) return@Canvas
        val peak = samples
            .flatMap { listOf(it.upload, it.download) }
            .maxOrNull()
            ?.coerceAtLeast(1L)
            ?.toFloat() ?: 1f

        fun buildPath(selector: (NimboSpeedSample) -> Long): Path {
            val path = Path()
            val count = samples.size.coerceAtLeast(2)
            samples.forEachIndexed { index, sample ->
                val x = if (count <= 1) 0f else size.width * index / (count - 1)
                val y = size.height - (selector(sample).toFloat() / peak).coerceIn(0f, 1f) * size.height
                if (index == 0) path.moveTo(x, y) else path.lineTo(x, y)
            }
            return path
        }

        fun buildArea(line: Path): Path = Path().apply {
            addPath(line)
            lineTo(size.width, size.height)
            lineTo(0f, size.height)
            close()
        }

        val downPath = buildPath { it.download }
        val upPath = buildPath { it.upload }
        drawPath(
            path = buildArea(downPath),
            brush = Brush.verticalGradient(listOf(colors.accent.copy(alpha = 0.26f), Color.Transparent))
        )
        drawPath(
            path = downPath,
            color = colors.accent,
            style = Stroke(width = 2.dp.toPx(), cap = StrokeCap.Round)
        )
        drawPath(
            path = buildArea(upPath),
            brush = Brush.verticalGradient(listOf(colors.text.copy(alpha = 0.08f), Color.Transparent))
        )
        drawPath(
            path = upPath,
            color = colors.text.copy(alpha = .45f),
            style = Stroke(width = 1.7.dp.toPx(), cap = StrokeCap.Round)
        )
    }
}

@Composable
private fun HomeMemoryWidget(
    state: NimboUiState,
    cols: Int,
    rows: Int,
    modifier: Modifier = Modifier
) {
    val chartColor = NimboPalette.Accent
    val grid = NimboPalette.Border
    val memoryMb = if (state.vpnState == "connected") state.memoryMb.coerceAtLeast(0) else 0
    val samples = if (state.vpnState == "connected") state.memorySamples else emptyList()
    val peakMb = maxOf(memoryMb, samples.maxOrNull() ?: memoryMb)

    MonitorPanel(modifier = modifier) {
        if (rows <= 1) {
            Column(
                modifier = Modifier.fillMaxSize().padding(horizontal = 12.dp, vertical = 10.dp),
                verticalArrangement = Arrangement.SpaceBetween
            ) {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically
                ) {
                    BasicText(
                        text = if (cols <= 1) "ПАМЯТЬ" else "Память приложения",
                        style = NimboBodyStyle.copy(
                            fontSize = 11.sp,
                            fontWeight = FontWeight.SemiBold,
                            color = NimboPalette.TextSecondary
                        ),
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis
                    )
                    if (cols >= 2) {
                        NimboIcon(NimboIconName.MEMORY, Modifier.size(14.dp), NimboPalette.TextSecondary)
                    }
                }
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.spacedBy(10.dp)
                ) {
                    Column(Modifier.weight(1f)) {
                        BasicText("Сейчас", style = NimboBodyStyle.copy(fontSize = 10.sp))
                        BasicText("$memoryMb МБ", style = NimboSectionTitleStyle.copy(fontSize = 16.sp))
                    }
                    if (cols >= 2) {
                        Column(Modifier.weight(1f)) {
                            BasicText("Пик", style = NimboBodyStyle.copy(fontSize = 10.sp))
                            BasicText(
                                "$peakMb МБ",
                                style = NimboSectionTitleStyle.copy(fontSize = 16.sp, color = NimboPalette.TextSecondary)
                            )
                        }
                    }
                }
            }
        } else {
            Column(
                modifier = Modifier.fillMaxSize().padding(horizontal = 14.dp, vertical = 12.dp),
                verticalArrangement = Arrangement.spacedBy(8.dp)
            ) {
                BasicText("Память приложения", style = NimboSectionTitleStyle.copy(fontSize = 14.sp))
                Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                    Column(Modifier.weight(1f)) {
                        BasicText("Сейчас", style = NimboBodyStyle.copy(fontSize = 11.sp))
                        BasicText("$memoryMb МБ", style = NimboSectionTitleStyle.copy(fontSize = 18.sp))
                    }
                    Column(Modifier.weight(1f)) {
                        BasicText("Пик окна", style = NimboBodyStyle.copy(fontSize = 11.sp))
                        BasicText(
                            "$peakMb МБ",
                            style = NimboSectionTitleStyle.copy(fontSize = 18.sp, color = NimboPalette.TextSecondary)
                        )
                    }
                }
                Canvas(Modifier.fillMaxWidth().weight(1f)) {
                    for (fraction in listOf(0f, .5f, 1f)) {
                        drawLine(
                            grid,
                            Offset(0f, size.height * fraction),
                            Offset(size.width, size.height * fraction),
                            strokeWidth = 1f
                        )
                    }
                    if (!hasMeasuredHistory(samples.size)) return@Canvas
                    val peak = ((samples.maxOrNull() ?: 1) * 1.35f).coerceAtLeast(1f)
                    val count = samples.size.coerceAtLeast(2)
                    val path = Path()
                    var previousY = 0f
                    samples.forEachIndexed { index, value ->
                        val x = size.width * index / (count - 1)
                        val y = size.height - (value / peak).coerceIn(0f, 1f) * size.height
                        if (index == 0) path.moveTo(x, y) else {
                            path.lineTo(x, previousY)
                            path.lineTo(x, y)
                        }
                        previousY = y
                    }
                    drawPath(path, chartColor, style = Stroke(width = 2.dp.toPx(), cap = StrokeCap.Round))
                }
                ChartAxis()
            }
        }
    }
}

@Composable
private fun ChartAxis() {
    Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
        BasicText("Начало", style = NimboBodyStyle.copy(fontSize = 10.sp))
        BasicText("Сейчас", style = NimboBodyStyle.copy(fontSize = 10.sp))
    }
}

@Composable
private fun MonitorPanel(
    modifier: Modifier = Modifier,
    onClick: (() -> Unit)? = null,
    content: @Composable () -> Unit
) {
    NimboSurface(
        modifier = modifier,
        cornerRadius = 16.dp,
        padding = PaddingValues(0.dp),
        onClick = onClick
    ) { content() }
}

private fun formatSpeed(bytesPerSecond: Long): String = formatBytes(bytesPerSecond) + "/с"

private fun formatBytes(bytes: Long): String {
    if (bytes <= 0) return "0 Б"
    val units = listOf("Б", "КБ", "МБ", "ГБ", "ТБ")
    var value = bytes.toDouble()
    var unit = 0
    while (value >= 1024.0 && unit < units.lastIndex) {
        value /= 1024.0
        unit += 1
    }
    val rounded = if (value >= 100.0 || unit == 0) {
        value.toLong().toString()
    } else {
        val scaled = (value * 10).toLong()
        "${scaled / 10}.${scaled % 10}"
    }
    return "$rounded ${units[unit]}"
}
