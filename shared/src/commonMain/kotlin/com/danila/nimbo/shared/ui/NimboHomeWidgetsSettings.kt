package com.danila.nimbo.shared.ui

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicText
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.luminance
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp

@Composable
internal fun WidgetsSettingsPage(
    state: NimboUiState,
    actions: NimboUiActions
) {
    val accent = NimboPalette.Accent
    val onAccent = if (accent.luminance() > 0.45f) Color(0xFF0E1117) else Color.White
    val slots = remember(state.homeWidgets) { parseSharedHomeWidgetSlots(state.homeWidgets) }
    val activeFlat = remember(slots) { slots.flatten() }
    val encodedCurrent = remember(slots) { encodeSharedHomeWidgetSlots(slots) }

    fun saveSlots(next: List<List<String>>) {
        actions.onSetAppearance("homeWidgets", encodeSharedHomeWidgets(encodeSharedHomeWidgetSlots(next)))
        val flat = next.flatten()
        actions.onSetAppearance("showSpeedWidget", ("speed" in flat).toString())
        actions.onSetAppearance("showMemoryWidget", ("memory" in flat).toString())
    }

    fun saveSize(id: String, size: String) {
        val next = state.homeWidgetSizes.toMutableMap()
        next[id] = size
        actions.onSetAppearance("homeWidgetSizes", encodeSharedHomeWidgetSizes(next))
    }

    SettingsSection("Верхний блок Главной") {
        Column(
            modifier = Modifier.fillMaxWidth().padding(vertical = 8.dp),
            verticalArrangement = Arrangement.spacedBy(10.dp)
        ) {
            BasicText(
                "Отдалите карту щипком или кнопкой «−», чтобы свернуть её в вращаемый 3D-шар. Приближение возвращает плоскую карту.",
                style = NimboBodyStyle.copy(fontSize = 12.sp)
            )
            Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                ChoicePill(
                    title = "Карта и 3D-шар",
                    icon = NimboIconName.PROFILES,
                    selected = state.homeLayout == "map",
                    accent = accent,
                    onAccent = onAccent,
                    modifier = Modifier.weight(1f)
                ) { actions.onSetAppearance("homeLayout", "map") }
                ChoicePill(
                    title = "Подключение",
                    icon = NimboIconName.POWER,
                    selected = state.homeLayout != "map",
                    accent = accent,
                    onAccent = onAccent,
                    modifier = Modifier.weight(1f)
                ) { actions.onSetAppearance("homeLayout", "button") }
            }
            if (state.homeLayout == "map") {
                SettingsDivider()
                AppearanceToggle(
                    title = "Открывать в режиме 3D-шара",
                    checked = state.homeMapGlobe,
                    info = "Главный экран с картой сразу показывает вращаемый 3D-глобус"
                ) { actions.onSetAppearance("homeMapGlobe", it.toString()) }
            } else {
                SettingsDivider()
                AppearanceToggle(
                    title = "Компактная кнопка подключения",
                    checked = state.connectStyle == "compact",
                    info = "Широкая кнопка вместо круглой на главном экране"
                ) { actions.onSetAppearance("connectStyle", if (it) "compact" else "classic") }
            }
        }
    }

    SettingsSection("Компоновка и плотность") {
        Column(
            modifier = Modifier.fillMaxWidth().padding(vertical = 8.dp),
            verticalArrangement = Arrangement.spacedBy(8.dp)
        ) {
            Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                ChoicePill(
                    title = "Сетка (4 клетки)",
                    icon = NimboIconName.WIDGETS,
                    selected = state.homeWidgetLayoutMode != "stack",
                    accent = accent,
                    onAccent = onAccent,
                    modifier = Modifier.weight(1f)
                ) { actions.onSetAppearance("homeWidgetLayoutMode", "grid") }
                ChoicePill(
                    title = "Лента (1 колонка)",
                    icon = NimboIconName.LIST,
                    selected = state.homeWidgetLayoutMode == "stack",
                    accent = accent,
                    onAccent = onAccent,
                    modifier = Modifier.weight(1f)
                ) { actions.onSetAppearance("homeWidgetLayoutMode", "stack") }
            }
            Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                ChoicePill(
                    title = "Обычные отступы",
                    icon = null,
                    selected = state.homeWidgetDensity != "compact",
                    accent = accent,
                    onAccent = onAccent,
                    modifier = Modifier.weight(1f)
                ) { actions.onSetAppearance("homeWidgetDensity", "comfortable") }
                ChoicePill(
                    title = "Компактно",
                    icon = null,
                    selected = state.homeWidgetDensity == "compact",
                    accent = accent,
                    onAccent = onAccent,
                    modifier = Modifier.weight(1f)
                ) { actions.onSetAppearance("homeWidgetDensity", "compact") }
            }
        }
    }

    SettingsSection("Готовые наборы") {
        Column(
            modifier = Modifier.fillMaxWidth().padding(vertical = 8.dp),
            verticalArrangement = Arrangement.spacedBy(8.dp)
        ) {
            SHARED_HOME_WIDGET_PRESETS.chunked(2).forEach { pair ->
                Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    pair.forEach { (title, presetSlots) ->
                        val active = encodedCurrent == presetSlots
                        Box(
                            modifier = Modifier
                                .weight(1f)
                                .heightIn(min = 48.dp)
                                .clip(RoundedCornerShape(14.dp))
                                .background(if (active) accent.copy(alpha = 0.14f) else NimboPalette.Control)
                                .border(
                                    width = if (active) 1.5.dp else 1.dp,
                                    color = if (active) accent else NimboPalette.Border,
                                    shape = RoundedCornerShape(14.dp)
                                )
                                .clickable(role = Role.Button) {
                                    saveSlots(parseSharedHomeWidgetSlots(presetSlots))
                                }
                                .padding(horizontal = 12.dp, vertical = 10.dp)
                        ) {
                            Row(
                                modifier = Modifier.fillMaxWidth(),
                                verticalAlignment = Alignment.CenterVertically,
                                horizontalArrangement = Arrangement.SpaceBetween
                            ) {
                                BasicText(
                                    text = title,
                                    style = NimboBodyStyle.copy(
                                        fontSize = 13.sp,
                                        fontWeight = if (active) FontWeight.Bold else FontWeight.Medium,
                                        color = NimboPalette.Text
                                    ),
                                    maxLines = 1,
                                    overflow = TextOverflow.Ellipsis,
                                    modifier = Modifier.weight(1f)
                                )
                                Box(
                                    modifier = Modifier
                                        .clip(RoundedCornerShape(6.dp))
                                        .background(if (active) accent else NimboPalette.Surface)
                                        .padding(horizontal = 6.dp, vertical = 2.dp)
                                ) {
                                    BasicText(
                                        text = "${presetSlots.size}",
                                        style = NimboBodyStyle.copy(
                                            fontSize = 11.sp,
                                            fontWeight = FontWeight.Bold,
                                            color = if (active) onAccent else NimboPalette.TextSecondary
                                        )
                                    )
                                }
                            }
                        }
                    }
                }
            }
            SettingsDivider()
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .heightIn(min = 44.dp)
                    .nimboLens(RoundedCornerShape(12.dp)).clip(RoundedCornerShape(12.dp))
                    .background(NimboPalette.Control)
                    .border(1.dp, NimboPalette.Border, RoundedCornerShape(12.dp))
                    .clickable(role = Role.Button) {
                        actions.onSetAppearance("resetHomeWidgets", "true")
                    }
                    .padding(horizontal = 12.dp, vertical = 10.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(8.dp)
            ) {
                NimboIcon(NimboIconName.RESTART, Modifier.size(16.dp), NimboPalette.TextSecondary)
                BasicText(
                    "Сбросить расположение виджетов",
                    style = NimboBodyStyle.copy(color = NimboPalette.Text, fontWeight = FontWeight.Medium)
                )
            }
        }
    }

    SettingsSection("Карточки на Главной") {
        Column(modifier = Modifier.fillMaxWidth()) {
            SHARED_HOME_WIDGET_CATALOG.forEachIndexed { index, spec ->
                val enabled = spec.id in activeFlat
                val currentSize = parseSharedWidgetCells(state.homeWidgetSizes, spec.id)
                val currentSizeKey = formatSharedWidgetCells(currentSize.first, currentSize.second)
                Column(
                    modifier = Modifier.fillMaxWidth().padding(vertical = 10.dp),
                    verticalArrangement = Arrangement.spacedBy(8.dp)
                ) {
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(10.dp)
                    ) {
                        Box(
                            modifier = Modifier
                                .size(34.dp)
                                .clip(RoundedCornerShape(10.dp))
                                .background(if (enabled) accent.copy(alpha = 0.15f) else NimboPalette.Control),
                            contentAlignment = Alignment.Center
                        ) {
                            NimboIcon(spec.icon, Modifier.size(18.dp), if (enabled) accent else NimboPalette.TextSecondary)
                        }
                        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
                            BasicText(
                                spec.title,
                                style = NimboBodyStyle.copy(color = NimboPalette.Text, fontWeight = FontWeight.SemiBold),
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis
                            )
                            BasicText(
                                spec.description,
                                style = NimboBodyStyle.copy(fontSize = 11.sp),
                                maxLines = 2,
                                overflow = TextOverflow.Ellipsis
                            )
                        }
                        Box(
                            modifier = Modifier
                                .clip(CircleShape)
                                .background(if (enabled) accent else NimboPalette.Control)
                                .border(1.dp, if (enabled) accent else NimboPalette.Border, CircleShape)
                                .clickable(role = Role.Button) {
                                    if (enabled) {
                                        if (activeFlat.size <= 1) return@clickable
                                        val next = slots.map { s -> s.filterNot { it == spec.id } }.filter { it.isNotEmpty() }
                                        saveSlots(next)
                                    } else {
                                        saveSlots(slots + listOf(listOf(spec.id)))
                                    }
                                }
                                .padding(horizontal = 12.dp, vertical = 6.dp)
                        ) {
                            BasicText(
                                if (enabled) "Вкл" else "Выкл",
                                style = NimboBodyStyle.copy(
                                    fontSize = 11.sp,
                                    fontWeight = FontWeight.SemiBold,
                                    color = if (enabled) onAccent else NimboPalette.TextSecondary
                                )
                            )
                        }
                    }

                    if (enabled) {
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            horizontalArrangement = Arrangement.spacedBy(6.dp),
                            verticalAlignment = Alignment.CenterVertically
                        ) {
                            BasicText("Размер:", style = NimboBodyStyle.copy(fontSize = 11.sp))
                            listOf("2x1" to "2×1", "4x1" to "4×1", "4x2" to "4×2").forEach { (key, label) ->
                                val selected = currentSizeKey == key
                                Box(
                                    modifier = Modifier
                                        .clip(RoundedCornerShape(8.dp))
                                        .background(if (selected) accent else NimboPalette.Control)
                                        .border(1.dp, if (selected) accent else NimboPalette.Border, RoundedCornerShape(8.dp))
                                        .clickable(role = Role.Button) { saveSize(spec.id, key) }
                                        .padding(horizontal = 9.dp, vertical = 4.dp)
                                ) {
                                    BasicText(
                                        label,
                                        style = NimboBodyStyle.copy(
                                            fontSize = 11.sp,
                                            fontWeight = if (selected) FontWeight.Bold else FontWeight.Medium,
                                            color = if (selected) onAccent else NimboPalette.TextSecondary
                                        )
                                    )
                                }
                            }
                        }
                    }

                    SharedWidgetPreview(spec.id, accent)
                }
                if (index < SHARED_HOME_WIDGET_CATALOG.lastIndex) SettingsDivider()
            }
        }
    }
}

@Composable
private fun SharedWidgetPreview(id: String, accent: Color) {
    val shape = RoundedCornerShape(10.dp)
    Box(
        modifier = Modifier
            .fillMaxWidth()
            .clip(shape)
            .background(NimboPalette.Control)
            .border(1.dp, NimboPalette.Border, shape)
            .padding(horizontal = 12.dp, vertical = 8.dp)
    ) {
        when (id) {
            "subscriptions" -> {
                Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically
                    ) {
                        BasicText(
                            "Nimbo Premium · 151 / 186 ГБ",
                            style = NimboBodyStyle.copy(color = NimboPalette.Text, fontSize = 11.sp, fontWeight = FontWeight.SemiBold),
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                            modifier = Modifier.weight(1f)
                        )
                        BasicText("26 дн.", style = NimboBodyStyle.copy(fontSize = 10.sp))
                    }
                    Box(
                        modifier = Modifier
                            .fillMaxWidth()
                            .height(4.dp)
                            .clip(CircleShape)
                            .background(NimboPalette.Border)
                    ) {
                        Box(
                            modifier = Modifier
                                .fillMaxWidth(0.78f)
                                .height(4.dp)
                                .clip(CircleShape)
                                .background(accent)
                        )
                    }
                }
            }
            "timer" -> {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically
                ) {
                    BasicText("ВРЕМЯ СЕССИИ", style = NimboBodyStyle.copy(fontSize = 10.sp, fontWeight = FontWeight.SemiBold))
                    BasicText("00:42:17", style = NimboBodyStyle.copy(color = NimboPalette.Text, fontSize = 13.sp, fontWeight = FontWeight.Bold))
                }
            }
            "network" -> {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically
                ) {
                    BasicText("СЕТЬ · Защищено", style = NimboBodyStyle.copy(color = accent, fontSize = 11.sp, fontWeight = FontWeight.SemiBold))
                    BasicText("DNS · AdBlock · TUN", style = NimboBodyStyle.copy(fontSize = 10.sp))
                }
            }
            "speed" -> {
                Column(verticalArrangement = Arrangement.spacedBy(5.dp)) {
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically
                    ) {
                        BasicText("↓ 12.6 МБ/с   ↑ 2.1 МБ/с", style = NimboBodyStyle.copy(color = NimboPalette.Text, fontSize = 11.sp, fontWeight = FontWeight.SemiBold))
                        BasicText("график + трафик", style = NimboBodyStyle.copy(color = accent, fontSize = 10.sp))
                    }
                    Canvas(modifier = Modifier.fillMaxWidth().height(18.dp)) {
                        val pts = listOf(0.72f, 0.58f, 0.65f, 0.34f, 0.48f, 0.20f, 0.30f, 0.12f)
                        val w = size.width
                        val h = size.height
                        val step = w / (pts.size - 1)
                        val line = Path()
                        val fill = Path()
                        pts.forEachIndexed { i, yNorm ->
                            val x = i * step
                            val y = h * yNorm
                            if (i == 0) {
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
                        drawPath(fill, Brush.verticalGradient(listOf(accent.copy(alpha = 0.28f), accent.copy(alpha = 0.02f))))
                        drawPath(line, color = accent, style = Stroke(width = 2.dp.toPx(), cap = StrokeCap.Round))
                        val lastX = (pts.size - 1) * step
                        val lastY = h * pts.last()
                        drawCircle(color = accent, radius = 2.5.dp.toPx(), center = Offset(lastX, lastY))
                    }
                }
            }
            "memory" -> {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically
                ) {
                    BasicText("Память · 28 МБ", style = NimboBodyStyle.copy(color = NimboPalette.Text, fontSize = 11.sp, fontWeight = FontWeight.SemiBold))
                    BasicText("пик окна · 34 МБ", style = NimboBodyStyle.copy(fontSize = 10.sp))
                }
            }
            "server" -> {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically
                ) {
                    BasicText("NL-01 · Amsterdam", style = NimboBodyStyle.copy(color = NimboPalette.Text, fontSize = 11.sp, fontWeight = FontWeight.SemiBold))
                    BasicText("12 мс · VLESS", style = NimboBodyStyle.copy(color = accent, fontSize = 10.sp, fontWeight = FontWeight.SemiBold))
                }
            }
            else -> {
                BasicText("Предпросмотр недоступен", style = NimboBodyStyle.copy(fontSize = 10.sp))
            }
        }
    }
}

@Composable
private fun ChoicePill(
    title: String,
    icon: NimboIconName?,
    selected: Boolean,
    accent: Color,
    onAccent: Color,
    modifier: Modifier = Modifier,
    onClick: () -> Unit
) {
    Row(
        modifier = modifier
            .heightIn(min = 44.dp)
            .clip(RoundedCornerShape(14.dp))
            .background(if (selected) accent.copy(alpha = 0.16f) else NimboPalette.Control)
            .border(
                width = if (selected) 1.5.dp else 1.dp,
                color = if (selected) accent else NimboPalette.Border,
                shape = RoundedCornerShape(14.dp)
            )
            .clickable(role = Role.Button, onClick = onClick)
            .padding(horizontal = 10.dp, vertical = 8.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(6.dp, Alignment.CenterHorizontally)
    ) {
        if (icon != null) {
            NimboIcon(icon, Modifier.size(16.dp), if (selected) accent else NimboPalette.TextSecondary)
        }
        BasicText(
            text = title,
            style = NimboBodyStyle.copy(
                fontSize = 12.sp,
                fontWeight = if (selected) FontWeight.SemiBold else FontWeight.Medium,
                color = if (selected) NimboPalette.Text else NimboPalette.TextSecondary
            ),
            maxLines = 1,
            overflow = TextOverflow.Ellipsis
        )
    }
}
