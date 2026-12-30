package com.danila.nimbo.shared.ui

import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.core.FastOutSlowInEasing
import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.core.RepeatMode
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.spring
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.scaleIn
import androidx.compose.animation.scaleOut
import androidx.compose.animation.slideInVertically
import androidx.compose.animation.slideOutVertically
import androidx.compose.animation.togetherWith
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsPressedAsState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicText
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.draw.rotate
import androidx.compose.ui.draw.scale
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.luminance
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.ProgressBarRangeInfo
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.progressBarRangeInfo
import androidx.compose.ui.semantics.role
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.TextUnit
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp

/** The three faces of the update card. */
private enum class NimboUpdatePhase { CURRENT, CHECKING, AVAILABLE, ERROR }

/**
 * Updates, redrawn as the app's own status page rather than a settings list:
 * one hero card, one full-width action, the release notes and the options.
 *
 * The bridge hands over finished status strings rather than a state machine,
 * so the phase is read from them; nothing here invents progress.
 */
@Composable
internal fun NimboUpdatesPage(state: NimboUiState, actions: NimboUiActions) {
    val status = state.updateStatus.trim()
    val error = status.contains("не удалось", true) ||
        status.contains("ошиб", true) ||
        status.contains("failed", true)
    val checking = !error && (
        status.contains("проверя", true) ||
            status.contains("checking", true)
        )
    val available = state.updateVersion.isNotBlank() && !error
    val phase = when {
        error -> NimboUpdatePhase.ERROR
        checking -> NimboUpdatePhase.CHECKING
        available -> NimboUpdatePhase.AVAILABLE
        else -> NimboUpdatePhase.CURRENT
    }
    val downloadStatus = state.updateDownloadStatus.trim()
    val downloading = downloadStatus.contains("загружа", true) ||
        downloadStatus.contains("скачива", true) ||
        downloadStatus.contains("download", true)

    var entered by remember { mutableStateOf(false) }
    androidx.compose.runtime.LaunchedEffect(Unit) { entered = true }

    val installedVersion = state.appVersion.trim().ifBlank { "—" }
    val availableVersion = state.updateVersion.trim()
    val shownVersion = if (phase == NimboUpdatePhase.AVAILABLE && availableVersion.isNotBlank()) {
        availableVersion
    } else {
        installedVersion
    }
    val notesVersion = if (phase == NimboUpdatePhase.AVAILABLE && availableVersion.isNotBlank()) {
        availableVersion
    } else {
        installedVersion
    }
    val notes = remember(state.updateNotes) {
        com.danila.nimbo.shared.updates.ReleaseNotesText.forApp(state.updateNotes)
    }

    AnimatedVisibility(
        entered,
        enter = fadeIn(tween(380)) +
            slideInVertically(tween(380, easing = FastOutSlowInEasing)) { it / 12 }
    ) {
        NimboUpdateHero(
            phase = phase,
            version = shownVersion,
            status = status
        )
    }

    Spacer(Modifier.height(12.dp))
    AnimatedVisibility(
        entered,
        enter = fadeIn(tween(380, delayMillis = 60)) +
            slideInVertically(tween(380, delayMillis = 60, easing = FastOutSlowInEasing)) { it / 12 }
    ) {
        NimboUpdateAction(
            phase = phase,
            downloading = downloading,
            onCheck = actions.onCheckUpdate,
            onDownload = actions.onDownloadUpdate
        )
    }

    if (downloadStatus.isNotBlank()) {
        Spacer(Modifier.height(10.dp))
        NimboUpdateDownloadState(
            status = downloadStatus,
            error = downloadStatus.contains("не удалось", true) ||
                downloadStatus.contains("ошиб", true)
        )
    }

    AnimatedVisibility(
        visible = entered && notes.isNotBlank() && state.updateShowNotes,
        enter = fadeIn(tween(400, delayMillis = 110)) +
            slideInVertically(tween(400, delayMillis = 110, easing = FastOutSlowInEasing)) { it / 12 },
        exit = fadeOut(tween(180)) + slideOutVertically(tween(220, easing = FastOutSlowInEasing)) { -it / 12 }
    ) {
        Column(Modifier.fillMaxWidth()) {
            Spacer(Modifier.height(12.dp))
            NimboUpdateNotesCard(
                version = notesVersion,
                notes = notes,
                available = phase == NimboUpdatePhase.AVAILABLE,
                onOpenRelease = actions.onOpenUpdate
            )
        }
    }

    Spacer(Modifier.height(12.dp))
    AnimatedVisibility(
        entered,
        enter = fadeIn(tween(420, delayMillis = 160)) +
            slideInVertically(tween(420, delayMillis = 160, easing = FastOutSlowInEasing)) { it / 12 }
    ) {
        NimboUpdateOptions(
            autoCheck = state.updateNotify,
            showNotes = state.updateShowNotes,
            channel = state.updateChannel,
            onAutoCheck = { actions.onSetUpdate("notify", it.toString()) },
            onShowNotes = { actions.onSetUpdate("notes", it.toString()) },
            onChannel = { actions.onSetUpdate("channel", it) }
        )
    }

    Spacer(Modifier.height(16.dp))
    NimboUpdateFooter(
        installedVersion = installedVersion,
        channel = state.updateChannel,
        status = status
    )
    Spacer(Modifier.height(6.dp))
}

/* ------------------------------------------------------------------ */
/* Hero                                                                 */
/* ------------------------------------------------------------------ */

@Composable
private fun NimboUpdateHero(phase: NimboUpdatePhase, version: String, status: String) {
    val accent = NimboPalette.Accent
    val eyebrow = when (phase) {
        NimboUpdatePhase.CURRENT -> "У ВАС ПОСЛЕДНЯЯ ВЕРСИЯ"
        NimboUpdatePhase.CHECKING -> "ПРОВЕРЯЕМ ОБНОВЛЕНИЯ"
        NimboUpdatePhase.AVAILABLE -> "ДОСТУПНО ОБНОВЛЕНИЕ"
        NimboUpdatePhase.ERROR -> "ЧТО-ТО ПОШЛО НЕ ТАК"
    }
    val subtitle = when (phase) {
        NimboUpdatePhase.CURRENT -> "$version — самая свежая версия"
        NimboUpdatePhase.CHECKING -> "Связь с сервером обновлений…"
        NimboUpdatePhase.AVAILABLE -> "$version уже готова к загрузке"
        NimboUpdatePhase.ERROR -> status.ifBlank { "Не удалось связаться с сервером обновлений" }
    }
    val seal = when (phase) {
        NimboUpdatePhase.CURRENT -> NimboPalette.Green
        NimboUpdatePhase.AVAILABLE -> accent
        NimboUpdatePhase.ERROR -> NimboPalette.Amber
        NimboUpdatePhase.CHECKING -> accent
    }

    NimboSurface(
        Modifier.fillMaxWidth(),
        cornerRadius = 26.dp,
        padding = androidx.compose.foundation.layout.PaddingValues(20.dp)
    ) {
        Column(Modifier.fillMaxWidth()) {
            Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.Top) {
                // The seal keeps its 60 dp circle: the label yields space instead.
                Box(Modifier.weight(1f).padding(top = 6.dp, end = 12.dp)) {
                    AnimatedContent(
                        targetState = eyebrow,
                        transitionSpec = {
                            (fadeIn(tween(220)) + slideInVertically(tween(260)) { it / 3 })
                                .togetherWith(fadeOut(tween(150)) + slideOutVertically(tween(200)) { -it / 3 })
                        },
                        label = "update-eyebrow"
                    ) { text ->
                        BasicText(
                            text,
                            style = NimboBodyStyle.copy(
                                color = NimboPalette.TextTertiary,
                                fontSize = 10.5.sp,
                                lineHeight = 14.sp,
                                fontWeight = FontWeight.SemiBold,
                                letterSpacing = 1.6.sp
                            ),
                            maxLines = 2
                        )
                    }
                }
                NimboUpdateSeal(phase = phase, color = seal)
            }
            Spacer(Modifier.height(26.dp))
            NimboRollingVersion(version = version, color = NimboPalette.Text)
            Spacer(Modifier.height(4.dp))
            AnimatedContent(
                targetState = subtitle,
                transitionSpec = {
                    (fadeIn(tween(260)) + slideInVertically(tween(320)) { it / 3 })
                        .togetherWith(fadeOut(tween(150)) + slideOutVertically(tween(220)) { -it / 3 })
                },
                label = "update-subtitle"
            ) { text ->
                BasicText(
                    text,
                    style = NimboBodyStyle.copy(
                        color = if (phase == NimboUpdatePhase.ERROR) NimboPalette.Amber else NimboPalette.TextSecondary,
                        fontSize = 12.sp,
                        lineHeight = 17.sp
                    ),
                    maxLines = 2,
                    overflow = TextOverflow.Ellipsis
                )
            }
        }
    }
}

/** A twelve-point wax-seal glyph, the same ornament Android draws. */
private val NimboUpdateSealShape = androidx.compose.foundation.shape.GenericShape { size, _ ->
    val cx = size.width / 2f
    val cy = size.height / 2f
    val outer = minOf(size.width, size.height) * 0.5f
    val inner = outer * 0.8f
    val points = 12
    val path = androidx.compose.ui.graphics.Path()
    repeat(points * 2) { index ->
        val angle = (kotlin.math.PI * index / points - kotlin.math.PI / 2).toFloat()
        val radius = if (index % 2 == 0) outer else inner
        val x = cx + radius * kotlin.math.cos(angle)
        val y = cy + radius * kotlin.math.sin(angle)
        if (index == 0) path.moveTo(x, y) else path.lineTo(x, y)
    }
    path.close()
    addPath(path)
}

@Composable
private fun NimboUpdateSeal(phase: NimboUpdatePhase, color: Color) {
    val ink = if (color.luminance() > 0.55f) Color(0xFF17181C) else Color.White
    val pulse = rememberInfiniteTransition(label = "update-seal")
    val breathing by pulse.animateFloat(
        initialValue = 0.97f,
        targetValue = 1.03f,
        animationSpec = infiniteRepeatable(
            tween(1700, easing = FastOutSlowInEasing),
            RepeatMode.Reverse
        ),
        label = "update-seal-breath"
    )
    val spin by pulse.animateFloat(
        initialValue = 0f,
        targetValue = 360f,
        animationSpec = infiniteRepeatable(tween(1000, easing = LinearEasing), RepeatMode.Restart),
        label = "update-seal-spin"
    )
    AnimatedContent(
        targetState = phase,
        transitionSpec = {
            (scaleIn(tween(320, easing = FastOutSlowInEasing), initialScale = 0.55f) + fadeIn(tween(220)))
                .togetherWith(scaleOut(tween(170), targetScale = 1.2f) + fadeOut(tween(130)))
        },
        label = "update-seal-state"
    ) { state ->
        Box(
            Modifier.size(60.dp)
                .graphicsLayer {
                    val factor = if (state == NimboUpdatePhase.CHECKING) 1f else breathing
                    scaleX = factor
                    scaleY = factor
                }
                .clip(NimboUpdateSealShape)
                .background(color),
            contentAlignment = Alignment.Center
        ) {
            when (state) {
                NimboUpdatePhase.CHECKING -> CircularProgressIndicator(
                    modifier = Modifier.size(28.dp).rotate(spin),
                    color = ink,
                    strokeWidth = 2.4.dp
                )
                NimboUpdatePhase.CURRENT -> NimboSealGlyph(NimboSealGlyphKind.CHECK, ink)
                NimboUpdatePhase.AVAILABLE -> NimboSealGlyph(NimboSealGlyphKind.DOWN, ink)
                NimboUpdatePhase.ERROR -> NimboSealGlyph(NimboSealGlyphKind.CROSS, ink)
            }
        }
    }
}

private enum class NimboSealGlyphKind { CHECK, CROSS, DOWN }

@Composable
private fun NimboSealGlyph(kind: NimboSealGlyphKind, color: Color) {
    Canvas(Modifier.size(28.dp)) {
        val stroke = 2.8.dp.toPx()
        when (kind) {
            NimboSealGlyphKind.CHECK -> {
                drawLine(
                    color,
                    Offset(size.width * 0.22f, size.height * 0.52f),
                    Offset(size.width * 0.42f, size.height * 0.72f),
                    stroke,
                    cap = StrokeCap.Round
                )
                drawLine(
                    color,
                    Offset(size.width * 0.42f, size.height * 0.72f),
                    Offset(size.width * 0.80f, size.height * 0.30f),
                    stroke,
                    cap = StrokeCap.Round
                )
            }
            NimboSealGlyphKind.CROSS -> {
                drawLine(
                    color,
                    Offset(size.width * 0.30f, size.height * 0.30f),
                    Offset(size.width * 0.70f, size.height * 0.70f),
                    stroke,
                    cap = StrokeCap.Round
                )
                drawLine(
                    color,
                    Offset(size.width * 0.70f, size.height * 0.30f),
                    Offset(size.width * 0.30f, size.height * 0.70f),
                    stroke,
                    cap = StrokeCap.Round
                )
            }
            NimboSealGlyphKind.DOWN -> {
                drawLine(
                    color,
                    Offset(size.width * 0.50f, size.height * 0.24f),
                    Offset(size.width * 0.50f, size.height * 0.64f),
                    stroke,
                    cap = StrokeCap.Round
                )
                drawLine(
                    color,
                    Offset(size.width * 0.30f, size.height * 0.48f),
                    Offset(size.width * 0.50f, size.height * 0.68f),
                    stroke,
                    cap = StrokeCap.Round
                )
                drawLine(
                    color,
                    Offset(size.width * 0.70f, size.height * 0.48f),
                    Offset(size.width * 0.50f, size.height * 0.68f),
                    stroke,
                    cap = StrokeCap.Round
                )
            }
        }
    }
}

/**
 * Odometer digits: every number slides in its own clipped cell so `1.7` never
 * reads as `17`, and the version keeps one baseline while it changes.
 */
@Composable
private fun NimboRollingVersion(version: String, color: Color) {
    val base = NimboTitleStyle.copy(
        color = color,
        fontSize = 52.sp,
        lineHeight = 58.sp,
        fontWeight = FontWeight.Bold,
        letterSpacing = 0.sp
    )
    BoxWithConstraints(Modifier.fillMaxWidth()) {
        val density = LocalDensity.current
        val measurer = rememberTextMeasurer()
        val available = with(density) { maxWidth.toPx() }
        val style = remember(version, base, available) {
            fun rowWidth(candidate: androidx.compose.ui.text.TextStyle): Float =
                version.sumOf { ch ->
                    runCatching {
                        measurer.measure(ch.toString(), candidate, softWrap = false).size.width
                    }.getOrDefault(0)
                }.toFloat()

            var scale = 1f
            val target = (available * 0.96f).coerceAtLeast(1f)
            repeat(2) {
                val candidate = base.copy(
                    fontSize = base.fontSize * scale,
                    lineHeight = base.lineHeight * scale
                )
                val width = rowWidth(candidate)
                if (width > target && width > 0f) {
                    scale = (scale * (target / width)).coerceIn(0.35f, 1f)
                }
            }
            base.copy(
                fontSize = base.fontSize * scale,
                lineHeight = base.lineHeight * scale
            )
        }
        Row(verticalAlignment = Alignment.CenterVertically) {
            version.forEach { char ->
                if (char.isDigit()) {
                    Box(Modifier.clipToBounds()) {
                        AnimatedContent(
                            targetState = char,
                            transitionSpec = {
                                (slideInVertically(tween(420, easing = FastOutSlowInEasing)) { it } + fadeIn(tween(240)))
                                    .togetherWith(
                                        slideOutVertically(tween(340, easing = FastOutSlowInEasing)) { -it } +
                                            fadeOut(tween(180))
                                    )
                            },
                            label = "update-digit-$char"
                        ) { digit ->
                            BasicText(digit.toString(), style = style, maxLines = 1, softWrap = false)
                        }
                    }
                } else {
                    BasicText(char.toString(), style = style, maxLines = 1, softWrap = false)
                }
            }
        }
    }
}

/* ------------------------------------------------------------------ */
/* Action                                                               */
/* ------------------------------------------------------------------ */

@Composable
private fun NimboUpdateAction(
    phase: NimboUpdatePhase,
    downloading: Boolean,
    onCheck: () -> Unit,
    onDownload: () -> Unit
) {
    val accent = NimboPalette.Accent
    val ink = if (accent.luminance() > 0.55f) Color(0xFF17181C) else Color.White
    val interaction = remember { MutableInteractionSource() }
    val pressed by interaction.collectIsPressedAsState()
    val scale by animateFloatAsState(
        targetValue = if (pressed) 0.975f else 1f,
        animationSpec = spring(stiffness = 700f, dampingRatio = 0.72f),
        label = "update-action-press"
    )
    val spin = rememberInfiniteTransition(label = "update-action-spin")
    val rotation by spin.animateFloat(
        initialValue = 0f,
        targetValue = 360f,
        animationSpec = infiniteRepeatable(tween(900, easing = LinearEasing), RepeatMode.Restart),
        label = "update-action-rotation"
    )
    val label = when {
        downloading -> "Загружаем обновление…"
        phase == NimboUpdatePhase.CHECKING -> "Проверяем обновления…"
        phase == NimboUpdatePhase.AVAILABLE -> "Скачать обновление"
        phase == NimboUpdatePhase.ERROR -> "Повторить"
        else -> "Проверить обновления"
    }
    val enabled = !downloading && phase != NimboUpdatePhase.CHECKING
    val actionLabel = if (phase == NimboUpdatePhase.CHECKING) "Идёт проверка обновлений" else label
    val onClick: () -> Unit = {
        when (phase) {
            NimboUpdatePhase.AVAILABLE -> onDownload()
            else -> onCheck()
        }
    }

    Box(
        Modifier.fillMaxWidth()
            .scale(scale)
            .heightIn(min = 60.dp)
            .nimboLens(RoundedCornerShape(28.dp)).clip(RoundedCornerShape(28.dp))
            .background(accent.copy(alpha = if (enabled) 1f else 0.55f))
            .then(
                Modifier.nimboClickable(enabled = enabled, onClick = onClick)
            )
            .semantics { contentDescription = actionLabel },
        contentAlignment = Alignment.Center
    ) {
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(10.dp)) {
            NimboIcon(
                NimboIconName.REFRESH,
                Modifier.size(21.dp).rotate(if (phase == NimboUpdatePhase.CHECKING || downloading) rotation else 0f),
                tint = ink
            )
            BasicText(
                label,
                style = NimboBodyStyle.copy(color = ink, fontSize = 16.sp, fontWeight = FontWeight.SemiBold)
            )
        }
    }
}

/* ------------------------------------------------------------------ */
/* Download status                                                      */
/* ------------------------------------------------------------------ */

@Composable
private fun NimboUpdateDownloadState(status: String, error: Boolean) {
    val percentage = Regex("(\\d{1,3})\\s*%").find(status)?.groupValues?.get(1)?.toIntOrNull()?.coerceIn(0, 100)
    NimboSurface(
        Modifier.fillMaxWidth(),
        cornerRadius = 20.dp,
        padding = androidx.compose.foundation.layout.PaddingValues(16.dp)
    ) {
        Column(Modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(9.dp)) {
            BasicText(
                status,
                style = NimboBodyStyle.copy(
                    color = if (error) NimboPalette.Amber else NimboPalette.Text,
                    fontSize = 13.sp
                )
            )
            if (percentage != null && !error) {
                Box(
                    Modifier.fillMaxWidth().height(6.dp).clip(CircleShape)
                        .background(NimboPalette.Border)
                        .semantics { progressBarRangeInfo = ProgressBarRangeInfo(percentage / 100f, 0f..1f) }
                ) {
                    Box(
                        Modifier.fillMaxWidth(percentage / 100f).height(6.dp)
                            .background(NimboPalette.Accent)
                    )
                }
            }
        }
    }
}

/* ------------------------------------------------------------------ */
/* Release notes                                                        */
/* ------------------------------------------------------------------ */

@Composable
private fun NimboUpdateNotesCard(
    version: String,
    notes: String,
    available: Boolean,
    onOpenRelease: () -> Unit
) {
    val bullets = remember(notes) { nimboUpdateBullets(notes) }
    val total = bullets.size
    var expanded by remember(notes, version) { mutableStateOf(false) }
    val visible = if (expanded) bullets else bullets.take(5)

    NimboSurface(
        Modifier.fillMaxWidth(),
        cornerRadius = 24.dp,
        padding = androidx.compose.foundation.layout.PaddingValues(horizontal = 20.dp, vertical = 18.dp)
    ) {
        Column(Modifier.fillMaxWidth()) {
            BasicText(
                "ВЕРСИЯ $version",
                style = NimboBodyStyle.copy(
                    color = NimboPalette.TextTertiary,
                    fontSize = 10.5.sp,
                    fontWeight = FontWeight.SemiBold,
                    letterSpacing = 1.5.sp
                )
            )
            Spacer(Modifier.height(6.dp))
            BasicText(
                "Что нового",
                style = NimboSectionTitleStyle.copy(fontSize = 22.sp, lineHeight = 27.sp, fontWeight = FontWeight.Bold)
            )
            Spacer(Modifier.height(10.dp))
            if (visible.isEmpty()) {
                BasicText(notes, style = NimboBodyStyle.copy(fontSize = 14.sp, lineHeight = 21.sp))
            } else {
                visible.forEach { bullet ->
                    Row(Modifier.fillMaxWidth().padding(vertical = 4.dp), verticalAlignment = Alignment.Top) {
                        Box(
                            Modifier.padding(top = 8.dp).size(6.dp)
                                .clip(CircleShape).background(NimboPalette.Accent)
                        )
                        Spacer(Modifier.width(12.dp))
                        BasicText(
                            bullet,
                            style = NimboBodyStyle.copy(
                                color = NimboPalette.TextSecondary,
                                fontSize = 14.sp,
                                lineHeight = 21.sp
                            )
                        )
                    }
                }
            }
            if (total > 5) {
                Spacer(Modifier.height(6.dp))
                BasicText(
                    if (expanded) "Свернуть" else "Все изменения",
                    Modifier.heightIn(min = 44.dp)
                        .nimboClickable { expanded = !expanded }
                        .semantics { role = Role.Button }
                        .padding(vertical = 12.dp),
                    style = NimboBodyStyle.copy(
                        color = NimboPalette.Accent,
                        fontWeight = FontWeight.SemiBold,
                        fontSize = 13.sp
                    )
                )
            }
            if (available) {
                BasicText(
                    "Страница релиза ›",
                    Modifier.heightIn(min = 44.dp)
                        .nimboClickable(onClick = onOpenRelease)
                        .semantics { role = Role.Button }
                        .padding(vertical = 12.dp),
                    style = NimboBodyStyle.copy(
                        color = NimboPalette.TextTertiary,
                        fontSize = 12.sp
                    )
                )
            }
        }
    }
}

private fun nimboUpdateBullets(content: String): List<String> = content
    .lineSequence()
    .map { it.trim() }
    .filter { it.isNotEmpty() }
    .mapNotNull { line ->
        when {
            line.startsWith("- ") || line.startsWith("* ") || line.startsWith("• ") -> line.drop(2).trim()
            Regex("^\\d+[.)]\\s+").containsMatchIn(line) ->
                line.replaceFirst(Regex("^\\d+[.)]\\s+"), "").trim()
            line.startsWith("#") || line.startsWith("```") -> null
            else -> line.removePrefix("**").removeSuffix("**").trim()
        }
    }
    .filter { it.isNotBlank() }
    .distinct()
    .toList()

/* ------------------------------------------------------------------ */
/* Options                                                              */
/* ------------------------------------------------------------------ */

@Composable
private fun NimboUpdateOptions(
    autoCheck: Boolean,
    showNotes: Boolean,
    channel: String,
    onAutoCheck: (Boolean) -> Unit,
    onShowNotes: (Boolean) -> Unit,
    onChannel: (String) -> Unit
) {
    NimboSurface(
        Modifier.fillMaxWidth(),
        cornerRadius = 24.dp,
        padding = androidx.compose.foundation.layout.PaddingValues(horizontal = 20.dp, vertical = 16.dp)
    ) {
        Column(Modifier.fillMaxWidth()) {
            BasicText(
                "ПАРАМЕТРЫ",
                style = NimboBodyStyle.copy(
                    color = NimboPalette.TextTertiary,
                    fontSize = 10.5.sp,
                    fontWeight = FontWeight.SemiBold,
                    letterSpacing = 1.5.sp
                )
            )
            Spacer(Modifier.height(4.dp))
            AppearanceToggle(
                "Проверять автоматически",
                autoCheck,
                subtitle = "При запуске приложения, не чаще раза в 30 минут"
            ) { onAutoCheck(it) }
            SettingsDivider()
            AppearanceToggle(
                "Показывать «Что нового»",
                showNotes,
                subtitle = "Блок с изменениями на этом экране"
            ) { onShowNotes(it) }
            SettingsDivider()
            Column(Modifier.fillMaxWidth().padding(vertical = 10.dp)) {
                BasicText(
                    "Канал обновлений",
                    style = NimboBodyStyle.copy(color = NimboPalette.Text, fontSize = 14.sp)
                )
                BasicText(
                    if (channel == "stable") "Только стабильные сборки" else "Бета и стабильные сборки",
                    Modifier.padding(top = 2.dp),
                    style = NimboBodyStyle.copy(fontSize = 12.sp)
                )
                Spacer(Modifier.height(10.dp))
                Row(
                    Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.spacedBy(6.dp)
                ) {
                    NimboChannelChoice("Стабильный", channel == "stable", Modifier.weight(1f)) { onChannel("stable") }
                    NimboChannelChoice("Бета", channel != "stable", Modifier.weight(1f)) { onChannel("beta") }
                }
            }
        }
    }
}

@Composable
private fun NimboChannelChoice(
    title: String,
    selected: Boolean,
    modifier: Modifier = Modifier,
    onClick: () -> Unit
) {
    Box(
        modifier.heightIn(min = 44.dp)
            .clip(RoundedCornerShape(12.dp))
            .background(if (selected) NimboPalette.SurfaceStrong else NimboPalette.Control)
            .border(
                1.dp,
                if (selected) NimboPalette.Accent.copy(alpha = 0.40f) else NimboPalette.Border,
                RoundedCornerShape(12.dp)
            )
            .nimboClickable(onClick = onClick)
            .padding(horizontal = 12.dp, vertical = 8.dp),
        contentAlignment = Alignment.Center
    ) {
        BasicText(
            title,
            style = NimboBodyStyle.copy(
                color = if (selected) NimboPalette.Text else NimboPalette.TextTertiary,
                fontSize = 12.sp,
                fontWeight = if (selected) FontWeight.SemiBold else FontWeight.Normal
            ),
            maxLines = 1,
            overflow = TextOverflow.Ellipsis
        )
    }
}

/* ------------------------------------------------------------------ */
/* Footer                                                               */
/* ------------------------------------------------------------------ */

@Composable
private fun NimboUpdateFooter(installedVersion: String, channel: String, status: String) {
    val channelTitle = if (channel == "stable") "Stable" else "Beta"
    Column(
        Modifier.fillMaxWidth(),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.spacedBy(3.dp)
    ) {
        BasicText(
            "Установлена $installedVersion · $channelTitle",
            style = NimboBodyStyle.copy(
                color = NimboPalette.TextTertiary,
                fontSize = 11.sp,
                textAlign = TextAlign.Center
            )
        )
        BasicText(
            status.ifBlank { "Проверка ещё не выполнялась" },
            style = NimboBodyStyle.copy(
                color = NimboPalette.TextTertiary,
                fontSize = 11.sp,
                textAlign = TextAlign.Center
            )
        )
    }
}
