package com.danila.nimbo

import android.Manifest
import android.content.Context
import android.content.Intent
import android.content.res.Configuration
import android.net.Uri
import android.net.VpnService
import android.os.Build
import android.os.Bundle
import android.util.Log
import java.util.Locale
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.core.view.WindowCompat
import androidx.lifecycle.viewmodel.compose.viewModel
import com.danila.nimbo.model.Server
import com.danila.nimbo.network.SubscriptionManager
import com.danila.nimbo.network.UpdateWorkScheduler
import com.danila.nimbo.ui.LocalPreferencesManager
import com.danila.nimbo.ui.components.NotificationType
import com.danila.nimbo.ui.components.HapticStrength
import com.danila.nimbo.ui.components.HapticStyle
import com.danila.nimbo.ui.components.rememberPreferenceAwareHapticFeedback
import com.danila.nimbo.ui.screens.MainScreen
import com.danila.nimbo.ui.theme.DEFAULT_COLOR_THEME_INDEX
import com.danila.nimbo.ui.theme.NebulaGuardTheme
import com.danila.nimbo.utils.AppIconManager
import com.danila.nimbo.utils.PreferencesManager
import com.danila.nimbo.vpn.MyVpnService
import com.danila.nimbo.vpn.VpnManager
import com.danila.nimbo.vpn.VpnTunPolicy
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import java.net.URLDecoder

class MainActivity : ComponentActivity() {

    private lateinit var preferencesManager: PreferencesManager
    private var pendingSubscriptionUrl by mutableStateOf<String?>(null)
    private var pendingVpnServer: Pair<Server, Boolean>? = null
    private var pendingConnectionOperation: Long? = null
    private var pendingPingTrigger by mutableStateOf(0)

    override fun attachBaseContext(newBase: Context) {
        // ComponentActivity doesn't apply AppCompat's per-app language plumbing,
        // so we override the configuration ourselves before the activity inflates.
        val prefs = PreferencesManager(newBase)
        val lang = prefs.appLanguage
        val wrapped = if (lang.isBlank()) {
            // "System": clear any previously forced locale from the process-global
            // default. Otherwise Locale.getDefault()-based helpers (loc()/tNon())
            // stay stuck on the last picked language after the user switches back to
            // System — which looked like "the language doesn't always switch".
            val systemLocale = newBase.resources.configuration.locales[0]
            Locale.setDefault(systemLocale)
            newBase
        } else {
            val locale = Locale.forLanguageTag(lang)
            Locale.setDefault(locale)
            val config = Configuration(newBase.resources.configuration)
            config.setLocale(locale)
            config.setLayoutDirection(locale)
            newBase.createConfigurationContext(config)
        }
        super.attachBaseContext(wrapped)
    }

    private val notificationPermissionLauncher = registerForActivityResult(
        ActivityResultContracts.RequestPermission()
    ) { granted ->
        Log.d("MainActivity", "Notification permission granted=$granted")
        if (granted) {
            UpdateWorkScheduler.enqueueImmediate(this)
        }
    }

    private val vpnPermissionLauncher = registerForActivityResult(
        ActivityResultContracts.StartActivityForResult()
    ) { result ->
        val operation = pendingConnectionOperation
        if (operation != null && VpnManager.connectionOperations.isCurrent(operation)) {
            if (result.resultCode == RESULT_OK) {
                pendingVpnServer?.let { (server, gaming) -> startVpnService(server, gaming) }
            } else {
                VpnManager.restoreConnectionMode(this)
            }
        }
        pendingVpnServer = null
        pendingConnectionOperation = null
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)

        WindowCompat.setDecorFitsSystemWindows(window, false)
        window.statusBarColor = android.graphics.Color.TRANSPARENT
        window.navigationBarColor = android.graphics.Color.TRANSPARENT
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
            window.isNavigationBarContrastEnforced = false
            window.isStatusBarContrastEnforced = false
        }
        enableHighRefreshRate()

        preferencesManager = PreferencesManager(this)
        ensureNimboDefaults()
        AppIconManager.ensureValidAliasState(this, preferencesManager.selectedAppIcon)

        VpnManager.loadLastSelectedServer(this)
        requestNotificationPermission()
        handleIntent(intent)

        CoroutineScope(Dispatchers.IO).launch {
            com.danila.nimbo.network.RemnawaveApiClient.init(application)
            SubscriptionManager.init(application)
        }
        setContent {
            val themeIndex by preferencesManager.colorThemeState
            val themeMode by preferencesManager.themeModeState
            val seasonalTheme by preferencesManager.seasonalThemeState
            val textScale by preferencesManager.textScaleState
            val displayFont by preferencesManager.displayFontState
            val isCustomAccent by preferencesManager.isCustomAccentState
            val customAccentColorInt by preferencesManager.customAccentColorState
            val gradientEffectsEnabled by preferencesManager.gradientEffectsEnabledState
            val customGradientColor1Int by preferencesManager.customGradientColor1State
            val customGradientColor2Int by preferencesManager.customGradientColor2State
            val customGradientColor3Int by preferencesManager.customGradientColor3State
            val customGradientCount by preferencesManager.customGradientCountState
            val useSubscriptionTheme by preferencesManager.useSubscriptionThemeState
            val subscriptionThemeSpec by preferencesManager.subscriptionThemeSpecState
            val useDynamicColor by preferencesManager.useDynamicColorState
            val backgroundStyle by preferencesManager.backgroundStyleState
            val backgroundPalette by preferencesManager.backgroundPaletteState
            val elementStyle = when (preferencesManager.interfaceStyle.value) {
                "glass" -> com.danila.nimbo.ui.theme.ElementStyleMode.LIQUID_GLASS
                "material" -> com.danila.nimbo.ui.theme.ElementStyleMode.MATERIAL_EXPRESSIVE
                else -> com.danila.nimbo.ui.theme.ElementStyleMode.SIGNAL
            }.persistedValue
            val backgroundAnimationEnabled by preferencesManager.backgroundAnimationEnabledState
            val liquidRefractionEnabled by preferencesManager.liquidRefractionEnabledState
            val highContrastUi by preferencesManager.highContrastUiState
            val reducedTransparency by preferencesManager.reducedTransparencyState
            val pureBlackMode by preferencesManager.pureBlackModeState
            val globalBrightness by preferencesManager.globalBrightnessState
            val globalTransparency by preferencesManager.globalTransparencyState
            val globalBlur by preferencesManager.globalBlurState
            val globalCorners by preferencesManager.globalCornersState
            val hapticFeedbackEnabled by preferencesManager.hapticFeedbackEnabledState
            val hapticFeedbackStrength by preferencesManager.hapticFeedbackStrengthState
            val hapticFeedbackStyle by preferencesManager.hapticFeedbackStyleState

            val customAccentColor = remember(customAccentColorInt) { Color(customAccentColorInt) }
            val customGradientColor1 = remember(customGradientColor1Int) { Color(customGradientColor1Int) }
            val customGradientColor2 = remember(customGradientColor2Int) { Color(customGradientColor2Int) }
            val customGradientColor3 = remember(customGradientColor3Int) { Color(customGradientColor3Int) }
            val systemDark = isSystemInDarkTheme()
            val baseThemeIndex = themeIndex.mod(9)
            val effectiveThemeIndex = when (themeMode) {
                1 -> baseThemeIndex + 9
                2 -> baseThemeIndex
                else -> if (systemDark) baseThemeIndex else baseThemeIndex + 9
            }
            val hapticFeedback = rememberPreferenceAwareHapticFeedback(
                enabled = hapticFeedbackEnabled,
                strength = HapticStrength.fromPersistedValue(hapticFeedbackStrength),
                style = HapticStyle.fromPersistedValue(hapticFeedbackStyle)
            )

            CompositionLocalProvider(
                LocalPreferencesManager provides preferencesManager,
                LocalHapticFeedback provides hapticFeedback
            ) {
                NebulaGuardTheme(
                    themeIndex = effectiveThemeIndex,
                    isCustomAccent = isCustomAccent,
                    customAccentColor = customAccentColor,
                    gradientEffectsEnabled = gradientEffectsEnabled,
                    customGradientColor1 = customGradientColor1,
                    customGradientColor2 = customGradientColor2,
                    customGradientColor3 = customGradientColor3,
                    customGradientCount = customGradientCount,
                    useDynamicColor = useDynamicColor,
                    backgroundStyle = backgroundStyle,
                    backgroundPalette = backgroundPalette,
                    elementStyle = elementStyle,
                    backgroundAnimationEnabled = backgroundAnimationEnabled,
                    highContrastUi = highContrastUi,
                    reducedTransparency = reducedTransparency,
                    pureBlackMode = pureBlackMode,
                    textScale = textScale,
                    displayFont = displayFont,
                    globalBrightness = globalBrightness,
                    globalTransparency = globalTransparency,
                    globalBlur = globalBlur,
                    globalCorners = globalCorners,
                    liquidRefractionEnabled = liquidRefractionEnabled,
                    useSubscriptionTheme = useSubscriptionTheme,
                    subscriptionThemeSpec = subscriptionThemeSpec,
                    seasonalTheme = seasonalTheme
                ) {
                    val viewModel: MainViewModel = viewModel()
                    val profiles by viewModel.profilesState.collectAsState()

                    LaunchedEffect(pendingSubscriptionUrl, profiles.size) {
                        pendingSubscriptionUrl?.let { url ->
                            pendingSubscriptionUrl = null
                            viewModel.addSubscription(url)
                        }
                    }

                    LaunchedEffect(pendingPingTrigger) {
                        if (pendingPingTrigger > 0) viewModel.pingAllServers()
                    }

                    MainScreen(
                        initialScreen = intent.getStringExtra("OPEN_SCREEN"),
                        onConnect = { server -> connectWithPermission(server, viewModel) },
                        onGamingConnect = { server -> connectWithPermission(server, viewModel, gaming = true) },
                        onAutoConnect = { servers ->
                            // Compatibility callback: selecting Auto is passive while disconnected.
                            val profile = viewModel.profilesState.value.firstOrNull { profile ->
                                profile.servers == servers
                            }
                            if (profile != null) viewModel.selectAuto(profile)
                        },
                        onDisconnect = ::disconnectVpn,
                        onSubscriptionAdded = { url ->
                            viewModel.addSubscription(url)
                        },
                        onProfileDeleted = { url ->
                            viewModel.removeSubscription(url)
                        },
                        onProfileRefresh = { url ->
                            viewModel.refreshSubscription(url)
                        },
                        viewModel = viewModel
                    )
                }
            }
        }
    }

    override fun onStop() {
        super.onStop()
        if (!isChangingConfigurations) {
            // A persisted one-time check closes the gap between the in-app check
            // and the next periodic run after the user leaves or swipes Nimbo away.
            UpdateWorkScheduler.enqueueBackgroundCatchUp(this)
        }
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        setIntent(intent)
        handleIntent(intent)
    }

    private fun ensureNimboDefaults() {
        // Apply only onboarding state. Appearance defaults are fallbacks for absent keys;
        // an upgrade must never reset a user's palette, motion or imported app icon.
        if (!preferencesManager.getBoolean("nimbo_defaults_applied_v1", false)) {
            preferencesManager.setOnboardingComplete(true)
            preferencesManager.setBoolean("nimbo_defaults_applied_v1", true)
        }
    }

    private fun requestNotificationPermission() {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU &&
            checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS) != android.content.pm.PackageManager.PERMISSION_GRANTED
        ) {
            notificationPermissionLauncher.launch(Manifest.permission.POST_NOTIFICATIONS)
        }
    }

    private fun connectWithPermission(server: Server, viewModel: MainViewModel, gaming: Boolean = false) {
        if (!hasUsableVpnOnlySelection()) {
            pendingVpnServer = null
            val isEnglish = resources.configuration.locales[0].language == "en"
            viewModel.showTopNotification(
                message = if (isEnglish) {
                    "Select at least one installed app for VPN"
                } else {
                    "Выберите хотя бы одно установленное приложение для VPN"
                },
                type = NotificationType.ERROR
            )
            return
        }

        val target = if (preferencesManager.autoServerSelectionDesired) {
            val profile = viewModel.profilesState.value.firstOrNull {
                it.url == preferencesManager.autoServerSelectionProfileUrl
            }
            val candidates = com.danila.nimbo.vpn.VpnCorePolicy.candidates(preferencesManager.vpnCore,
                profile?.servers.orEmpty().filterNot { com.danila.nimbo.utils.isAutoBalancerServer(it) })
            candidates.firstOrNull { it.pingMeasurementKey() == server.pingMeasurementKey() }
                ?: candidates.firstOrNull()
        } else server
        if (target == null) {
            viewModel.showTopNotification(com.danila.nimbo.vpn.VpnCorePolicy.message(
                com.danila.nimbo.vpn.VpnCorePolicy.Rejection.NO_COMPATIBLE_SERVERS,
                preferencesManager.appLanguage == "en"), type = NotificationType.ERROR)
            return
        }
        com.danila.nimbo.vpn.VpnCorePolicy.rejection(preferencesManager.vpnCore, target)?.let {
            viewModel.showTopNotification(com.danila.nimbo.vpn.VpnCorePolicy.message(it,
                preferencesManager.appLanguage == "en"), type = NotificationType.ERROR)
            return
        }
        // Consent belongs to this exact selection, not to a later manual pick/disconnect.
        if (pendingConnectionOperation != null) return
        pendingConnectionOperation = VpnManager.connectionOperations.invalidate()
        pendingVpnServer = target to gaming
        if (!com.danila.nimbo.vpn.DpiBypassOverlay.isLocalBypassServer(target)) {
            VpnManager.selectedServer = target
            if (!preferencesManager.autoServerSelectionDesired) {
                target.profileUrl?.let { preferencesManager.saveLastSelectedProfileUrl(it) }
            }
        }

        val permissionIntent = VpnService.prepare(this)
        if (permissionIntent != null) {
            vpnPermissionLauncher.launch(permissionIntent)
        } else {
            startVpnService(target, gaming)
            pendingVpnServer = null
            pendingConnectionOperation = null
        }
    }

    private fun hasUsableVpnOnlySelection(): Boolean =
        VpnTunPolicy.hasUsableVpnOnlySelection(
            proxyByApp = preferencesManager.proxyByApp,
            ownPackage = packageName,
            selectedPackages = preferencesManager.getAppVpnOnlyList(),
            isInstalled = { candidate ->
                runCatching {
                    @Suppress("DEPRECATION")
                    packageManager.getApplicationInfo(candidate, 0)
                }.isSuccess
            }
        )

    private fun startVpnService(server: Server, gaming: Boolean) {
        val intent = MyVpnService.createConnectIntent(this, server).putExtra(MyVpnService.EXTRA_GAMING, gaming)
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
            startForegroundService(intent)
        } else {
            startService(intent)
        }
    }

    private fun disconnectVpn() {
        VpnManager.connectionOperations.invalidate()
        pendingVpnServer = null
        pendingConnectionOperation = null
        val intent = Intent(this, MyVpnService::class.java).apply {
            action = MyVpnService.ACTION_DISCONNECT
        }
        startService(intent)
    }

    private fun handleIntent(intent: Intent?) {
        if (intent?.getBooleanExtra("TRIGGER_PING", false) == true) {
            // Bump a counter — the LaunchedEffect downstream watches this token
            // so re-tapping the ping action while the activity is already alive
            // keeps firing fresh pings.
            pendingPingTrigger += 1
            intent.removeExtra("TRIGGER_PING")
        }

        val uri = intent?.data ?: return
        val scheme = uri.scheme ?: return
        if (scheme != "nimbo" && scheme != "nebula") return

        val host = uri.host ?: return
        if (host != "add" && host != "subscription") return

        pendingSubscriptionUrl = extractSubscriptionUrl(uri, scheme, host)
    }

    private fun extractSubscriptionUrl(uri: Uri, scheme: String, host: String): String? {
        val fullUri = uri.toString()
        val prefix = "$scheme://$host/"
        val rawCandidate = when {
            fullUri.startsWith(prefix) -> fullUri.substring(prefix.length)
            !uri.getQueryParameter("url").isNullOrBlank() -> uri.getQueryParameter("url")
            !uri.path.isNullOrBlank() -> uri.path?.trim('/')
            else -> null
        } ?: return null

        val candidate = rawCandidate.trim()
        if (candidate.startsWith("http://") || candidate.startsWith("https://")) return candidate

        val decoded = runCatching { URLDecoder.decode(candidate, Charsets.UTF_8.name()) }
            .getOrNull()
            ?.trim()
            ?: return null

        return if (decoded.startsWith("http://") || decoded.startsWith("https://")) decoded else null
    }

    override fun onResume() {
        super.onResume()
        enableHighRefreshRate()
    }

    /**
     * Requests the highest refresh-rate display mode matching the active physical resolution
     * (e.g. 90 / 120 / 144 / 165 Hz) so animations, map/globe rendering, and widget stacks run
     * at full native smoothness on high-refresh-rate panels (Xiaomi HyperOS, Samsung, Pixel, etc.).
     */
    private fun enableHighRefreshRate() {
        runCatching {
            val activeDisplay = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
                display
            } else {
                @Suppress("DEPRECATION")
                windowManager.defaultDisplay
            } ?: return

            val currentMode = activeDisplay.mode
            val bestMode = activeDisplay.supportedModes
                .filter {
                    it.physicalWidth == currentMode.physicalWidth &&
                        it.physicalHeight == currentMode.physicalHeight
                }
                .maxByOrNull { it.refreshRate }
                ?: activeDisplay.supportedModes.maxByOrNull { it.refreshRate }
                ?: return

            val attrs = window.attributes
            if (attrs.preferredDisplayModeId != bestMode.modeId ||
                attrs.preferredRefreshRate != bestMode.refreshRate
            ) {
                attrs.preferredDisplayModeId = bestMode.modeId
                attrs.preferredRefreshRate = bestMode.refreshRate
                window.attributes = attrs
            }
        }
    }
}
