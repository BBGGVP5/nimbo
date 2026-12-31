package com.danila.nimbo.shared.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.combinedClickable
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.selected
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicText
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.text.TextStyle
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp

@OptIn(androidx.compose.foundation.layout.ExperimentalLayoutApi::class)
@Composable
internal fun NimboProfilesScreen(state: NimboUiState, actions: NimboUiActions, openServerList: Boolean = false) {
    var query by androidx.compose.runtime.saveable.rememberSaveable { mutableStateOf("") }
    var quickFilter by androidx.compose.runtime.saveable.rememberSaveable { mutableStateOf(NimboQuickFilter.ALL) }
    var expanded by androidx.compose.runtime.saveable.rememberSaveable(state.activeProfileName) { mutableStateOf(openServerList) }
    val collapsedCategories = remember { mutableStateMapOf<NimboServerCategory, Boolean>() }
    var recentIdsRaw by androidx.compose.runtime.saveable.rememberSaveable { mutableStateOf("") }
    val recentIds = remember(recentIdsRaw) { recentIdsRaw.split('\n').filter { it.isNotBlank() } }
    val onSelectServerWithRecent: (String) -> Unit = { serverId ->
        recentIdsRaw = (listOf(serverId) + recentIds.filterNot { it == serverId }).take(3).joinToString("\n")
        actions.onSelectServer(serverId)
    }
    val favoritesOnly = quickFilter == NimboQuickFilter.FAVORITES
    val visibleServers = remember(state.servers, query, quickFilter, state.favoriteServerIds, state.serverSort, state.favoritesFirst) {
        filterAndSortServers(state, query, quickFilter)
    }
    val showCategories = state.groupServersByCategory && quickFilter == NimboQuickFilter.ALL && visibleServers.isNotEmpty()
    val sections = remember(visibleServers, state.favoriteServerIds, showCategories) {
        if (showCategories) groupSharedServerSections(visibleServers, state.favoriteServerIds) else emptyList()
    }
    val useCategoryGrouping = showCategories && (
        sections.size >= 2 ||
            sections.any { it.category == NimboServerCategory.FAVORITES || it.category == NimboServerCategory.MIHOMO }
        )
    val explorer = rememberServerExplorer(state.servers, actions.onServerBenchmark)
    val showServers = expanded || query.isNotBlank() || quickFilter != NimboQuickFilter.ALL
    var searchFocused by remember { mutableStateOf(false) }
    NimboPullRefresh(state.profileRefreshing, state.profileCount > 0 && !searchFocused,
        actions.onRefreshProfile, Modifier.fillMaxSize()) {
    androidx.compose.foundation.lazy.LazyColumn(
        modifier = Modifier.fillMaxSize().nimboScreenPadding(),
        contentPadding = androidx.compose.foundation.layout.PaddingValues(top = LocalNimboContentTop.current, bottom = LocalNimboContentBottom.current),
        verticalArrangement = Arrangement.spacedBy(16.dp)
    ) {
        item {
            NimboPageHeading(NimboScreen.PROFILES.title, if (state.profileCount == 0) "Добавьте первую подписку" else serverCountLabel(state.serverCount)) {
                NimboIconButton(NimboIconName.FAVORITE, Modifier.size(44.dp), selected = favoritesOnly, onClick = {
                    quickFilter = if (favoritesOnly) NimboQuickFilter.ALL else NimboQuickFilter.FAVORITES
                })
                Spacer(Modifier.width(8.dp))
                NimboFlowAdd(Modifier.size(44.dp), actions.onAddProfile)
            }
        }
        item {
            NimboSurface(Modifier.fillMaxWidth(), cornerRadius = 14.dp) {
                Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                    NimboIcon(NimboIconName.SEARCH, Modifier.size(20.dp), NimboPalette.TextTertiary)
                    BasicTextField(value = query, onValueChange = { query = it }, modifier = Modifier.weight(1f)
                        .heightIn(min = 44.dp).onFocusChanged { searchFocused = it.isFocused }
                        .semantics { contentDescription = "Поиск серверов" }, singleLine = true,
                        textStyle = NimboBodyStyle.copy(color = NimboPalette.Text), cursorBrush = SolidColor(NimboPalette.Accent),
                        decorationBox = { inner -> if (query.isBlank()) BasicText("Поиск серверов", style = NimboBodyStyle); inner() })
                }
            }
        }
        if (state.profileCount == 0) {
            item { NimboAddProfileCard(actions) }
        } else {
            if (state.servers.isNotEmpty()) {
                item { ServerExplorerTabs(explorer) }
                if (explorer.mode != 0) {
                    serverExplorerRows(explorer, state.servers, visibleServers, state.favoriteServerIds,
                        recentIds, state.pingInProgress, onSelectServerWithRecent, actions.onToggleFavorite,
                        actions.onPingServer, actions.onPingAll)
                    return@LazyColumn
                }
            }
            item { NimboSubscriptionHeader(state, actions, showServers) { expanded = !showServers; if (!expanded) { query = ""; quickFilter = NimboQuickFilter.ALL } } }
            if (showServers) {
                item {
                    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                        androidx.compose.foundation.layout.FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                            NimboQuickFilter.entries.forEach { filter ->
                                NimboPill(filter.title, selected = quickFilter == filter, onClick = { quickFilter = filter })
                            }
                        }
                        androidx.compose.foundation.layout.FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                            NimboServerSort.entries.forEach { sort -> NimboPill(sort.title, selected = state.serverSort == sort.key,
                                onClick = { actions.onSetAppearance("serverSort", sort.key) }) }
                        }
                    }
                }
                if (query.isBlank() && quickFilter == NimboQuickFilter.ALL) item { AutoFastestCard(state.servers, state.pingInProgress,
                    actions.onConnectFastest, autoSelected = state.activeServerId == "nimbo:auto") }
                if (visibleServers.isNotEmpty()) {
                    item(key = "shared-health-recent") {
                        val pingProtocol = LocalNimboPingProtocol.current
                        val onlineCount = visibleServers.count { (it.ping ?: -1) >= 0 && !it.pingInProgress }
                        val best = visibleServers.filter { (it.ping ?: -1) >= 0 && !it.pingInProgress }.minByOrNull { it.ping ?: Int.MAX_VALUE }
                        val recentServers = recentIds.mapNotNull { id -> state.servers.firstOrNull { it.id == id } }
                        Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                            val summary = if (best != null && best.ping != null) {
                                "Доступно $onlineCount/${visibleServers.size} · Лучший: ${withoutFlagEmoji(best.name)} (${pingDisplayLabel(best.ping, false, pingProtocol)})"
                            } else {
                                "Серверов: ${visibleServers.size} · Запустите пинг"
                            }
                            BasicText(
                                text = summary,
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis,
                                style = NimboBodyStyle.copy(color = NimboPalette.TextSecondary, fontSize = 11.sp, fontWeight = FontWeight.Medium),
                                modifier = Modifier.padding(horizontal = 4.dp)
                            )
                            if (recentServers.isNotEmpty()) {
                                Row(
                                    modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
                                    horizontalArrangement = Arrangement.spacedBy(6.dp),
                                    verticalAlignment = Alignment.CenterVertically
                                ) {
                                    BasicText("Недавние:", style = NimboBodyStyle.copy(color = NimboPalette.TextTertiary, fontSize = 11.sp))
                                    recentServers.forEach { srv ->
                                        NimboPill(
                                            withoutFlagEmoji(srv.name),
                                            selected = srv.selected,
                                            onClick = { onSelectServerWithRecent(srv.id) },
                                            textSize = 11.sp
                                        )
                                    }
                                }
                            }
                        }
                    }
                }
                if (visibleServers.isEmpty()) item {
                    NimboSurface(Modifier.fillMaxWidth()) { BasicText(if (favoritesOnly) "В избранном пока пусто" else "По запросу ничего не найдено", style = NimboBodyStyle) }
                }
                if (useCategoryGrouping) {
                    sections.forEach { section ->
                        val catExpanded = query.isNotBlank() || collapsedCategories[section.category] != true
                        item(key = "cat-header-${section.category.name}") {
                            Row(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .nimboLens(RoundedCornerShape(10.dp)).clip(RoundedCornerShape(10.dp))
                                    .clickable { collapsedCategories[section.category] = catExpanded }
                                    .padding(horizontal = 6.dp, vertical = 6.dp),
                                verticalAlignment = Alignment.CenterVertically,
                                horizontalArrangement = Arrangement.spacedBy(8.dp)
                            ) {
                                BasicText(
                                    text = "${section.category.title} · ${section.servers.size}",
                                    modifier = Modifier.weight(1f),
                                    style = NimboBodyStyle.copy(
                                        color = NimboPalette.TextSecondary,
                                        fontSize = 12.sp,
                                        fontWeight = FontWeight.SemiBold
                                    )
                                )
                                BasicText(
                                    text = if (catExpanded) "▾" else "▸",
                                    style = NimboBodyStyle.copy(color = NimboPalette.TextTertiary, fontSize = 13.sp)
                                )
                            }
                        }
                        if (catExpanded) {
                            items(
                                count = section.servers.size,
                                key = { "cat-${section.category.name}-${section.servers[it].id}" }
                            ) { index ->
                                val server = section.servers[index]
                                ProfileServerCard(server, server.id in state.favoriteServerIds, onSelectServerWithRecent, actions.onToggleFavorite, actions.onPingServer)
                            }
                        }
                    }
                } else {
                    items(count = visibleServers.size, key = { visibleServers[it].id }) { index ->
                        val server = visibleServers[index]
                        ProfileServerCard(server, server.id in state.favoriteServerIds, onSelectServerWithRecent, actions.onToggleFavorite, actions.onPingServer)
                    }
                }
            }
        }
    }
    }
}

internal enum class NimboQuickFilter(val title: String) {
    ALL("Все"),
    FAVORITES("Избранные"),
    ADBLOCK("Без рекламы"),
    BYPASS("Обход")
}

private fun isSharedAdBlockServer(name: String): Boolean {
    val lower = name.lowercase()
    return listOf("adblock", "ad-block", "ad_block", "ad block", "адблок", "без рекламы", "no ads", "noads")
        .any { lower.contains(it) }
}

private fun isSharedBypassServer(name: String): Boolean {
    val lower = name.lowercase()
    return listOf("обход", "bypass", "whitelist", "white list", "белый список", "lte")
        .any { lower.contains(it) }
}

private fun matchesSharedServerSearch(server: NimboServerUi, value: String): Boolean {
    if (value.isEmpty()) return true
    if (server.name.contains(value, true) || server.description.contains(value, true) || server.connectionLabel.contains(value, true)) {
        return true
    }
    val lower = value.lowercase()
    if (lower.contains("adblock") || lower.contains("адблок") || lower.contains("без рекламы") || lower.contains("реклам") || lower.contains("no ads")) {
        return isSharedAdBlockServer(server.name)
    }
    if (lower.contains("обход") || lower.contains("bypass") || lower.contains("whitelist") || lower.contains("белый")) {
        return isSharedBypassServer(server.name)
    }
    return false
}

internal fun filterAndSortServers(state: NimboUiState, query: String, favoritesOnly: Boolean): List<NimboServerUi> =
    filterAndSortServers(state, query, if (favoritesOnly) NimboQuickFilter.FAVORITES else NimboQuickFilter.ALL)

internal fun filterAndSortServers(state: NimboUiState, query: String, filter: NimboQuickFilter): List<NimboServerUi> {
    val value = query.trim()
    return sortServers(state.servers.filter {
        when (filter) {
            NimboQuickFilter.ALL -> true
            NimboQuickFilter.FAVORITES -> it.id in state.favoriteServerIds
            NimboQuickFilter.ADBLOCK -> isSharedAdBlockServer(it.name)
            NimboQuickFilter.BYPASS -> isSharedBypassServer(it.name)
        }
    }.filter { matchesSharedServerSearch(it, value) }, state.serverSort, state.favoriteServerIds, state.favoritesFirst)
}

/**
 * Подключение к лучшему узлу одним нажатием.
 *
 * Стоит там же, где человек выбирает сервер: «авто» — это ещё один вариант
 * выбора, а не настройка страницей глубже.
 */
@Composable
internal fun AutoFastestCard(
    servers: List<NimboServerUi>,
    searching: Boolean,
    onConnect: () -> Unit,
    autoSelected: Boolean = false
) {
    val selected = servers.firstOrNull { it.selected }
    val selectedPing = selected?.ping?.takeIf { it >= 0 && !selected.pingInProgress }
    val subtitle = when {
        searching -> "Замеряю узлы…"
        autoSelected -> "Авто выбрано · маршрут меняется в фоне"
        selected != null && selectedPing != null ->
            "Сейчас: ${withoutFlagEmoji(selected.name)} · ${pingDisplayLabel(selectedPing, false, LocalNimboPingProtocol.current)}"
        else -> "Пинг и подключение к лучшему серверу"
    }
    NimboSurface(
        modifier = Modifier.fillMaxWidth().semantics { this.selected = autoSelected }
            .border(if (autoSelected) 2.dp else 1.dp,
                if (autoSelected) NimboPalette.Accent else NimboPalette.Border, nimboStyledShape(16.dp)),
        cornerRadius = 16.dp,
        onClick = onConnect,
        enabled = !searching && servers.isNotEmpty()
    ) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Box(
                modifier = Modifier
                    .size(38.dp)
                    .clip(nimboStyledShape(13.dp, 2.dp))
                    .background(nimboStyledContainer(NimboPalette.Accent.copy(alpha = 0.18f))),
                contentAlignment = Alignment.Center
            ) {
                NimboIcon(NimboIconName.PING, tint = NimboPalette.Accent, modifier = Modifier.size(21.dp))
            }
            Spacer(Modifier.width(12.dp))
            Column(modifier = Modifier.weight(1f)) {
                BasicText(
                    "Авто · лучший сервер",
                    maxLines = 2,
                    overflow = TextOverflow.Ellipsis,
                    style = TextStyle(fontFamily = NimboTypography.body, 
                        color = NimboPalette.Accent,
                        fontSize = 14.sp,
                        lineHeight = 19.sp,
                        fontWeight = FontWeight.SemiBold
                    )
                )
                BasicText(
                    subtitle,
                    maxLines = 2,
                    overflow = TextOverflow.Ellipsis,
                    style = NimboBodyStyle.copy(fontSize = 12.sp)
                )
            }
            BasicText(
                if (searching) "…" else if (autoSelected) "✓" else "›",
                style = TextStyle(fontFamily = NimboTypography.body, color = NimboPalette.Accent, fontSize = 20.sp)
            )
        }
    }
}

@OptIn(androidx.compose.foundation.ExperimentalFoundationApi::class)
@Composable
internal fun ProfileServerCard(
    server: NimboServerUi,
    favorite: Boolean,
    onSelect: (String) -> Unit,
    onToggleFavorite: (String) -> Unit,
    onPing: (String) -> Unit
) {
    val shape = nimboStyledShape(14.dp)
    var menuExpanded by remember(server.id) { mutableStateOf(false) }
    val interaction = remember { MutableInteractionSource() }
    Column(Modifier.fillMaxWidth().heightIn(min = 72.dp).nimboPressFeedback(interaction).nimboLens(shape).clip(shape)
        .background(if (server.selected) NimboPalette.Accent.copy(alpha = .22f) else NimboPalette.Surface)
        .border(if (server.selected) 2.dp else 1.dp, if (server.selected) NimboPalette.Accent else NimboPalette.Border, shape)
        .combinedClickable(interactionSource = interaction, indication = null,
            onClick = { if (!server.selected) onSelect(server.id) },
            onLongClick = { menuExpanded = true }, onLongClickLabel = "Действия с сервером")
        .semantics { selected = server.selected }
        .padding(horizontal = 14.dp, vertical = 10.dp),
        verticalArrangement = Arrangement.spacedBy(6.dp)) {
        // Latency never competes with the name. Emoji glyphs are clipped to the
        // measured text column too, including iOS fallback-font overhang.
        Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(10.dp)) {
            CountryTile(server.name, NimboPalette.Text)
            Column(Modifier.weight(1f).clipToBounds(), verticalArrangement = Arrangement.spacedBy(3.dp)) {
                if (server.selected) BasicText("✓ Выбран", style = NimboBodyStyle.copy(
                    color = NimboPalette.Accent, fontSize = 11.sp, fontWeight = FontWeight.Bold))
                Box(Modifier.fillMaxWidth()) {
                    BasicText(withoutFlagEmoji(server.name), Modifier.fillMaxWidth().testTag("server-name-${server.id}"),
                        maxLines = 2, overflow = TextOverflow.Ellipsis,
                        style = NimboBodyStyle.copy(color = NimboPalette.Text, fontWeight = FontWeight.Medium))
                    DropdownMenu(menuExpanded, { menuExpanded = false }, containerColor = NimboPalette.Surface) {
                        DropdownMenuItem(text = { BasicText(if (server.pingInProgress) "Остановить пинг" else "Пинг сервера", style = NimboBodyStyle.copy(color = NimboPalette.Text)) },
                            onClick = { menuExpanded = false; onPing(server.id) })
                        DropdownMenuItem(text = { BasicText(if (favorite) "Убрать из избранного" else "В избранное", style = NimboBodyStyle.copy(color = NimboPalette.Text)) },
                            onClick = { menuExpanded = false; onToggleFavorite(server.id) })
                    }
                }
            }
            NimboIconButton(if (favorite) NimboIconName.FAVORITE else NimboIconName.FAVORITE_OFF,
                Modifier.size(44.dp).testTag("server-favorite-${server.id}"), selected = favorite,
                onClick = { onToggleFavorite(server.id) })
        }
        val description: @Composable (Modifier) -> Unit = { modifier ->
            val categoryBadge = when {
                isSharedAdBlockServer(server.name) -> "AdBlock"
                isSharedBypassServer(server.name) -> "LTE"
                else -> null
            }
            Row(
                modifier = modifier.clipToBounds(),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(6.dp)
            ) {
                BasicText(
                    server.description.ifBlank { server.connectionLabel },
                    Modifier.weight(1f, fill = false),
                    maxLines = 2,
                    overflow = TextOverflow.Ellipsis,
                    style = NimboBodyStyle.copy(fontSize = 11.sp, lineHeight = 15.sp)
                )
                if (categoryBadge != null) {
                    BasicText(
                        categoryBadge,
                        modifier = Modifier
                            .clip(RoundedCornerShape(6.dp))
                            .background(NimboPalette.Accent.copy(alpha = 0.16f))
                            .padding(horizontal = 5.dp, vertical = 1.dp),
                        style = NimboBodyStyle.copy(color = NimboPalette.Accent, fontSize = 10.sp, fontWeight = FontWeight.SemiBold)
                    )
                }
            }
        }
        val pingProtocol = LocalNimboPingProtocol.current
        val signalLevel = pingSignalLevel(pingDisplayValue(server.ping, pingProtocol), server.pingInProgress).coerceAtMost(3)
        BoxWithConstraints(Modifier.fillMaxWidth()) {
            val stackFooter = maxWidth < (280 * LocalDensity.current.fontScale).dp
            val latency: @Composable () -> Unit = {
                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(6.dp)
                ) {
                    if (signalLevel > 0) {
                        Row(
                            modifier = Modifier.height(11.dp),
                            horizontalArrangement = Arrangement.spacedBy(2.dp),
                            verticalAlignment = Alignment.Bottom
                        ) {
                            val activeColor = if (server.selected) NimboPalette.Accent else when (signalLevel) {
                                3 -> Color(0xFF4ADE80)
                                2 -> Color(0xFFFBBF24)
                                else -> Color(0xFFF87171)
                            }
                            for (bar in 1..3) {
                                Box(
                                    Modifier
                                        .width(2.5.dp)
                                        .height((bar * 3.5f).dp)
                                        .clip(RoundedCornerShape(1.dp))
                                        .background(if (bar <= signalLevel) activeColor else NimboPalette.TextSecondary.copy(alpha = 0.25f))
                                )
                            }
                        }
                    }
                    Box(
                        Modifier
                            .testTag("server-latency-${server.id}")
                            .nimboLens(RoundedCornerShape(999.dp)).clip(RoundedCornerShape(999.dp))
                            .clickable(onClick = { onPing(server.id) })
                    ) {
                        NimboPingBadge(server, selected = server.selected)
                    }
                }
            }
            if (stackFooter) {
                Column(Modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(6.dp)) {
                    description(Modifier.fillMaxWidth())
                    latency()
                }
            } else {
                Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                    description(Modifier.weight(1f))
                    latency()
                }
            }
        }
    }
}

/** Порядок списка серверов. */
internal enum class NimboServerSort(val key: String, val title: String) {
    SUBSCRIPTION("subscription", "Как в подписке"),
    PING("ping", "По задержке"),
    NAME("name", "По названию")
}

/**
 * Узлы без замера и молчащие уходят в конец: иначе «—» и «×» оказывались бы
 * впереди живых, а сортировка по задержке нужна ровно для обратного.
 */
internal fun sortServers(
    servers: List<NimboServerUi>,
    sort: String,
    favorites: Set<String>,
    favoritesFirst: Boolean
): List<NimboServerUi> {
    val ordered = when (sort) {
        NimboServerSort.PING.key -> servers.sortedWith(
            compareBy(
                { it.ping == null || it.ping < 0 },
                { if (it.ping != null && it.ping >= 0) it.ping else Int.MAX_VALUE },
                { it.name.lowercase() }
            )
        )
        NimboServerSort.NAME.key -> servers.sortedBy { withoutFlagEmoji(it.name).lowercase() }
        else -> servers
    }
    if (!favoritesFirst || favorites.isEmpty()) return ordered
    return ordered.sortedByDescending { it.id in favorites }
}

internal enum class NimboServerCategory(val title: String) {
    FAVORITES("Избранные"),
    MIHOMO("Mihomo-группы"),
    ADBLOCK("Без рекламы"),
    BYPASS("Обход LTE"),
    REGIONS("Европа и регионы")
}

internal data class NimboServerSection(
    val category: NimboServerCategory,
    val servers: List<NimboServerUi>
)

internal fun groupSharedServerSections(
    servers: List<NimboServerUi>,
    favoriteIds: Set<String>
): List<NimboServerSection> {
    val buckets = linkedMapOf<NimboServerCategory, MutableList<NimboServerUi>>()
    NimboServerCategory.entries.forEach { buckets[it] = mutableListOf() }
    for (server in servers) {
        val cat = when {
            server.id in favoriteIds -> NimboServerCategory.FAVORITES
            server.protocol.contains("mihomo", ignoreCase = true) ||
                server.connectionLabel.contains("mihomo", ignoreCase = true) -> NimboServerCategory.MIHOMO
            isSharedAdBlockServer(server.name) -> NimboServerCategory.ADBLOCK
            isSharedBypassServer(server.name) -> NimboServerCategory.BYPASS
            else -> NimboServerCategory.REGIONS
        }
        buckets.getValue(cat).add(server)
    }
    return buckets.entries.mapNotNull { (cat, list) ->
        if (list.isEmpty()) null else NimboServerSection(cat, list)
    }
}
