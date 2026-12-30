package com.danila.nimbo.ui.screens

import com.danila.nimbo.shared.ui.nimboLens
import com.danila.nimbo.shared.ui.nimboSwitchLens
import android.app.Application
import android.content.Intent
import android.net.Uri
import android.provider.Settings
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
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsPressedAsState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.GenericShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.ClickableText
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Android
import androidx.compose.material.icons.filled.Apps
import androidx.compose.material.icons.filled.Check
import androidx.compose.material.icons.filled.CloudOff
import androidx.compose.material.icons.filled.Download
import androidx.compose.material.icons.filled.KeyboardArrowDown
import androidx.compose.material.icons.filled.KeyboardArrowUp
import androidx.compose.material.icons.filled.Layers
import androidx.compose.material.icons.filled.Memory
import androidx.compose.material.icons.filled.PhoneAndroid
import androidx.compose.material.icons.filled.Refresh
import androidx.compose.material.icons.filled.Settings
import androidx.compose.material.icons.filled.Smartphone
import androidx.compose.material.icons.filled.Verified
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Switch
import androidx.compose.material3.SwitchDefaults
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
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
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.draw.rotate
import androidx.compose.ui.draw.scale
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.window.Popup
import androidx.compose.ui.window.PopupProperties
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.rotate
import androidx.compose.ui.graphics.luminance
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalUriHandler
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.progressBarRangeInfo
import androidx.compose.ui.semantics.ProgressBarRangeInfo
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextDecoration
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.LifecycleEventObserver
import androidx.lifecycle.compose.LocalLifecycleOwner
import com.danila.nimbo.BuildConfig
import com.danila.nimbo.model.UpdateChannel
import com.danila.nimbo.model.UpdateInfo
import com.danila.nimbo.network.UpdateDownloadProgress
import com.danila.nimbo.network.UpdateDownloadStage
import com.danila.nimbo.network.UpdateManager
import com.danila.nimbo.network.UpdateWorkScheduler
import com.danila.nimbo.ui.components.NimboOperation
import com.danila.nimbo.ui.components.NimboOperationPhrase
import com.danila.nimbo.ui.components.SettingsSwitch
import com.danila.nimbo.ui.components.dotPatternOverlay
import com.danila.nimbo.ui.i18n.t
import com.danila.nimbo.ui.theme.LocalNebulaColors
import com.danila.nimbo.ui.theme.NebulaColors
import com.danila.nimbo.utils.BackgroundHealth
import com.danila.nimbo.utils.BackgroundHealthChecker
import com.danila.nimbo.utils.PreferencesManager
import kotlinx.coroutines.launch
import java.time.Instant
import java.time.ZoneId
import java.time.format.DateTimeFormatter
import java.util.Locale

/** The three visual faces of the update card. */
private enum class UpdatePhase { CURRENT, CHECKING, AVAILABLE, ERROR }

/** Warm amber used for the error face on the neutral palette. */
private val UpdateWarning = Color(0xFFE2A75F)

@Composable
fun UpdateScreen(onBack: () -> Unit) {
    NimboSubPageScaffold(title = t("Обновления", "Updates"), onBack = onBack) {
        UpdatesSettingsContent()
    }
}

@Composable
internal fun ColumnScope.UpdatesSettingsContent() {
    val context = LocalContext.current
    val colors = LocalNebulaColors.current
    val language = LocalConfiguration.current.locales[0].language
    val application = context.applicationContext as Application
    val preferencesManager = remember { PreferencesManager(application) }
    val scope = rememberCoroutineScope()
    val installedAtIso = remember(context) {
        runCatching {
            val packageInfo = context.packageManager.getPackageInfo(context.packageName, 0)
            Instant.ofEpochMilli(packageInfo.lastUpdateTime).toString()
        }.getOrNull()
    }

    var updateInfo by remember { mutableStateOf<UpdateInfo?>(null) }
    var currentInfo by remember {
        mutableStateOf(
            UpdateInfo(
                versionCode = BuildConfig.VERSION_CODE,
                versionName = preferencesManager.lastInstalledUpdateVersion
                    ?: BuildConfig.VERSION_NAME,
                changelog = preferencesManager.lastInstalledUpdateChangelog.orEmpty(),
                downloadUrl = "",
                publishDate = installedAtIso,
                channel = if (BuildConfig.VERSION_NAME.contains("beta", ignoreCase = true)) {
                    UpdateChannel.BETA
                } else {
                    UpdateChannel.STABLE
                },
                releaseUrl = preferencesManager.lastInstalledUpdateReleaseUrl.orEmpty()
            )
        )
    }
    var isChecking by remember { mutableStateOf(false) }
    var updateCheckError by remember { mutableStateOf<String?>(null) }
    var lastCheckedAt by remember { mutableStateOf(preferencesManager.lastUpdateCheckTime) }

    var showUpdateDialog by remember { mutableStateOf(preferencesManager.showUpdateDialog) }
    var updateChannel by remember { mutableStateOf(preferencesManager.updateChannel) }
    var updateWifiOnly by remember { mutableStateOf(preferencesManager.updateWifiOnly) }
    var showPostUpdateChangelog by remember { mutableStateOf(preferencesManager.showPostUpdateChangelog) }

    val downloadStatus by UpdateManager.downloadStatus.collectAsState()
    val isDownloading by UpdateManager.isDownloading.collectAsState()
    val downloadError by UpdateManager.downloadError.collectAsState()
    val backgroundRetryMessage = t(
        "Не удалось связаться с сервером обновлений",
        "Couldn't reach the update server"
    )

    val refreshData = suspend {
        isChecking = true
        updateCheckError = null
        val updateJob = scope.launch {
            val result = runCatching { UpdateManager.checkUpdateInBackground(context) }
            updateInfo = result.getOrNull()
            if (result.isFailure) {
                updateCheckError = backgroundRetryMessage
                UpdateWorkScheduler.enqueueImmediate(context)
            }
        }
        val historyJob = scope.launch {
            UpdateManager.getReleaseInfoForTag("v${BuildConfig.VERSION_NAME}")
                ?.let { currentInfo = it }
        }
        updateJob.join()
        historyJob.join()
        val checkedAt = System.currentTimeMillis()
        preferencesManager.lastUpdateCheckTime = checkedAt
        lastCheckedAt = checkedAt
        isChecking = false
    }

    LaunchedEffect(showUpdateDialog) {
        preferencesManager.showUpdateDialog = showUpdateDialog
    }
    LaunchedEffect(showPostUpdateChangelog) {
        preferencesManager.showPostUpdateChangelog = showPostUpdateChangelog
    }
    LaunchedEffect(Unit) {
        refreshData()
    }

    var backgroundHealth by remember { mutableStateOf(BackgroundHealthChecker.inspect(context)) }
    val lifecycleOwner = LocalLifecycleOwner.current
    DisposableEffect(lifecycleOwner) {
        val observer = LifecycleEventObserver { _, event ->
            if (event == Lifecycle.Event.ON_RESUME) {
                backgroundHealth = BackgroundHealthChecker.inspect(context)
            }
        }
        lifecycleOwner.lifecycle.addObserver(observer)
        onDispose { lifecycleOwner.lifecycle.removeObserver(observer) }
    }

    val installedVersion = BuildConfig.VERSION_NAME
        .replaceFirst(Regex("^v+", RegexOption.IGNORE_CASE), "")
        .trim()
    val availableVersion = updateInfo?.versionName
        ?.replaceFirst(Regex("^v+", RegexOption.IGNORE_CASE), "")
        ?.trim()
        ?.takeIf { it.isNotBlank() }
    val phase = when {
        isChecking -> UpdatePhase.CHECKING
        !updateCheckError.isNullOrBlank() -> UpdatePhase.ERROR
        updateInfo != null -> UpdatePhase.AVAILABLE
        else -> UpdatePhase.CURRENT
    }
    val shownVersion = when (phase) {
        UpdatePhase.AVAILABLE -> availableVersion ?: installedVersion
        else -> installedVersion
    }
    val notes = when (phase) {
        UpdatePhase.AVAILABLE -> updateInfo?.changelog
        else -> currentInfo.changelog
    }?.takeIf { it.isNotBlank() }
    val notesVersion = if (phase == UpdatePhase.AVAILABLE) availableVersion ?: installedVersion else installedVersion

    var entered by remember { mutableStateOf(false) }
    LaunchedEffect(Unit) {
        entered = true
    }

    val cardEnter = fadeIn(tween(420)) + slideInVertically(tween(420, easing = FastOutSlowInEasing)) { it / 14 }

    AnimatedVisibility(entered, enter = cardEnter) {
        UpdateStatusCard(
            phase = phase,
            shownVersion = shownVersion,
            installedVersion = installedVersion,
            error = updateCheckError,
            latest = phase == UpdatePhase.AVAILABLE
        )
    }
    Spacer(Modifier.height(14.dp))
    AnimatedVisibility(entered, enter = fadeIn(tween(420, delayMillis = 70)) +
        slideInVertically(tween(420, delayMillis = 70, easing = FastOutSlowInEasing)) { it / 14 }) {
        UpdateActionButton(
            phase = phase,
            available = updateInfo != null,
            downloading = isDownloading,
            onClick = {
                if (updateInfo != null) {
                    UpdateManager.startDownload(context, updateInfo!!)
                } else {
                    scope.launch { refreshData() }
                }
            }
        )
    }

    if (isDownloading || !downloadError.isNullOrBlank()) {
        Spacer(Modifier.height(10.dp))
        UpdateDownloadCard(
            isDownloading = isDownloading,
            progress = downloadStatus,
            error = downloadError,
            updateInfo = updateInfo
        )
    }

    val visibleNotes = notes
    AnimatedVisibility(
        visible = entered && visibleNotes != null && showPostUpdateChangelog,
        enter = fadeIn(tween(440, delayMillis = 130)) +
            slideInVertically(tween(440, delayMillis = 130, easing = FastOutSlowInEasing)) { it / 14 },
        exit = fadeOut(tween(180)) + slideOutVertically(tween(220, easing = FastOutSlowInEasing)) { -it / 14 }
    ) {
        Column(Modifier.fillMaxWidth()) {
            Spacer(Modifier.height(14.dp))
            if (visibleNotes != null) {
                UpdateNotesCard(
                    version = notesVersion,
                    notes = visibleNotes,
                    releaseUrl = updateInfo?.releaseUrl ?: currentInfo.releaseUrl,
                    language = language
                )
            }
        }
    }

    Spacer(Modifier.height(14.dp))
    AnimatedVisibility(entered, enter = fadeIn(tween(460, delayMillis = 190)) +
        slideInVertically(tween(460, delayMillis = 190, easing = FastOutSlowInEasing)) { it / 14 }) {
        UpdateOptionsCard(
            autoCheck = showUpdateDialog,
            onAutoCheck = { showUpdateDialog = it },
            showWhatIsNew = showPostUpdateChangelog,
            onShowWhatIsNew = { showPostUpdateChangelog = it },
            channel = updateChannel,
            onChannel = { channel ->
                if (updateChannel != channel) {
                    updateChannel = channel
                    preferencesManager.updateChannel = channel
                    preferencesManager.lastUpdateCheckTime = 0L
                    scope.launch { refreshData() }
                }
            },
            wifiOnly = updateWifiOnly,
            onWifiOnly = {
                updateWifiOnly = it
                preferencesManager.updateWifiOnly = it
            }
        )
    }

    if (backgroundHealth.hasIssues) {
        Spacer(Modifier.height(12.dp))
        BackgroundThrottleCard(health = backgroundHealth)
    }

    Spacer(Modifier.height(18.dp))
    UpdateFooter(
        installedVersion = installedVersion,
        channel = updateChannel,
        lastCheckedAt = lastCheckedAt,
        language = language
    )
    Spacer(Modifier.height(8.dp))
}

/* ------------------------------------------------------------------ */
/* Hero                                                                 */
/* ------------------------------------------------------------------ */

@Composable
private fun UpdateStatusCard(
    phase: UpdatePhase,
    shownVersion: String,
    installedVersion: String,
    error: String?,
    latest: Boolean
) {
    val colors = LocalNebulaColors.current
    val shape = RoundedCornerShape(26.dp)
    val label = when (phase) {
        UpdatePhase.CHECKING -> t("ПРОВЕРЯЕМ ОБНОВЛЕНИЯ", "CHECKING FOR UPDATES")
        UpdatePhase.ERROR -> t("ЧТО-ТО ПОШЛО НЕ ТАК", "SOMETHING WENT WRONG")
        UpdatePhase.AVAILABLE -> t("ДОСТУПНО ОБНОВЛЕНИЕ", "UPDATE AVAILABLE")
        UpdatePhase.CURRENT -> t("У ВАС ПОСЛЕДНЯЯ ВЕРСИЯ", "YOU'RE UP TO DATE")
    }
    val subtitle = when (phase) {
        UpdatePhase.CHECKING -> t("Связь с сервером обновлений…", "Talking to the update server…")
        UpdatePhase.ERROR -> error ?: t("Не удалось связаться с сервером обновлений",
            "Couldn't reach the update server")
        UpdatePhase.AVAILABLE -> t("$shownVersion — новая версия уже готова",
            "$shownVersion is ready to download")
        UpdatePhase.CURRENT -> t("$shownVersion — самая свежая версия",
            "$shownVersion is the latest version")
    }

    Box(
        Modifier.fillMaxWidth()
            .clip(shape)
            .background(colors.surface)
            .dotPatternOverlay(colors.textPrimary, spacing = 9.dp, radius = 0.72.dp, alpha = 0.085f)
            .border(1.dp, colors.textPrimary.copy(alpha = 0.055f), shape)
    ) {
        // A soft accent haze keeps the panel from reading as a flat rectangle in
        // the dark theme; it is static so it costs nothing while scrolling.
        Box(
            Modifier.fillMaxSize().background(
                Brush.radialGradient(
                    colors = listOf(
                        sealColor(phase, colors).copy(alpha = 0.10f),
                        Color.Transparent
                    ),
                    center = Offset(0f, 0f),
                    radius = 620f
                )
            )
        )
        Column(Modifier.fillMaxWidth().padding(20.dp)) {
            Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.Top) {
                // The seal keeps its size; the label wraps inside the free column.
                Box(Modifier.weight(1f).padding(top = 6.dp, end = 12.dp)) {
                    AnimatedContent(
                        targetState = label,
                        transitionSpec = {
                            (fadeIn(tween(220)) + slideInVertically(tween(260)) { it / 3 })
                                .togetherWith(fadeOut(tween(160)) + slideOutVertically(tween(200)) { -it / 3 })
                        },
                        label = "update-eyebrow"
                    ) { text ->
                        Text(
                            text,
                            color = colors.textTertiary,
                            style = MaterialTheme.typography.labelSmall.copy(
                                fontSize = 10.5.sp,
                                letterSpacing = 1.7.sp,
                                fontWeight = FontWeight.SemiBold
                            ),
                            maxLines = 2
                        )
                    }
                }
                UpdateSeal(phase = phase)
            }
            Spacer(Modifier.height(30.dp))
            RollingVersion(
                version = shownVersion,
                color = colors.textPrimary,
                modifier = Modifier.fillMaxWidth()
            )
            Spacer(Modifier.height(2.dp))
            AnimatedContent(
                targetState = subtitle,
                transitionSpec = {
                    (fadeIn(tween(260)) + slideInVertically(tween(320)) { it / 3 })
                        .togetherWith(fadeOut(tween(160)) + slideOutVertically(tween(220)) { -it / 3 })
                },
                label = "update-subtitle"
            ) { text ->
                Text(
                    text,
                    color = if (phase == UpdatePhase.ERROR) UpdateWarning else colors.textSecondary,
                    style = MaterialTheme.typography.bodySmall.copy(fontSize = 12.sp),
                    maxLines = 2,
                    overflow = TextOverflow.Ellipsis
                )
            }
        }
    }
}

private fun sealColor(phase: UpdatePhase, colors: NebulaColors): Color = when (phase) {
    UpdatePhase.CURRENT -> colors.statusConnected
    UpdatePhase.AVAILABLE -> colors.accent
    UpdatePhase.ERROR -> UpdateWarning
    UpdatePhase.CHECKING -> colors.textSecondary
}

/** A twelve-point wax-seal glyph: the screen's single ornament. */
private val UpdateSealShape = GenericShape { size, _ ->
    val cx = size.width / 2f
    val cy = size.height / 2f
    val outer = minOf(size.width, size.height) * 0.5f
    val inner = outer * 0.80f
    val points = 12
    val path = Path()
    repeat(points * 2) { index ->
        val angle = (Math.PI * index / points - Math.PI / 2).toFloat()
        val radius = if (index % 2 == 0) outer else inner
        val x = cx + radius * kotlin.math.cos(angle)
        val y = cy + radius * kotlin.math.sin(angle)
        if (index == 0) path.moveTo(x, y) else path.lineTo(x, y)
    }
    path.close()
    addPath(path)
}

@Composable
private fun UpdateSeal(phase: UpdatePhase) {
    val colors = LocalNebulaColors.current
    val fill = sealColor(phase, colors)
    val onSeal = if (fill.luminance() > 0.5f) Color(0xFF161616) else Color.White
    val pulse = rememberInfiniteTransition(label = "update-seal")
    val breathing by pulse.animateFloat(
        initialValue = 0.97f,
        targetValue = 1.03f,
        animationSpec = infiniteRepeatable(tween(1700, easing = FastOutSlowInEasing), RepeatMode.Reverse),
        label = "update-seal-breath"
    )
    val spin by pulse.animateFloat(
        initialValue = 0f,
        targetValue = 360f,
        animationSpec = infiniteRepeatable(tween(1100, easing = LinearEasing), RepeatMode.Restart),
        label = "update-seal-spin"
    )
    AnimatedContent(
        targetState = phase,
        transitionSpec = {
            (scaleIn(tween(320, easing = FastOutSlowInEasing), initialScale = 0.55f) + fadeIn(tween(220)))
                .togetherWith(scaleOut(tween(180), targetScale = 1.2f) + fadeOut(tween(140)))
        },
        label = "update-seal-state"
    ) { state ->
        Box(
            Modifier.size(62.dp).graphicsScale(if (state == UpdatePhase.CHECKING) 1f else breathing),
            contentAlignment = Alignment.Center
        ) {
            Box(Modifier.fillMaxSize().clip(UpdateSealShape).background(fill))
            when (state) {
                UpdatePhase.CHECKING -> {
                    CircularProgressIndicator(
                        modifier = Modifier.size(30.dp).rotate(spin),
                        color = onSeal,
                        strokeWidth = 2.4.dp
                    )
                }
                UpdatePhase.ERROR -> DrawSealGlyph(cross = true, color = onSeal)
                UpdatePhase.AVAILABLE -> Icon(
                    Icons.Default.Download, null, Modifier.size(27.dp), tint = onSeal
                )
                UpdatePhase.CURRENT -> Icon(
                    Icons.Default.Verified, null, Modifier.size(27.dp), tint = onSeal
                )
            }
        }
    }
}

@Composable
private fun DrawSealGlyph(cross: Boolean, color: Color) {
    androidx.compose.foundation.Canvas(Modifier.size(26.dp)) {
        val stroke = 2.6.dp.toPx()
        if (cross) {
            drawLine(color, Offset(size.width * .30f, size.height * .30f),
                Offset(size.width * .70f, size.height * .70f), stroke, cap = androidx.compose.ui.graphics.StrokeCap.Round)
            drawLine(color, Offset(size.width * .70f, size.height * .30f),
                Offset(size.width * .30f, size.height * .70f), stroke, cap = androidx.compose.ui.graphics.StrokeCap.Round)
        }
    }
}

private fun Modifier.graphicsScale(scale: Float): Modifier = this.scale(scale)

/**
 * Odometer-style version change: every glyph slides in its own clipped cell.
 * Punctuation stays put so `1.7` never reads as `17`.
 */
@Composable
private fun RollingVersion(version: String, color: Color, modifier: Modifier = Modifier) {
    val base = MaterialTheme.typography.displayLarge.copy(
        color = color,
        fontSize = 54.sp,
        lineHeight = 60.sp,
        fontWeight = FontWeight.Bold,
        letterSpacing = 0.sp
    )
    BoxWithConstraints(modifier) {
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
                val numeric = char.isDigit()
                if (numeric) {
                    Box(Modifier.clipToBounds()) {
                        AnimatedContent(
                            targetState = char,
                            transitionSpec = {
                                (slideInVertically(tween(420, easing = FastOutSlowInEasing)) { it } + fadeIn(tween(260)))
                                    .togetherWith(slideOutVertically(tween(360, easing = FastOutSlowInEasing)) { -it } + fadeOut(tween(200)))
                            },
                            label = "version-digit-$char"
                        ) { digit ->
                            Text(digit.toString(), style = style, maxLines = 1, softWrap = false)
                        }
                    }
                } else {
                    Text(char.toString(), style = style, maxLines = 1, softWrap = false)
                }
            }
        }
    }
}

/* ------------------------------------------------------------------ */
/* Action                                                               */
/* ------------------------------------------------------------------ */

@Composable
private fun UpdateActionButton(
    phase: UpdatePhase,
    available: Boolean,
    downloading: Boolean,
    onClick: () -> Unit
) {
    val colors = LocalNebulaColors.current
    val fill = colors.accent
    val ink = if (fill.luminance() > 0.5f) Color(0xFF161616) else Color.White
    val interaction = remember { MutableInteractionSource() }
    val pressed by interaction.collectIsPressedAsState()
    val scale by animateFloatAsState(
        targetValue = if (pressed) 0.975f else 1f,
        animationSpec = spring(stiffness = 700f, dampingRatio = 0.72f),
        label = "update-button-press"
    )
    val spin = rememberInfiniteTransition(label = "update-button-spin")
    val rotation by spin.animateFloat(
        initialValue = 0f,
        targetValue = 360f,
        animationSpec = infiniteRepeatable(tween(900, easing = LinearEasing), RepeatMode.Restart),
        label = "update-button-rotation"
    )
    val label = when {
        downloading -> t("Загружаем обновление…", "Downloading update…")
        phase == UpdatePhase.CHECKING -> t("Проверяем обновления…", "Checking for updates…")
        available -> t("Скачать обновление", "Download update")
        phase == UpdatePhase.ERROR -> t("Повторить", "Try again")
        else -> t("Проверить обновления", "Check for updates")
    }
    val enabled = !downloading && (phase != UpdatePhase.CHECKING || available)
    val actionLabel = if (phase == UpdatePhase.CHECKING) t("Идёт проверка обновлений", "Checking for updates") else label
    Box(
        Modifier.fillMaxWidth()
            .graphicsScale(scale)
            .heightIn(min = 62.dp)
            .nimboLens(CircleShape).clip(CircleShape)
            .background(if (enabled) fill else fill.copy(alpha = 0.55f))
            .clickable(
                enabled = enabled,
                role = Role.Button,
                interactionSource = interaction,
                indication = null,
                onClick = onClick
            )
            .semantics { contentDescription = actionLabel },
        contentAlignment = Alignment.Center
    ) {
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(10.dp)) {
            Icon(
                imageVector = if (phase == UpdatePhase.ERROR) Icons.Default.Refresh else Icons.Default.Refresh,
                contentDescription = null,
                modifier = Modifier.size(21.dp).rotate(if (phase == UpdatePhase.CHECKING || downloading) rotation else 0f),
                tint = ink
            )
            Text(
                label,
                color = ink,
                style = MaterialTheme.typography.titleMedium.copy(
                    fontSize = 16.sp,
                    fontWeight = FontWeight.SemiBold
                )
            )
        }
    }
}

/* ------------------------------------------------------------------ */
/* Download                                                             */
/* ------------------------------------------------------------------ */

@Composable
private fun UpdateDownloadCard(
    isDownloading: Boolean,
    progress: UpdateDownloadProgress?,
    error: String?,
    updateInfo: UpdateInfo?
) {
    val colors = LocalNebulaColors.current
    val language = LocalConfiguration.current.locales[0].language
    val fraction = (progress?.fraction ?: 0f).coerceIn(0f, 1f)
    val percent = (fraction * 100).toInt().coerceIn(0, 100)
    Column(
        Modifier.fillMaxWidth().clip(RoundedCornerShape(20.dp)).background(colors.surface)
            .border(1.dp, colors.textPrimary.copy(alpha = 0.055f), RoundedCornerShape(20.dp))
            .padding(16.dp),
        verticalArrangement = Arrangement.spacedBy(10.dp)
    ) {
        if (isDownloading) {
            NimboOperationPhrase(
                if (progress?.stage == UpdateDownloadStage.DOWNLOADING) NimboOperation.Download else NimboOperation.Update,
                active = error.isNullOrBlank() && progress?.stage != UpdateDownloadStage.READY
            )
            Row(verticalAlignment = Alignment.CenterVertically) {
                Column(Modifier.weight(1f)) {
                    Text(
                        when (progress?.stage) {
                            UpdateDownloadStage.VERIFYING -> t("Проверяем файл", "Verifying file")
                            UpdateDownloadStage.READY -> t("Готово к установке", "Ready to install")
                            else -> t("Загружаем обновление", "Downloading update")
                        },
                        color = colors.textPrimary,
                        style = MaterialTheme.typography.titleSmall,
                        fontWeight = FontWeight.SemiBold
                    )
                    Text(
                        t("Загрузку можно продолжить после обрыва", "Download resumes after an interruption"),
                        color = colors.textTertiary,
                        style = MaterialTheme.typography.bodySmall
                    )
                }
                Text(
                    "$percent%",
                    color = colors.accent,
                    style = MaterialTheme.typography.titleMedium,
                    fontWeight = FontWeight.Bold
                )
            }
            LinearProgressIndicator(
                progress = { fraction },
                modifier = Modifier.fillMaxWidth().height(6.dp).clip(CircleShape)
                    .semantics { progressBarRangeInfo = ProgressBarRangeInfo(fraction, 0f..1f) },
                color = colors.accent,
                trackColor = colors.controlFill
            )
            Text(
                "${UpdateUiText.fileSize(progress?.downloadedBytes ?: 0L, language)} / " +
                    UpdateUiText.fileSize(progress?.totalBytes ?: updateInfo?.fileSize ?: 0L, language),
                color = colors.textTertiary,
                style = MaterialTheme.typography.labelSmall
            )
        }
        if (!error.isNullOrBlank()) {
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                Icon(Icons.Default.CloudOff, null, Modifier.size(18.dp), tint = UpdateWarning)
                Text(
                    UpdateUiText.error(error, language),
                    color = UpdateWarning,
                    style = MaterialTheme.typography.bodySmall
                )
            }
        }
    }
}

/* ------------------------------------------------------------------ */
/* Release notes                                                        */
/* ------------------------------------------------------------------ */

@Composable
private fun UpdateNotesCard(
    version: String,
    notes: String,
    releaseUrl: String?,
    language: String
) {
    val colors = LocalNebulaColors.current
    val cleaned = remember(notes) { com.danila.nimbo.shared.updates.ReleaseNotesText.forApp(notes) }
    val bullets = remember(cleaned) { changelogBullets(cleaned) }
    var expanded by rememberSaveable(notes, version) { mutableStateOf(false) }
    val visibleBullets = if (expanded) bullets else bullets.take(6)
    var entered by remember { mutableStateOf(false) }
    LaunchedEffect(Unit) { entered = true }

    Column(
        Modifier.fillMaxWidth().clip(RoundedCornerShape(24.dp)).background(colors.surface)
            .border(1.dp, colors.textPrimary.copy(alpha = 0.055f), RoundedCornerShape(24.dp))
            .padding(horizontal = 20.dp, vertical = 18.dp)
    ) {
        Text(
            t("ВЕРСИЯ $version", "VERSION $version"),
            color = colors.textTertiary,
            style = MaterialTheme.typography.labelSmall.copy(
                fontSize = 10.5.sp,
                letterSpacing = 1.5.sp,
                fontWeight = FontWeight.SemiBold
            )
        )
        Spacer(Modifier.height(8.dp))
        Text(
            t("Что нового", "What's new"),
            color = colors.textPrimary,
            style = MaterialTheme.typography.headlineSmall.copy(
                fontSize = 22.sp,
                fontWeight = FontWeight.Bold,
                letterSpacing = (-0.3).sp
            )
        )
        Spacer(Modifier.height(12.dp))
        if (bullets.isEmpty()) {
            Text(
                cleaned,
                color = colors.textSecondary,
                style = MaterialTheme.typography.bodyMedium.copy(lineHeight = 21.sp)
            )
        } else {
            visibleBullets.forEachIndexed { index, bullet ->
                AnimatedVisibility(
                    visible = entered,
                    enter = fadeIn(tween(360, delayMillis = index * 60)) +
                        slideInVertically(tween(360, delayMillis = index * 60, easing = FastOutSlowInEasing)) { it / 2 }
                ) {
                    Row(Modifier.fillMaxWidth().padding(vertical = 4.dp), verticalAlignment = Alignment.Top) {
                        Box(
                            Modifier.padding(top = 8.dp).size(6.dp)
                                .clip(CircleShape).background(colors.accent)
                        )
                        Spacer(Modifier.width(12.dp))
                        Text(
                            bullet,
                            color = colors.textSecondary,
                            style = MaterialTheme.typography.bodyMedium.copy(
                                fontSize = 14.sp,
                                lineHeight = 21.sp
                            )
                        )
                    }
                }
            }
        }
        if (bullets.size > 6 || hasNonBulletContent(cleaned)) {
            Spacer(Modifier.height(8.dp))
            Text(
                if (expanded) t("Свернуть", "Show less") else t("Все изменения", "All changes"),
                color = colors.accent,
                style = MaterialTheme.typography.labelLarge.copy(fontWeight = FontWeight.SemiBold),
                modifier = Modifier
                    .nimboLens(RoundedCornerShape(10.dp)).clip(RoundedCornerShape(10.dp))
                    .clickable(role = Role.Button) { expanded = !expanded }
                    .padding(vertical = 6.dp, horizontal = 2.dp)
            )
        }
        if (!releaseUrl.isNullOrBlank()) {
            val uri = LocalUriHandler.current
            Spacer(Modifier.height(4.dp))
            Text(
                t("Страница релиза", "Release page"),
                color = colors.textTertiary,
                style = MaterialTheme.typography.labelMedium,
                modifier = Modifier
                    .nimboLens(RoundedCornerShape(10.dp)).clip(RoundedCornerShape(10.dp))
                    .clickable(role = Role.Button) { uri.openUri(releaseUrl) }
                    .padding(vertical = 6.dp, horizontal = 2.dp)
            )
        }
    }
}

private fun changelogBullets(content: String): List<String> = content.lineSequence()
    .map { it.trim() }
    .filter { it.isNotEmpty() }
    .mapNotNull { line ->
        when {
            line.startsWith("- ") || line.startsWith("* ") || line.startsWith("• ") -> line.drop(2).trim()
            Regex("^\\d+[.)]\\s+").containsMatchIn(line) ->
                line.replaceFirst(Regex("^\\d+[.)]\\s+"), "").trim()
            line.startsWith("#") -> null
            line.startsWith("```") -> null
            else -> line.removePrefix("**").removeSuffix("**").trim()
        }
    }
    .filter { it.isNotBlank() }
    .distinct()
    .toList()

private fun hasNonBulletContent(content: String): Boolean =
    content.lineSequence().map { it.trim() }.filter { it.isNotEmpty() }.count() > 6

/* ------------------------------------------------------------------ */
/* Options                                                              */
/* ------------------------------------------------------------------ */

@Composable
private fun UpdateOptionsCard(
    autoCheck: Boolean,
    onAutoCheck: (Boolean) -> Unit,
    showWhatIsNew: Boolean,
    onShowWhatIsNew: (Boolean) -> Unit,
    channel: UpdateChannel,
    onChannel: (UpdateChannel) -> Unit,
    wifiOnly: Boolean,
    onWifiOnly: (Boolean) -> Unit
) {
    val colors = LocalNebulaColors.current
    var entered by remember { mutableStateOf(false) }
    LaunchedEffect(Unit) { entered = true }
    Column(
        Modifier.fillMaxWidth().clip(RoundedCornerShape(24.dp)).background(colors.surface)
            .border(1.dp, colors.textPrimary.copy(alpha = 0.055f), RoundedCornerShape(24.dp))
            .padding(horizontal = 20.dp, vertical = 18.dp)
    ) {
        Text(
            t("ПАРАМЕТРЫ", "OPTIONS"),
            color = colors.textTertiary,
            style = MaterialTheme.typography.labelSmall.copy(
                fontSize = 10.5.sp,
                letterSpacing = 1.5.sp,
                fontWeight = FontWeight.SemiBold
            )
        )
        Spacer(Modifier.height(8.dp))
        UpdateToggleRow(
            title = t("Проверять автоматически", "Check automatically"),
            subtitle = t("При запуске приложения, не чаще раза в 30 минут",
                "On launch, no more than once every 30 minutes"),
            checked = autoCheck,
            onCheckedChange = onAutoCheck
        )
        SettingsDividerLine()
        UpdateToggleRow(
            title = t("Показывать «Что нового»", "Show \"What's new\""),
            subtitle = t("Блок с изменениями на этом экране",
                "The changes block on this screen"),
            checked = showWhatIsNew,
            onCheckedChange = onShowWhatIsNew
        )
        SettingsDividerLine()
        Row(Modifier.fillMaxWidth().padding(vertical = 10.dp), verticalAlignment = Alignment.CenterVertically) {
            Column(Modifier.weight(1f)) {
                Text(
                    t("Канал обновлений", "Update channel"),
                    color = colors.textPrimary,
                    style = MaterialTheme.typography.titleSmall.copy(fontSize = 15.sp)
                )
                Text(
                    if (channel == UpdateChannel.BETA) t("Бета и стабильные сборки", "Beta and stable builds")
                    else t("Только стабильные сборки", "Stable builds only"),
                    color = colors.textTertiary,
                    style = MaterialTheme.typography.bodySmall.copy(fontSize = 11.5.sp)
                )
            }
            Spacer(Modifier.width(12.dp))
            UpdateChannelPicker(
                value = channel,
                onValueChange = onChannel
            )
        }
        SettingsDividerLine()
        UpdateToggleRow(
            title = t("Скачивать только по Wi‑Fi", "Download over Wi‑Fi only"),
            subtitle = t("Не начинать загрузку через мобильную сеть", "Don't download over mobile data"),
            checked = wifiOnly,
            onCheckedChange = onWifiOnly
        )
    }
}

@Composable
private fun UpdateToggleRow(
    title: String,
    subtitle: String,
    checked: Boolean,
    onCheckedChange: (Boolean) -> Unit
) {
    val colors = LocalNebulaColors.current
    Row(
        Modifier.fillMaxWidth()
            .clickable(role = Role.Switch) { onCheckedChange(!checked) }
            .padding(vertical = 9.dp),
        verticalAlignment = Alignment.CenterVertically
    ) {
        Column(Modifier.weight(1f)) {
            Text(
                title,
                color = colors.textPrimary,
                style = MaterialTheme.typography.titleSmall.copy(fontSize = 15.sp)
            )
            Text(
                subtitle,
                color = colors.textTertiary,
                style = MaterialTheme.typography.bodySmall.copy(fontSize = 11.5.sp, lineHeight = 15.sp)
            )
        }
        Spacer(Modifier.width(12.dp))
        Switch(
            checked = checked,
            onCheckedChange = onCheckedChange,
            modifier = Modifier.semantics { contentDescription = title }.nimboSwitchLens(),
            colors = SwitchDefaults.colors(
                checkedThumbColor = Color.White,
                checkedTrackColor = colors.textPrimary.copy(alpha = 0.92f),
                checkedBorderColor = Color.Transparent,
                uncheckedThumbColor = colors.textPrimary.copy(alpha = 0.72f),
                uncheckedTrackColor = colors.controlFill,
                uncheckedBorderColor = colors.textPrimary.copy(alpha = 0.10f)
            )
        )
    }
}

@Composable
private fun SettingsDividerLine() {
    HorizontalDivider(color = LocalNebulaColors.current.textPrimary.copy(alpha = 0.065f))
}

@Composable
private fun UpdateChannelPicker(
    value: UpdateChannel,
    onValueChange: (UpdateChannel) -> Unit
) {
    val colors = LocalNebulaColors.current
    val density = LocalDensity.current
    var expanded by remember { mutableStateOf(false) }
    var triggerHeightPx by remember { mutableIntStateOf(0) }
    val pickerWidth = 140.dp
    val shape = RoundedCornerShape(12.dp)
    val menuShape = RoundedCornerShape(14.dp)
    val arrowRotation by animateFloatAsState(
        targetValue = if (expanded) 180f else 0f,
        animationSpec = tween(200, easing = FastOutSlowInEasing),
        label = "channel-picker-arrow"
    )
    val label: @Composable (UpdateChannel) -> String = { channel ->
        when (channel) {
            UpdateChannel.STABLE -> t("Стабильный", "Stable")
            UpdateChannel.BETA -> t("Бета", "Beta")
        }
    }
    Box(modifier = Modifier.width(pickerWidth)) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .heightIn(min = 40.dp)
                .onSizeChanged { triggerHeightPx = it.height }
                .clip(shape)
                .background(colors.controlFill)
                .border(
                    width = 1.dp,
                    color = if (expanded) colors.accent.copy(alpha = 0.55f) else colors.textPrimary.copy(alpha = 0.10f),
                    shape = shape
                )
                .clickable(role = Role.Button) { expanded = !expanded }
                .padding(horizontal = 13.dp, vertical = 8.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.SpaceBetween
        ) {
            Text(
                text = label(value),
                color = colors.textPrimary,
                style = MaterialTheme.typography.labelLarge.copy(fontSize = 13.sp),
                fontWeight = FontWeight.SemiBold,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
                modifier = Modifier.weight(1f)
            )
            Spacer(Modifier.width(6.dp))
            Icon(
                Icons.Default.KeyboardArrowDown,
                contentDescription = t("Выбрать канал", "Choose channel"),
                tint = if (expanded) colors.accent else colors.textSecondary,
                modifier = Modifier.size(18.dp).rotate(arrowRotation)
            )
        }
        if (expanded) {
            val gapPx = with(density) { 6.dp.roundToPx() }
            Popup(
                alignment = Alignment.TopEnd,
                offset = IntOffset(0, triggerHeightPx + gapPx),
                onDismissRequest = { expanded = false },
                properties = PopupProperties(focusable = true)
            ) {
                Column(
                    modifier = Modifier
                        .width(pickerWidth)
                        .shadow(12.dp, menuShape, clip = false)
                        .clip(menuShape)
                        .background(colors.panelFill)
                        .border(1.dp, colors.textPrimary.copy(alpha = 0.14f), menuShape)
                        .padding(5.dp),
                    verticalArrangement = Arrangement.spacedBy(3.dp)
                ) {
                    UpdateChannel.entries.forEach { channel ->
                        val selected = channel == value
                        val itemShape = RoundedCornerShape(10.dp)
                        Row(
                            modifier = Modifier
                                .fillMaxWidth()
                                .heightIn(min = 40.dp)
                                .nimboLens(itemShape).clip(itemShape)
                                .background(if (selected) colors.accent.copy(alpha = 0.14f) else Color.Transparent)
                                .clickable(role = Role.Button) {
                                    expanded = false
                                    onValueChange(channel)
                                }
                                .padding(horizontal = 10.dp, vertical = 8.dp),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.SpaceBetween
                        ) {
                            Text(
                                text = label(channel),
                                color = if (selected) colors.accent else colors.textPrimary,
                                style = MaterialTheme.typography.labelLarge.copy(fontSize = 13.sp),
                                fontWeight = if (selected) FontWeight.SemiBold else FontWeight.Medium,
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis,
                                modifier = Modifier.weight(1f)
                            )
                            if (selected) {
                                Spacer(Modifier.width(6.dp))
                                Icon(
                                    Icons.Default.Check,
                                    contentDescription = null,
                                    tint = colors.accent,
                                    modifier = Modifier.size(16.dp)
                                )
                            }
                        }
                    }
                }
            }
        }
    }
}

/* ------------------------------------------------------------------ */
/* Footer & background health                                           */
/* ------------------------------------------------------------------ */

@Composable
private fun UpdateFooter(
    installedVersion: String,
    channel: UpdateChannel,
    lastCheckedAt: Long,
    language: String
) {
    val colors = LocalNebulaColors.current
    val channelTitle = if (channel == UpdateChannel.BETA) "Beta" else "Stable"
    Column(
        Modifier.fillMaxWidth(),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.spacedBy(3.dp)
    ) {
        Text(
            t("Установлена $installedVersion · $channelTitle",
                "Installed $installedVersion · $channelTitle"),
            color = colors.textTertiary,
            style = MaterialTheme.typography.labelSmall.copy(fontSize = 11.sp),
            textAlign = TextAlign.Center
        )
        Text(
            t("Последняя проверка: ${formatCheckTime(lastCheckedAt, language)}",
                "Last check: ${formatCheckTime(lastCheckedAt, language)}"),
            color = colors.textTertiary,
            style = MaterialTheme.typography.labelSmall.copy(fontSize = 11.sp),
            textAlign = TextAlign.Center
        )
    }
}

@Composable
private fun formatCheckTime(ms: Long, language: String): String {
    if (ms <= 0L) return t("ещё не проверялось", "not checked yet")
    return runCatching {
        val formatter = DateTimeFormatter.ofPattern("d MMM yyyy, HH:mm", Locale(language))
        Instant.ofEpochMilli(ms).atZone(ZoneId.systemDefault()).format(formatter)
    }.getOrElse { "—" }
}

@Composable
private fun BackgroundThrottleCard(health: BackgroundHealth) {
    val colors = LocalNebulaColors.current
    val context = LocalContext.current
    val reasons = buildList {
        if (health.notificationsBlocked) add(t("уведомления выключены", "notifications are turned off"))
        if (health.batteryOptimized) add(t("включена оптимизация батареи", "battery optimisation is on"))
        if (health.throttled) add(t("система перевела приложение в режим редкого запуска",
            "the system moved the app to a rare standby bucket"))
        if (health.hibernationEnabled) add(t("включено усыпление неиспользуемых приложений",
            "hibernation of unused apps is on"))
    }
    Column(
        Modifier.fillMaxWidth().clip(RoundedCornerShape(20.dp)).background(colors.surface)
            .border(1.dp, colors.textPrimary.copy(alpha = 0.055f), RoundedCornerShape(20.dp))
            .padding(16.dp),
        verticalArrangement = Arrangement.spacedBy(8.dp)
    ) {
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(10.dp)) {
            Box(
                Modifier.size(38.dp).clip(RoundedCornerShape(12.dp))
                    .background(colors.statusError.copy(alpha = 0.14f)),
                contentAlignment = Alignment.Center
            ) {
                Icon(Icons.Default.CloudOff, null, Modifier.size(19.dp), tint = colors.statusError)
            }
            Column(Modifier.weight(1f)) {
                Text(
                    t("Фоновые проверки ограничены", "Background checks are limited"),
                    color = colors.textPrimary,
                    style = MaterialTheme.typography.titleSmall,
                    fontWeight = FontWeight.SemiBold
                )
                Text(
                    t("Уведомление об обновлении может задержаться.",
                        "Update notifications may be delayed."),
                    color = colors.textSecondary,
                    style = MaterialTheme.typography.bodySmall
                )
            }
        }
        if (reasons.isNotEmpty()) {
            Text(
                reasons.joinToString(" · "),
                color = colors.textTertiary,
                style = MaterialTheme.typography.bodySmall
            )
        }
        Text(
            t("Открыть настройки приложения", "Open app settings"),
            color = colors.accent,
            style = MaterialTheme.typography.labelLarge.copy(fontWeight = FontWeight.SemiBold),
            modifier = Modifier
                .nimboLens(RoundedCornerShape(10.dp)).clip(RoundedCornerShape(10.dp))
                .clickable(role = Role.Button) {
                    runCatching {
                        context.startActivity(
                            Intent(
                                Settings.ACTION_APPLICATION_DETAILS_SETTINGS,
                                Uri.fromParts("package", context.packageName, null)
                            ).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
                        )
                    }
                }
                .padding(vertical = 6.dp)
        )
    }
}

/* ------------------------------------------------------------------ */
/* Shared release-note markdown (also used by the update dialog)        */
/* ------------------------------------------------------------------ */

@Composable
internal fun UpdateReleaseNotes(content: String, maxHeight: Dp? = null) {
    val colors = LocalNebulaColors.current
    var expanded by rememberSaveable(content) { mutableStateOf(false) }
    val stateLabel = if (expanded) t("Развёрнуто", "Expanded") else t("Свёрнуто", "Collapsed")
    Column(Modifier.fillMaxWidth()) {
        TextButton(
            onClick = { expanded = !expanded },
            modifier = Modifier.fillMaxWidth().heightIn(min = 48.dp)
                .semantics { stateDescription = stateLabel }.nimboLens(RoundedCornerShape(12.dp)),
            shape = RoundedCornerShape(12.dp),
            colors = ButtonDefaults.textButtonColors(contentColor = colors.textPrimary),
            contentPadding = PaddingValues(horizontal = 12.dp, vertical = 8.dp)
        ) {
            Text(
                t("Что изменилось", "What is new"),
                modifier = Modifier.weight(1f),
                textAlign = TextAlign.Start,
                style = MaterialTheme.typography.labelLarge
            )
            Icon(
                if (expanded) Icons.Default.KeyboardArrowUp else Icons.Default.KeyboardArrowDown,
                contentDescription = null,
                modifier = Modifier.size(20.dp)
            )
        }
        if (expanded) {
            HorizontalDivider(color = colors.panelBorder)
            Spacer(Modifier.height(12.dp))
            Box(if (maxHeight != null) Modifier.heightIn(max = maxHeight).verticalScroll(rememberScrollState()) else Modifier) {
                MarkdownChangelog(content = content, color = colors.textSecondary, itemAlignment = Alignment.Start)
            }
        }
    }
}

@Composable
fun MarkdownChangelog(
    content: String,
    color: Color,
    itemAlignment: Alignment.Horizontal = Alignment.Start
) {
    val uriHandler = LocalUriHandler.current
    val linkColor = LocalNebulaColors.current.accent
    val lines = remember(content) {
        com.danila.nimbo.shared.updates.ReleaseNotesText.forApp(content).lines()
    }
    var inCodeBlock = false
    val codeBuffer = mutableListOf<String>()
    Column(
        modifier = Modifier.fillMaxWidth(),
        horizontalAlignment = itemAlignment,
        verticalArrangement = Arrangement.spacedBy(4.dp)
    ) {
        lines.forEach { line ->
            val trimmedLine = line.trim()
            if (trimmedLine.isEmpty()) return@forEach
            if (trimmedLine.startsWith("```")) {
                if (!inCodeBlock) {
                    inCodeBlock = true
                    codeBuffer.clear()
                } else {
                    inCodeBlock = false
                    CodeBlock(
                        text = codeBuffer.joinToString(separator = "\n"),
                        itemAlignment = itemAlignment
                    )
                    codeBuffer.clear()
                }
                return@forEach
            }
            if (inCodeBlock) {
                codeBuffer.add(line)
                return@forEach
            }

            val boldHeaderMatch = Regex("^\\*\\*(.+?)\\*\\*[:：]?$").matchEntire(trimmedLine)
            when {
                trimmedLine.startsWith("#") -> {
                    val headerText = trimmedLine.replaceFirst(Regex("^#+\\s*"), "")
                    Text(
                        text = headerText,
                        color = LocalNebulaColors.current.textPrimary,
                        style = MaterialTheme.typography.titleMedium,
                        fontWeight = FontWeight.ExtraBold,
                        modifier = Modifier.padding(top = 8.dp, bottom = 4.dp)
                    )
                }
                boldHeaderMatch != null -> {
                    Text(
                        text = boldHeaderMatch.groupValues[1],
                        color = LocalNebulaColors.current.textPrimary,
                        style = MaterialTheme.typography.titleMedium,
                        fontWeight = FontWeight.ExtraBold,
                        modifier = Modifier.padding(top = 8.dp, bottom = 4.dp)
                    )
                }
                Regex("^[-*]\\s+").containsMatchIn(trimmedLine) -> {
                    val listText = trimmedLine.replaceFirst(Regex("^[-*]\\s*"), "")
                    Row(
                        modifier = Modifier.fillMaxWidth().padding(start = if (itemAlignment == Alignment.CenterHorizontally) 0.dp else 12.dp),
                        horizontalArrangement = if (itemAlignment == Alignment.CenterHorizontally) Arrangement.Center else Arrangement.Start,
                        verticalAlignment = Alignment.Top
                    ) {
                        Text("• ", color = LocalNebulaColors.current.accent, fontWeight = FontWeight.Bold)
                        MarkdownInlineText(
                            text = listText,
                            color = color,
                            linkColor = linkColor,
                            uriHandler = uriHandler
                        )
                    }
                }
                Regex("^\\d+[.)]\\s+").containsMatchIn(trimmedLine) -> {
                    val numberPrefix = Regex("^\\d+[.)]\\s+").find(trimmedLine)?.value ?: ""
                    val listText = trimmedLine.removePrefix(numberPrefix)
                    Row(
                        modifier = Modifier.fillMaxWidth().padding(start = if (itemAlignment == Alignment.CenterHorizontally) 0.dp else 12.dp),
                        horizontalArrangement = if (itemAlignment == Alignment.CenterHorizontally) Arrangement.Center else Arrangement.Start,
                        verticalAlignment = Alignment.Top
                    ) {
                        Text(numberPrefix, color = LocalNebulaColors.current.accent, fontWeight = FontWeight.Bold)
                        MarkdownInlineText(
                            text = listText,
                            color = color,
                            linkColor = linkColor,
                            uriHandler = uriHandler
                        )
                    }
                }
                else -> {
                    MarkdownInlineText(
                        text = trimmedLine,
                        color = color,
                        linkColor = linkColor,
                        uriHandler = uriHandler,
                        textAlign = if (itemAlignment == Alignment.CenterHorizontally) TextAlign.Center else TextAlign.Start
                    )
                }
            }
        }
        if (inCodeBlock && codeBuffer.isNotEmpty()) {
            CodeBlock(
                text = codeBuffer.joinToString(separator = "\n"),
                itemAlignment = itemAlignment
            )
        }
    }
}

@Composable
private fun MarkdownInlineText(
    text: String,
    color: Color,
    linkColor: Color,
    uriHandler: androidx.compose.ui.platform.UriHandler,
    textAlign: TextAlign = TextAlign.Start
) {
    val annotated = remember(text, color, linkColor) { parseInlineMarkdown(text, color, linkColor) }
    ClickableText(
        text = annotated,
        style = MaterialTheme.typography.bodyMedium.copy(
            color = color,
            lineHeight = 20.sp,
            textAlign = textAlign
        )
    ) { offset ->
        annotated
            .getStringAnnotations(tag = "URL", start = offset, end = offset)
            .firstOrNull()
            ?.let { uriHandler.openUri(it.item) }
    }
}

@Composable
private fun CodeBlock(
    text: String,
    itemAlignment: Alignment.Horizontal
) {
    val colors = LocalNebulaColors.current
    Box(
        modifier = Modifier
            .fillMaxWidth()
            .padding(top = 6.dp, bottom = 6.dp)
            .clip(RoundedCornerShape(12.dp))
            .background(colors.textPrimary.copy(alpha = 0.06f))
            .border(0.5.dp, colors.textPrimary.copy(alpha = 0.12f), RoundedCornerShape(12.dp))
            .padding(10.dp)
    ) {
        Text(
            text = text,
            color = colors.textSecondary,
            fontFamily = FontFamily.Monospace,
            style = MaterialTheme.typography.bodySmall,
            textAlign = if (itemAlignment == Alignment.CenterHorizontally) TextAlign.Center else TextAlign.Start
        )
    }
}

private fun parseInlineMarkdown(text: String, color: Color, linkColor: Color): AnnotatedString {
    val markdownLinkRegex = Regex("""\[(.+?)]\((https?://[^\s)]+)\)""")
    val bareUrlRegex = Regex("""https?://[^\s)]+""")

    return buildAnnotatedString {
        var i = 0
        while (i < text.length) {
            val remaining = text.substring(i)
            val markdownLink = markdownLinkRegex.find(remaining)?.takeIf { it.range.first == 0 }
            if (markdownLink != null) {
                val label = markdownLink.groupValues[1]
                val url = markdownLink.groupValues[2]
                val start = length
                pushStyle(SpanStyle(color = linkColor, textDecoration = TextDecoration.Underline))
                append(label)
                pop()
                addStringAnnotation(tag = "URL", annotation = url, start = start, end = length)
                i += markdownLink.value.length
                continue
            }

            if (remaining.startsWith("**")) {
                val end = remaining.indexOf("**", startIndex = 2)
                if (end > 1) {
                    pushStyle(SpanStyle(fontWeight = FontWeight.Bold, color = color))
                    append(remaining.substring(2, end))
                    pop()
                    i += end + 2
                    continue
                }
            }

            if (remaining.startsWith("`")) {
                val end = remaining.indexOf('`', startIndex = 1)
                if (end > 0) {
                    pushStyle(
                        SpanStyle(
                            fontFamily = FontFamily.Monospace,
                            background = color.copy(alpha = 0.16f)
                        )
                    )
                    append(remaining.substring(1, end))
                    pop()
                    i += end + 1
                    continue
                }
            }

            val bareUrl = bareUrlRegex.find(remaining)?.takeIf { it.range.first == 0 }
            if (bareUrl != null) {
                val url = bareUrl.value.trimEnd('.', ',', ';', ':', '!')
                val start = length
                pushStyle(SpanStyle(color = linkColor, textDecoration = TextDecoration.Underline))
                append(url)
                pop()
                addStringAnnotation(tag = "URL", annotation = url, start = start, end = length)
                i += url.length
                continue
            }

            append(text[i])
            i += 1
        }
    }
}
