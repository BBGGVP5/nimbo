package com.danila.nimbo.ui.screens

import com.danila.nimbo.shared.ui.nimboSwitchLens
import android.content.Intent
import android.net.Uri
import android.provider.Settings
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.layout.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.LifecycleEventObserver
import androidx.lifecycle.compose.LocalLifecycleOwner
import com.danila.nimbo.vpn.GamingMonitor

@Composable
internal fun GamingVisibility() {
    val lifecycle = LocalLifecycleOwner.current.lifecycle
    DisposableEffect(lifecycle) {
        val observer = LifecycleEventObserver { _, _ ->
            GamingMonitor.pageVisible.value = lifecycle.currentState.isAtLeast(Lifecycle.State.RESUMED)
        }
        lifecycle.addObserver(observer)
        onDispose {
            lifecycle.removeObserver(observer)
            GamingMonitor.pageVisible.value = false
        }
    }
}

@Composable
internal fun GamingHudControl() {
    val context = LocalContext.current
    val enabled by GamingMonitor.hudEnabled
    var error by remember { mutableStateOf(false) }
    val permission = rememberLauncherForActivityResult(ActivityResultContracts.StartActivityForResult()) {
        GamingMonitor.hudEnabled.value = Settings.canDrawOverlays(context)
        error = !GamingMonitor.hudEnabled.value
    }
    Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(12.dp)) {
        Column(Modifier.weight(1f)) {
            Text("Виджет поверх игр", color = MaterialTheme.colorScheme.onBackground, fontSize = 15.sp)
            Text(if (error) "Разрешите показ поверх приложений в настройках Android."
                else "Пинг HTTPS и скорость при активном VPN. Видно и поверх других приложений.",
                color = MaterialTheme.colorScheme.onBackground.copy(.7f), fontSize = 12.sp, lineHeight = 16.sp)
        }
        Switch(enabled, { next ->
            error = false
            if (!next || Settings.canDrawOverlays(context)) GamingMonitor.hudEnabled.value = next
            else runCatching {
                permission.launch(Intent(Settings.ACTION_MANAGE_OVERLAY_PERMISSION, Uri.parse("package:" + context.packageName)))
            }.onFailure { error = true }
        }, modifier = Modifier.nimboSwitchLens())
    }
}
