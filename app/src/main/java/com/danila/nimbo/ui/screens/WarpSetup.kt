package com.danila.nimbo.ui.screens

import androidx.compose.foundation.layout.*
import androidx.compose.foundation.selection.toggleable
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalUriHandler
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.unit.dp
import com.danila.nimbo.mihomo.MihomoBridge
import com.danila.nimbo.mihomo.MihomoException
import com.danila.nimbo.mihomo.MihomoProfiles
import com.danila.nimbo.network.WarpProfile
import com.danila.nimbo.ui.components.NebulaMorphicDialog
import com.danila.nimbo.ui.i18n.loc
import com.danila.nimbo.ui.i18n.t
import kotlinx.coroutines.*

@Composable
internal fun WarpSetup(onClose: () -> Unit, onAdded: () -> Unit) {
    val context = LocalContext.current.applicationContext
    val links = LocalUriHandler.current
    val scope = rememberCoroutineScope()
    var transport by remember { mutableStateOf(WarpProfile.Transport.AWG) }
    var consent by remember { mutableStateOf(false) }
    var busy by remember { mutableStateOf(false) }
    var error by remember { mutableStateOf<String?>(null) }
    NebulaMorphicDialog(
        title = "Cloudflare WARP", onDismissRequest = { if (!busy) onClose() },
        description = t("Выберите транспорт. Порт можно сменить в группе WARP в профиле Mihomo.",
            "Choose a transport. Change the port in the WARP group of the Mihomo profile."),
        confirmButtonText = null, cancelButtonText = null, onConfirm = {}
    ) {
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            WarpProfile.Transport.entries.forEach { option ->
                FilterChip(selected = option == transport, enabled = !busy, onClick = { transport = option; error = null },
                    label = { Text(option.label + " · " + option.ports.size) }, modifier = Modifier.weight(1f).heightIn(min = 48.dp))
            }
        }
        Text("UDP  " + transport.ports.joinToString("  /  "), style = MaterialTheme.typography.bodyMedium)
        Text(t("Cloudflare получит публичные ключи и случайный идентификатор регистрации. Приватный ключ сохранится в профиле.",
            "Cloudflare receives public keys and a random registration ID. The private key stays in the profile."))
        TextButton(onClick = { links.openUri(WarpProfile.TERMS) }) {
            Text(t("Условия Cloudflare", "Cloudflare terms"))
        }
        Row(Modifier.fillMaxWidth().heightIn(min = 48.dp).toggleable(consent, enabled = !busy, role = Role.Checkbox,
            onValueChange = { consent = it }), verticalAlignment = Alignment.CenterVertically) {
            Checkbox(consent, null, enabled = !busy)
            Spacer(Modifier.width(10.dp))
            Text(t("Я принимаю условия WARP", "I accept the WARP terms"))
        }
        error?.let { Text(it, color = MaterialTheme.colorScheme.error) }
        Button(modifier = Modifier.fillMaxWidth().heightIn(min = 48.dp), enabled = !busy && consent,
            shape = RoundedCornerShape(10.dp), onClick = {
                if (busy || !consent) return@Button
                val accepted = consent
                busy = true
                consent = false
                error = null
                scope.launch {
                    try {
                        withContext(Dispatchers.IO) {
                            val source = WarpProfile.create(transport, accepted)
                            ensureActive()
                            MihomoBridge.preflight(source)
                            MihomoProfiles.importProfile(context, transport.title, source)
                        }
                        onAdded()
                    } catch (e: CancellationException) {
                        throw e
                    } catch (e: WarpProfile.Rejected) {
                        error = "Cloudflare WARP · HTTP " + e.status
                    } catch (_: MihomoException) {
                        error = loc("Mihomo не принял профиль WARP", "Mihomo rejected the WARP profile")
                    } catch (_: Exception) {
                        error = loc("Не удалось создать профиль WARP. Проверьте подключение и повторите позже.",
                            "Could not create WARP profile. Check the connection and try again later.")
                    } finally {
                        busy = false
                    }
                }
            }) {
            Text(if (busy) t("Создаём…", "Creating…") else t("Создать профиль", "Create profile"))
        }
    }
}
