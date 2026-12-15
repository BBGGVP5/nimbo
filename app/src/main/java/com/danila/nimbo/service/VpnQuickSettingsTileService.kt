package com.danila.nimbo.service

import android.annotation.SuppressLint
import android.app.PendingIntent
import android.content.Intent
import android.net.VpnService
import android.os.Build
import android.service.quicksettings.Tile
import android.service.quicksettings.TileService
import android.util.Log
import com.danila.nimbo.QuickConnectActivity
import com.danila.nimbo.R
import com.danila.nimbo.model.Server
import com.danila.nimbo.network.displayPingMs
import com.danila.nimbo.vpn.MyVpnService
import com.danila.nimbo.vpn.VpnManager
import com.danila.nimbo.vpn.VpnRecoveryStatus
import com.danila.nimbo.vpn.VpnState
import com.danila.nimbo.utils.PreferencesManager
import kotlinx.coroutines.*
import androidx.compose.runtime.snapshotFlow

internal data class TilePresentation(
    val state: Int,
    val label: String,
    val subtitle: String
)

internal object VpnTilePresentation {
    fun resolve(
        vpnState: VpnState,
        connectedServer: Server?,
        autoSelected: Boolean,
        autoServerName: String? = null,
        targetServer: Server? = null,
        lastSelectedServer: Server? = null,
        lastConnectedServerName: String = "",
        recoveryStatus: VpnRecoveryStatus = VpnRecoveryStatus.IDLE,
        hasError: Boolean = false,
        pingProtocol: Int = 0,
        isRu: Boolean = true
    ): TilePresentation {
        val tileState = when (vpnState) {
            VpnState.CONNECTED -> Tile.STATE_ACTIVE
            VpnState.DISCONNECTED -> Tile.STATE_INACTIVE
            VpnState.CONNECTING -> Tile.STATE_UNAVAILABLE
        }
        val activeName = connectedServer?.name
            ?: autoServerName?.takeIf { autoSelected && it.isNotBlank() }
            ?: lastConnectedServerName.takeIf { it.isNotBlank() }
        val targetName = targetServer?.name
            ?: connectedServer?.name
            ?: lastSelectedServer?.name
            ?: autoServerName?.takeIf { it.isNotBlank() }

        val label = when (vpnState) {
            VpnState.CONNECTED -> activeName ?: "Nimbo"
            VpnState.CONNECTING -> targetName ?: if (isRu) "Подключение..." else "Connecting..."
            VpnState.DISCONNECTED -> "Nimbo"
        }

        val subtitle = when {
            recoveryStatus == VpnRecoveryStatus.WAITING_FOR_NETWORK ->
                if (isRu) "Ожидание сети" else "Waiting for network"
            recoveryStatus == VpnRecoveryStatus.RETRYING ->
                if (isRu) "Переподключение..." else "Reconnecting..."
            hasError && vpnState == VpnState.DISCONNECTED ->
                if (isRu) "Ошибка · удерживайте для выбора" else "Connection failed · hold to open"
            vpnState == VpnState.CONNECTED -> {
                val pingMs = displayPingMs(connectedServer?.ping, pingProtocol)?.takeIf { it > 0 }
                val autoTag = if (autoSelected) (if (isRu) "Авто" else "Auto") else null
                when {
                    pingMs != null && autoTag != null -> "$autoTag · $pingMs ${if (isRu) "мс" else "ms"}"
                    pingMs != null -> "$pingMs ${if (isRu) "мс" else "ms"}"
                    autoTag != null -> if (isRu) "Авто · Подключено" else "Auto · Connected"
                    else -> if (isRu) "Подключено" else "Connected"
                }
            }
            vpnState == VpnState.CONNECTING ->
                if (isRu) "Подключение..." else "Connecting..."
            lastSelectedServer != null ->
                if (isRu) "Готов · ${lastSelectedServer.name}" else "Ready · ${lastSelectedServer.name}"
            else ->
                if (isRu) "Отключено" else "Disconnected"
        }

        return TilePresentation(state = tileState, label = label, subtitle = subtitle)
    }
}

class VpnQuickSettingsTileService : TileService() {

    private val scope = CoroutineScope(Dispatchers.Main + SupervisorJob())
    private lateinit var preferencesManager: PreferencesManager
    private var observer: Job? = null

    companion object {
        private const val REQUEST_OPEN_APP = 1001
        private const val REQUEST_QUICK_CONNECT = 1002
    }

    override fun onCreate() {
        super.onCreate()
        preferencesManager = PreferencesManager(applicationContext)
        Log.d("VpnTile", "TileService created")
    }

    override fun onStartListening() {
        super.onStartListening()
        Log.d("VpnTile", "Tile onStartListening")

        startStateObserver()
        updateTileState()
    }

    override fun onStopListening() {
        super.onStopListening()
        scope.coroutineContext.cancelChildren()
    }

    // Observe Compose state only while the system is displaying the tile.
    private fun startStateObserver() {
        observer?.cancel()
        observer = scope.launch {
            snapshotFlow {
                listOf(
                    VpnManager.state.value,
                    VpnManager.connectedServer.value?.name,
                    VpnManager.connectedServer.value?.ping,
                    VpnManager.autoSelection.value.selected,
                    VpnManager.autoSelection.value.serverName,
                    VpnManager.selectedServer?.selectionKey(),
                    VpnManager.recoveryStatus.value,
                    VpnManager.lastConnectionError.value != null
                )
            }.collect {
                updateTileState()
            }
        }
    }

    override fun onDestroy() {
        scope.cancel()
        super.onDestroy()
    }

    @SuppressLint("StartActivityAndCollapseDeprecated")
    @Suppress("DEPRECATION")
    override fun onClick() {
        super.onClick()
        if (isLocked) { unlockAndRun { performToggle() }; return }
        performToggle()
    }

    private fun performToggle() {
        Log.d("VpnTile", "Tile onClick")

        val currentState = VpnManager.state.value
        if (currentState == VpnState.CONNECTING) {
            updateTileState()
            return
        }

        val isVpnRunning = currentState == VpnState.CONNECTED

        if (!isVpnRunning) {
            val selectedServer = loadLastSelectedServer()

            if (selectedServer == null) {
                Log.d("VpnTile", "No server found → opening app")
                openApp()
                return
            }

            Log.d(
                "VpnTile",
                "Connecting to: ${selectedServer.name} (${selectedServer.host}:${selectedServer.port})"
            )

            VpnManager.selectedServer = selectedServer

            preferencesManager.saveLastSelectedServer(selectedServer)

            try {
                val prepareIntent = VpnService.prepare(this)

                if (prepareIntent != null) {
                    startActivityAndCollapseCompat(
                        createQuickConnectIntent(selectedServer),
                        REQUEST_QUICK_CONNECT
                    )

                } else {
                    val intent = MyVpnService.createConnectIntent(this, selectedServer)

                    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
                        startForegroundService(intent)
                    } else {
                        startService(intent)
                    }
                }

            } catch (e: Exception) {
                Log.e("VpnTile", "Failed to connect", e)
                openApp()
            }

        } else {
            Log.d("VpnTile", "Disconnecting")

            val intent = Intent(this, MyVpnService::class.java).apply {
                action = MyVpnService.ACTION_DISCONNECT
            }

            startService(intent)
        }
    }

    private fun loadLastSelectedServer(): Server? {
        var server = preferencesManager.loadLastSelectedServer()
        if (server != null) return server

        server = VpnManager.selectedServer
        if (server != null) return server

        val profiles = preferencesManager.loadProfiles()
        if (profiles.isEmpty()) return null

        val allServers = profiles.flatMap { it.servers }
        if (allServers.isEmpty()) return null

        val pinnedKeys = preferencesManager.getPinnedServerKeys()
        val bestPinned = allServers
            .asSequence()
            .filter { (it.pingKey() in pinnedKeys || it.selectionKey() in pinnedKeys) && (it.ping ?: -1) > 0 }
            .minByOrNull { it.ping ?: Int.MAX_VALUE }
        if (bestPinned != null) {
            preferencesManager.saveLastSelectedServer(bestPinned)
            return bestPinned
        }

        val bestOverall = allServers
            .asSequence()
            .filter { (it.ping ?: -1) > 0 }
            .minByOrNull { it.ping ?: Int.MAX_VALUE }
        if (bestOverall != null) {
            preferencesManager.saveLastSelectedServer(bestOverall)
            return bestOverall
        }

        val lastProfileUrl = preferencesManager.loadLastSelectedProfileUrl()
        val profile = profiles.find { it.url == lastProfileUrl } ?: profiles.firstOrNull { it.servers.isNotEmpty() } ?: profiles.firstOrNull()
        server = profile?.servers?.firstOrNull()

        server?.let {
            preferencesManager.saveLastSelectedServer(it)
        }

        return server
    }

    @SuppressLint("StartActivityAndCollapseDeprecated")
    @Suppress("DEPRECATION")
    private fun openApp() {
        try {
            val launchIntent = Intent(this, com.danila.nimbo.QuickControlsActivity::class.java)
            launchIntent.let {
                it.flags = Intent.FLAG_ACTIVITY_NEW_TASK or 
                          Intent.FLAG_ACTIVITY_SINGLE_TOP or 
                          Intent.FLAG_ACTIVITY_REORDER_TO_FRONT
                it.addCategory(Intent.CATEGORY_LAUNCHER)
                startActivityAndCollapseCompat(it, REQUEST_OPEN_APP)
            }
        } catch (e: Exception) {
            Log.e("VpnTile", "Error opening app", e)
        }
    }

    private fun createQuickConnectIntent(server: Server): Intent {
        return Intent(this, QuickConnectActivity::class.java).apply {
            flags = Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_CLEAR_TOP
            putExtras(MyVpnService.createConnectIntent(this@VpnQuickSettingsTileService, server))
        }
    }

    @SuppressLint("StartActivityAndCollapseDeprecated")
    @Suppress("DEPRECATION")
    private fun startActivityAndCollapseCompat(intent: Intent, requestCode: Int) {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.UPSIDE_DOWN_CAKE) {
            val pendingIntent = PendingIntent.getActivity(
                this,
                requestCode,
                intent,
                PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE
            )
            startActivityAndCollapse(pendingIntent)
        } else {
            startActivityAndCollapse(intent)
        }
    }

    private fun updateTileState() {
        val tile = qsTile ?: return
        val autoProgress = VpnManager.autoSelection.value
        val isRu = preferencesManager.appLanguage != "en"
        val presentation = VpnTilePresentation.resolve(
            vpnState = VpnManager.state.value,
            connectedServer = VpnManager.connectedServer.value,
            autoSelected = autoProgress.selected,
            autoServerName = autoProgress.serverName,
            targetServer = VpnManager.selectedServer ?: preferencesManager.loadLastSelectedServer(),
            lastSelectedServer = preferencesManager.loadLastSelectedServer() ?: VpnManager.selectedServer,
            lastConnectedServerName = preferencesManager.lastConnectedServerName,
            recoveryStatus = VpnManager.recoveryStatus.value,
            hasError = VpnManager.lastConnectionError.value != null,
            pingProtocol = preferencesManager.pingProtocol,
            isRu = isRu
        )

        tile.state = presentation.state
        tile.label = presentation.label

        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
            tile.subtitle = presentation.subtitle
        }

        tile.icon = android.graphics.drawable.Icon.createWithResource(
            this,
            R.drawable.nimbo_cloud
        )

        tile.updateTile()
    }
}


