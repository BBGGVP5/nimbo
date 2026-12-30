package com.danila.nimbo.ui.screens

import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import androidx.compose.ui.text.font.FontWeight
import com.danila.nimbo.shared.ui.nimboLens
import com.danila.nimbo.sync.*
import com.danila.nimbo.ui.components.NimboPanel
import com.danila.nimbo.utils.PreferencesManager
import java.util.UUID
import kotlinx.coroutines.*

@Composable
internal fun NimboRemoteCard(prefs: PreferencesManager, devices: List<PairedDesktopDevice>) {
    var selected by remember { mutableStateOf<String?>(null) }
    val device = devices.firstOrNull { it.deviceId == selected }
    NimboPanel(Modifier.fillMaxWidth()) {
        Column(Modifier.padding(16.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
            Text("Nimbo Remote", style = MaterialTheme.typography.titleLarge, fontWeight = FontWeight.Bold)
            Text("На ПК откройте «Синхронизация», выберите телефон и разрешите управление на 15 минут.",
                style = MaterialTheme.typography.bodySmall)
            for (peer in devices) {
                val active = peer.deviceId == device?.deviceId
                OutlinedButton(onClick = { selected = if (active) null else peer.deviceId },
                    modifier = Modifier.fillMaxWidth().heightIn(min = 48.dp).nimboLens(RoundedCornerShape(16.dp)),
                    shape = RoundedCornerShape(16.dp)) {
                    Text(if (active) "Закрыть пульт · ${peer.name}" else "Открыть пульт · ${peer.name}")
                }
            }
            if (device != null) key(device.deviceId) { PcControls(device, prefs) }
        }
    }
}

@Composable
private fun PcControls(device: PairedDesktopDevice, prefs: PreferencesManager) {
    var status by remember { mutableStateOf<SyncWireResponse?>(null) }
    var error by remember { mutableStateOf<String?>(null) }
    var loading by remember { mutableStateOf(false) }
    val scope = rememberCoroutineScope()
    var menu by remember { mutableStateOf(false) }
    var index by remember { mutableIntStateOf(0) }
    suspend fun exchange(command: String? = null) {
        if (loading) return
        val before = status
        if (command != null && before?.ticket == null) return
        loading = true
        try {
            require(CrossSyncProtocol.isPrivateIpv4(device.host) && device.port in 1024..65535)
            val id = UUID.randomUUID().toString()
            val response = CrossSyncClient().exchangePaired(device, SyncWireRequest(
                action = "remote", deviceId = prefs.getOrCreateCrossSyncDeviceId(), requestId = id,
                ticket = if (command == null) null else before?.ticket, command = command,
                server = if (command == "connect") index else null), "wifi")
            require(response.requestId == id)
            status = response.takeIf { it.state == "remote" || it.state == "queued" }
            if (before?.servers != status?.servers) {
                index = status?.current ?: 0
                menu = false
            }
            error = if (status == null) "На ПК не разрешён доступ или время истекло" else null
        } catch (e: CancellationException) {
            throw e
        } catch (_: Exception) {
            status = null
            error = "Не удалось получить состояние. Проверьте Wi-Fi и разрешение на ПК."
        } finally { loading = false }
    }
    LaunchedEffect(device.deviceId) {
        exchange()
        while (isActive) {
            delay(if (status?.busy == true) 1500L else 6000L)
            if (status != null && !menu) exchange()
        }
    }
    val state = status
    if (state == null) {
        Text(error ?: "Проверяем соединение…")
        if (error != null) TextButton(onClick = { scope.launch { exchange() } },
            modifier = Modifier.nimboLens(), enabled = !loading) { Text("Обновить") }
    } else {
        val servers = state.servers.orEmpty()
        val current = state.current?.let { servers.getOrNull(it) }
        val allowed = !loading && !state.busy && state.ticket != null
        Text((if (state.busy) "Выполняется…" else if (state.connected) "VPN · ${current ?: "Подключён"}" else "VPN отключён") +
            "  ·  %d:%02d".format(state.remaining / 60, state.remaining % 60))
        Box {
            OutlinedButton({ menu = true }, Modifier.fillMaxWidth().nimboLens(androidx.compose.foundation.shape.CircleShape),
                enabled = servers.isNotEmpty()) { Text(servers.getOrNull(index) ?: "Нет серверов") }
            DropdownMenu(expanded = menu, onDismissRequest = { menu = false }) {
                servers.forEachIndexed { i, name -> DropdownMenuItem(text = { Text(name) },
                    onClick = { index = i; menu = false; scope.launch { exchange() } }) }
            }
        }
        Button({ scope.launch { exchange("connect") } }, Modifier.fillMaxWidth().nimboLens(androidx.compose.foundation.shape.CircleShape, primary = true),
            enabled = allowed && index in servers.indices && (!state.connected || index != state.current)) {
            Text(if (state.connected) "Сменить сервер на ПК" else "Подключить ПК")
        }
        if (state.connected) OutlinedButton({ scope.launch { exchange("disconnect") } }, Modifier.fillMaxWidth()
            .nimboLens(androidx.compose.foundation.shape.CircleShape), enabled = allowed) { Text("Отключить VPN на ПК") }
    }
}
