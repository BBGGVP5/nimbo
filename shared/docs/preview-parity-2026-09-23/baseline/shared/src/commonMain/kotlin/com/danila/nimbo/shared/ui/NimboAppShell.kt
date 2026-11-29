package com.danila.nimbo.shared.ui

import com.danila.nimbo.shared.updates.ReleaseDefaults

import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.togetherWith
import androidx.compose.foundation.background
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicText
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.unit.Density
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp

data class NimboUiState(
    val appearance: NimboAppearance = NimboAppearance(),
    val vpnState: String = "idle",
    val errorCode: String? = null,
    val errorMessage: String? = null,
    val activeProfileName: String = "Подписка не добавлена",
    val activeServerName: String = "Выберите сервер",
    val serverCount: Int = 0,
    val profileCount: Int = 0,
    val deviceName: String = "iPhone",
    val systemName: String = "iOS",
    val appVersion: String = ReleaseDefaults.VERSION,
    val appBundleIds: String = "",
    val activeServerId: String? = null,
    val servers: List<NimboServerUi> = emptyList(),
    /** Ссылка поддержки провайдера; пусто — кнопка не показывается. */
    val supportUrl: String? = null,
    /** Сайт подписки; пусто — кнопка не показывается. */
    val websiteUrl: String? = null,
    val favoriteServerIds: Set<String> = emptySet(),
    /** Байты в секунду по туннелю; считаются по счётчикам utun-интерфейса. */
    val uploadSpeed: Long = 0,
    val downloadSpeed: Long = 0,
    /** Накоплено за текущую сессию подключения. */
    val uploadTotal: Long = 0,
    val downloadTotal: Long = 0,
    val speedSamples: List<NimboSpeedSample> = emptyList(),
    /** Память процесса приложения, МБ. */
    val memoryMb: Int = 0,
    val memorySamples: List<Int> = emptyList(),
    /** Локальные сети идут мимо туннеля. */
    val routingBypassLocal: Boolean = true,
    /** Ядро читает имя сайта из соединения (нужно для правил по доменам). */
    val routingSniffing: Boolean = true,
    /** Ключ набора DNS: cloudflare / google / adguard / system. */
    val routingDns: String = "cloudflare",
    /** «Использовано / всего» из заголовка subscription-userinfo. */
    val profileTrafficLabel: String = "",
    /** Срок действия подписки оттуда же. */
    val profileExpiryLabel: String = "",
    /** Когда подписка обновлялась последний раз. */
    val profileUpdatedLabel: String = "",
    /** Объявление провайдера из заголовка announce. */
    val profileAnnounce: String = "",
    /** Задержка до сервера, мс; -1 — не ответил. Ключ — идентификатор. */
    val pings: Map<String, Int> = emptyMap(),
    /** Идёт замер: пилюли показывают многоточие вместо старых цифр. */
    val pingInProgress: Boolean = false,
    /** Завершённые сессии, самые свежие первыми. */
    val sessions: List<NimboSessionUi> = emptyList(),
    /** Движение фона: индекс стиля из backgroundStyleModeForIndex. */
    val backgroundStyle: Int = 0,
    /** Палитра фона: индекс из backgroundPaletteModeForIndex. */
    val backgroundPalette: Int = 0,
    val backgroundMotion: Boolean = false,
    /** Прыжок значков нижней панели при переходе между вкладками. */
    val navIconMotion: Boolean = true,
    val showSpeedWidget: Boolean = true,
    val showMemoryWidget: Boolean = true,
    val pingOnLaunch: Boolean = true,
    val pingAfterRefresh: Boolean = true,
    val refreshOnLaunch: Boolean = false,
    /** Стиль элементов: glass / material / dotted / signal. */
    val elementStyle: String = "glass",
    /** Порядок серверов: subscription / ping / name. */
    val serverSort: String = "subscription",
    /** Избранные всегда сверху, независимо от выбранного порядка. */
    val favoritesFirst: Boolean = true,
    /** Версия доступного обновления; пусто — обновлений нет. */
    /** Как мерить задержку: «tcp» до узла или «http» через туннель. */
    /** Событие для частиц: номер растёт с каждым новым, вид задаёт цвет. */
    val burstEventId: Long = 0,
    val burstTrigger: String = "activity",
    /** Статусные частицы можно выключить, как на Android. */
    val statusParticles: Boolean = false,
    /** Стиль главной кнопки: «classic» — кольцо, «compact» — полоса. */
    val connectStyle: String = "classic",
    /** История уведомлений и сообщение, которое показывается сейчас. */
    val notifications: List<NimboNotification> = emptyList(),
    val toast: NimboNotification? = null,
    /** Пользовательские наборы правил. */
    val modules: List<com.danila.nimbo.shared.routing.NimboModule> = emptyList(),
    /** Профили маршрутизации и тот, что выбран сейчас. */
    val routingProfiles: List<com.danila.nimbo.shared.routing.NimboRoutingProfile> = emptyList(),
    val routingProfileId: String = "global",
    val pingProtocol: String = "nimbo",
    val pingDisplay: String = "numeric",
    val pingTimeoutMs: Int = 3000,
    val pingUrl: String = "https://www.gstatic.com/generate_204",
    val updateVersion: String = "",
    val updateNotes: String = "",
    /** Канал обновлений: `beta` — вместе с предварительными сборками. */
    val updateChannel: String = ReleaseDefaults.UPDATE_CHANNEL,
    /** Сообщать ли о новой сборке уведомлением. */
    val updateNotify: Boolean = true,
    /** Итог последней проверки для подписи под кнопкой. */
    val updateStatus: String = "",
    /** Ход загрузки файла сборки: проценты или итог. */
    val updateDownloadStatus: String = ""
)

/** Завершённая сессия подключения для экрана статистики. */
data class NimboSessionUi(
    val startedAt: String,
    val duration: String,
    val download: Long,
    val upload: Long
)

/** Одно измерение скорости: показания за секунду. */
data class NimboSpeedSample(
    val upload: Long,
    val download: Long
)

data class NimboServerUi(
    val id: String,
    val name: String,
    val protocol: String,
    val transport: String = "",
    val security: String = "",

    val selected: Boolean = false,
    /** Задержка до сервера, мс: -1 — не ответил, null — ещё не мерили. */
    val ping: Int? = null,
    val pingInProgress: Boolean = false,
    /** Описание из подписки; пусто — показываем протокол и транспорт. */
    val description: String = ""
) {
    /** Подпись пилюли: «— ms», пока не мерили, и «×», если узел молчит. */
    val pingLabel: String
        get() = when {
            pingInProgress -> "…"
            ping == null -> "— ms"
            ping < 0 -> "×"
            else -> "$ping ms"
        }

    val connectionLabel: String
        get() = listOf(protocol.uppercase(), transport.uppercase(), security.replaceFirstChar { it.uppercase() })
            .filter(String::isNotBlank)
            .joinToString(" · ")
}

data class NimboUiActions(
    val onToggleVpn: () -> Unit = {},
    val onAddProfile: () -> Unit = {},
    val onRefreshProfile: () -> Unit = {},
    val onOpenProfileSettings: () -> Unit = {},
    val onSelectServer: (String) -> Unit = {},
    val onSaveAppRule: (String) -> Unit = {},
    val onOpenDiagnostics: () -> Unit = {},
    val onOpenAbout: () -> Unit = {},
    val onOpenSystemSettings: () -> Unit = {},
    /** Открыть ссылку во внешнем браузере. */
    val onOpenUrl: (String) -> Unit = {},
    val onToggleFavorite: (String) -> Unit = {},
    /** Измерить задержку до одного сервера. */
    val onPingServer: (String) -> Unit = {},
    /** Перемерить весь список сразу. */
    val onPingAll: () -> Unit = {},
    /** Замерить узлы и подключиться к самому быстрому. */
    val onConnectFastest: () -> Unit = {},
    /** Настройка маршрутизации: ключ и новое значение строкой. */
    val onSetRouting: (String, String) -> Unit = { _, _ -> },
    /** Переход на вкладку: на iOS её показывает системная панель. */
    val onOpenScreen: (String) -> Unit = {},
    /** Настройка оформления: ключ и новое значение строкой. */
    val onSetAppearance: (String, String) -> Unit = { _, _ -> },
    /** Настройка замера задержки: protocol, timeoutMs или url. */
    val onSetPing: (String, String) -> Unit = { _, _ -> },
    /** Сохранить модуль: идентификатор, имя и текст правил. */
    val onSaveModule: (String, String, String) -> Unit = { _, _, _ -> },
    val onToggleModule: (String) -> Unit = {},
    val onDeleteModule: (String) -> Unit = {},
    /** Положить текст в буфер обмена. */
    val onCopyText: (String) -> Unit = {},
    /** Отдать модуль файлом: имя набора и текст правил. */
    val onExportModule: (String, String) -> Unit = { _, _ -> },
    /** Профили маршрутизации: выбор, правка и возврат к исходным наборам. */
    val onSelectRoutingProfile: (String) -> Unit = {},
    val onSaveRoutingProfile: (com.danila.nimbo.shared.routing.NimboRoutingProfile) -> Unit = {},
    val onResetRoutingProfiles: () -> Unit = {},
    /** Скрыть всплывающее сообщение. */
    val onDismissToast: () -> Unit = {},
    val onDeleteNotification: (String) -> Unit = {},
    val onClearNotifications: () -> Unit = {},
    /** Открыть страницу релиза: установить обновление сама iOS не даст. */
    val onOpenUpdate: () -> Unit = {},
    /** Спросить у GitHub, есть ли сборка новее установленной. */
    val onCheckUpdate: () -> Unit = {},
    /** Скачать файл сборки и отдать его системному окну сохранения. */
    val onDownloadUpdate: () -> Unit = {},
    /** Настройки обновлений: `channel`, `notify`. */
    val onSetUpdate: (String, String) -> Unit = { _, _ -> },
    /** Импорт подписки из введённой ссылки или конфигурации. */
    val onImportSubscription: (String) -> Unit = {},
    /** Импорт из буфера обмена. */
    val onImportClipboard: () -> Unit = {},
    /** Импорт из файла профиля. */
    val onImportFile: () -> Unit = {},
    /** Сканировать QR-код с подпиской. */
    val onScanQr: () -> Unit = {},
    /** Сохранить копию настроек и подписки в файл. */
    val onExportBackup: () -> Unit = {},
    /** Восстановить копию из файла. */
    val onImportBackup: () -> Unit = {},
    /** Открыть перенос данных с другого устройства. */
    val onOpenSync: () -> Unit = {}
)

@Composable
fun NimboAppShell(
    initialScreen: NimboScreen,
    state: NimboUiState,
    actions: NimboUiActions,
    /**
     * На iOS панель рисует система своим материалом — единственный способ
     * получить настоящее размытие фона, поэтому здесь её отключают.
     */
    showBottomBar: Boolean = true,
    /** Вкладка снаружи: когда панель системная, выбор приходит от неё. */
    externalScreen: NimboScreen? = null
) {
    var internalScreen by remember(initialScreen) { mutableStateOf(initialScreen) }
    val selectedScreen = externalScreen ?: internalScreen
    val appearance = state.appearance.normalized()
    val systemDark = isSystemInDarkTheme()
    val dark = appearance.isDark(systemDark)
    val density = LocalDensity.current

    CompositionLocalProvider(
        LocalNimboContentBottom provides if (showBottomBar) 116.dp else 16.dp,
        LocalNimboPingDisplay provides normalizePingDisplay(state.pingDisplay),
        LocalNimboPingProtocol provides normalizePingProtocol(state.pingProtocol),
        LocalNimboElementStyle provides NimboElementStyle.fromKey(state.elementStyle),
        LocalNimboAppearance provides appearance,
        LocalNimboDark provides dark,
        LocalNimboColors provides nimboColors(appearance, systemDark),
        LocalDensity provides Density(density.density, density.fontScale * appearance.textScale)
    ) {
    MaterialTheme(
        colorScheme = (if (dark) darkColorScheme() else lightColorScheme()).copy(
            primary = NimboPalette.Accent,
            secondary = NimboPalette.AccentStrong,
            background = NimboPalette.BackgroundDeep,
            surface = NimboPalette.Surface,
            onPrimary = NimboPalette.BackgroundDeep,
            onBackground = NimboPalette.Text,
            onSurface = NimboPalette.Text
        )
    ) {
        Box(modifier = Modifier.fillMaxSize()) {
            // Ровно тот же фон, что и на Android: общий код, а не похожая копия.
            // Manga: страница в клетку вместо свечения — иначе градиенты фона
            // спорят с чернильными панелями и стиль не читается. Выбранный
            // эффект сохраняется и вернётся с другим стилем.
            if (NimboElementStyle.fromKey(state.elementStyle) == NimboElementStyle.NIMBO_GLASS) {
                Box(Modifier.fillMaxSize().background(NimboPalette.Background))
            } else if (NimboElementStyle.fromKey(state.elementStyle) == NimboElementStyle.MANGA) {
                NimboMangaBackdrop()
            } else {
                NimboBackdrop(
                    accent = NimboPalette.Accent,
                    background = NimboPalette.Background,
                    styleMode = backgroundStyleModeForIndex(state.backgroundStyle),
                    paletteMode = backgroundPaletteModeForIndex(state.backgroundPalette),
                    motionEnabled = state.backgroundMotion,
                    isLight = !dark
                )
            }

            AnimatedContent(
                targetState = selectedScreen,
                modifier = Modifier.align(Alignment.TopCenter).widthIn(max = 840.dp).fillMaxSize(),
                transitionSpec = { fadeIn(tween(150)) togetherWith fadeOut(tween(110)) },
                label = "nimbo-primary-screen"
            ) { screen ->
                when (screen) {
                    NimboScreen.HOME -> NimboHomeScreen(
                        state = state,
                        actions = actions,
                        onOpenProfiles = { actions.onOpenScreen(NimboScreen.PROFILES.wireName) }
                    )
                    NimboScreen.PROFILES -> NimboProfilesScreen(state, actions)
                    NimboScreen.STATS -> NimboStatsScreen(state, actions)
                    NimboScreen.ROUTING -> NimboRoutingScreen(state, actions)
                    NimboScreen.MODULES -> NimboModulesScreen(state, actions)
                    NimboScreen.ROUTING_PROFILES -> NimboRoutingProfilesScreen(state, actions)
                    NimboScreen.NOTIFICATIONS -> NimboNotificationsScreen(state, actions)
                    NimboScreen.SETTINGS -> NimboSettingsScreen(state, actions)
                }
            }

            // Частицы рисуются поверх содержимого, но под сообщениями:
            // всплывающую полосу они перекрывать не должны.
            NimboEdgeBurstOverlay(
                eventId = state.burstEventId,
                trigger = NimboBurstTrigger.fromWireName(state.burstTrigger),
                enabled = state.elementStyle != "glass" && state.statusParticles && state.backgroundMotion,
                modifier = Modifier.fillMaxSize()
            )

            // Сообщение висит поверх содержимого и над панелью: на Android оно
            // тоже перекрывает экран, иначе его не замечают.
            state.toast?.let { toast ->
                Box(
                    modifier = Modifier
                        .align(Alignment.TopCenter)
                        .padding(top = 52.dp)
                        .nimboScreenPadding()
                ) {
                    NimboToast(toast, onDismiss = actions.onDismissToast)
                }
            }

            if (showBottomBar) {
                NimboBottomNavigation(
                    selected = selectedScreen,
                    onSelected = { internalScreen = it },
                    modifier = Modifier.align(Alignment.BottomCenter)
                )
            }
        }
    }
    }
}

@Composable
private fun NimboBottomNavigation(
    selected: NimboScreen,
    onSelected: (NimboScreen) -> Unit,
    modifier: Modifier = Modifier
) {
    val style = LocalNimboElementStyle.current
    val outerShape = nimboStyledShape(32.dp, 3.dp)
    // На Android эта панель размывает фон настоящим блюром; на iOS его нет,
    // поэтому под стеклом лежит плотная подложка — иначе сквозь панель
    // читается прокручивающийся список.
    Box(
        modifier = modifier
            .widthIn(max = 520.dp)
            .fillMaxWidth()
            .padding(horizontal = 18.dp, vertical = 18.dp)
            .clip(outerShape)
            .background(
                if (style == NimboElementStyle.MANGA) NimboMangaPalette.PaperDeep
                else NimboPalette.Background.copy(alpha = 0.94f)
            )
    ) {
        NimboSurface(
            modifier = Modifier.fillMaxWidth(),
            cornerRadius = 32.dp,
            strong = true,
            padding = androidx.compose.foundation.layout.PaddingValues(7.dp)
        ) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(4.dp),
                verticalAlignment = Alignment.CenterVertically
            ) {
                NimboScreen.entries.filter { it.inTabBar }.forEach { screen ->
                    val isSelected = screen == selected
                    val shape = nimboStyledShape(25.dp, 2.dp)
                    val interaction = remember { MutableInteractionSource() }
                    Column(
                        modifier = Modifier
                            .weight(1f)
                            .height(56.dp)
                            .clip(shape)
                            .background(
                                nimboStyledContainer(
                                    if (isSelected) NimboPalette.Soft else Color.Transparent,
                                    selected = isSelected
                                )
                            )
                            .then(
                                if (isSelected) Modifier.border(
                                    if (style == NimboElementStyle.MANGA) 2.dp else 1.dp,
                                    nimboStyledBorder(NimboPalette.Border, selected = true),
                                    shape
                                ) else Modifier
                            )
                            .clickable(
                                interactionSource = interaction,
                                indication = null,
                                enabled = !isSelected,
                                onClick = { onSelected(screen) }
                            ),
                        horizontalAlignment = Alignment.CenterHorizontally,
                        verticalArrangement = Arrangement.Center
                    ) {
                        NimboIcon(
                            name = screen.iconName,
                            selected = isSelected,
                            tint = if (isSelected) NimboPalette.Accent else NimboPalette.TextSecondary,
                            modifier = Modifier.size(24.dp)
                        )
                        Spacer(Modifier.size(2.dp))
                        BasicText(
                            text = screen.shortTitle,
                            maxLines = 1,
                            style = TextStyle(
                                color = if (isSelected) NimboPalette.Text else NimboPalette.TextSecondary,
                                fontSize = 10.sp,
                                textAlign = TextAlign.Center,
                                fontWeight = if (isSelected) FontWeight.Bold else FontWeight.Medium
                            )
                        )
                    }
                }
            }
        }
    }
}

private val NimboScreen.iconName: NimboIconName
    get() = when (this) {
        NimboScreen.HOME -> NimboIconName.HOME
        NimboScreen.PROFILES -> NimboIconName.PROFILES
        NimboScreen.STATS -> NimboIconName.STATS
        NimboScreen.ROUTING -> NimboIconName.ROUTE
        NimboScreen.MODULES -> NimboIconName.LIST
        NimboScreen.ROUTING_PROFILES -> NimboIconName.ROUTE
        NimboScreen.NOTIFICATIONS -> NimboIconName.NOTIFICATIONS
        NimboScreen.SETTINGS -> NimboIconName.SETTINGS
    }
