package com.danila.nimbo.vpn

import android.content.Context
import android.graphics.Color
import android.graphics.PixelFormat
import android.graphics.drawable.GradientDrawable
import android.os.PowerManager
import android.os.SystemClock
import android.provider.Settings
import android.view.Gravity
import android.view.WindowManager
import android.widget.TextView
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.snapshotFlow
import kotlinx.coroutines.*
import kotlinx.coroutines.flow.collectLatest
import java.net.HttpURLConnection
import java.net.URL

/** One sampler per VPN session. Both the HUD and the foreground page use its results. */
internal object GamingMonitor {
    val pageVisible = mutableStateOf(false)
    val hudEnabled = mutableStateOf(false)
    val samples = mutableStateOf(emptyList<Int>())

    fun attach(context: Context, scope: CoroutineScope) = scope.launch(Dispatchers.Main.immediate) {
        val window = context.getSystemService(WindowManager::class.java)
        val power = context.getSystemService(PowerManager::class.java)
        snapshotFlow {
            Triple(VpnManager.state.value, VpnManager.connectedServer.value?.selectionKey(),
                pageVisible.value || hudEnabled.value)
        }.collectLatest { (state, _, requested) ->
            samples.value = emptyList()
            if (!requested || state != VpnState.CONNECTED) return@collectLatest
            var hud: TextView? = null
            var next = 0L
            var request: Deferred<Int>? = null
            try {
                coroutineScope {
                    while (isActive) {
                        val show = hudEnabled.value && !pageVisible.value && power.isInteractive &&
                            Settings.canDrawOverlays(context)
                        if (!show) {
                            hud?.let { runCatching { window.removeViewImmediate(it) } }
                            hud = null
                        } else if (hud == null) {
                            hud = runCatching { createOverlay(context, window) }.getOrNull()
                            if (hud == null) hudEnabled.value = false
                        }
                        val now = SystemClock.elapsedRealtime()
                        if (request?.isCompleted == true) {
                            samples.value = (samples.value + request.await()).takeLast(20)
                            request = null
                        }
                        if (power.isInteractive && (pageVisible.value || hud != null) && now >= next && request == null) {
                            next = now + 4000
                            request = async(Dispatchers.IO) { measureHttps() }
                        }
                        val ms = samples.value.lastOrNull()?.takeIf { it > 0 }?.let { "$it ms" } ?: "—"
                        hud?.text = "HTTPS  $ms    ↓ ${VpnManager.downloadSpeed.value / 1024}    ↑ ${VpnManager.uploadSpeed.value / 1024} KB/s"
                        delay(500)
                    }
                }
            } finally {
                hud?.let { runCatching { window.removeViewImmediate(it) } }
                samples.value = emptyList()
            }
        }
    }

    private fun measureHttps(): Int = runCatching {
        val connection = URL("https://www.gstatic.com/generate_204").openConnection() as HttpURLConnection
        try {
            connection.connectTimeout = 2400
            connection.readTimeout = 2400
            connection.useCaches = false
            connection.instanceFollowRedirects = false
            val start = SystemClock.elapsedRealtime()
            if (connection.responseCode == 204) (SystemClock.elapsedRealtime() - start).toInt().coerceAtLeast(1)
            else -1
        } finally { connection.disconnect() }
    }.getOrDefault(-1)

    private fun createOverlay(context: Context, window: WindowManager): TextView {
        val density = context.resources.displayMetrics.density
        val inset = (8 * density).toInt()
        val view = TextView(context).apply {
            textSize = 12f
            setTextColor(Color.WHITE)
            setPadding(inset, inset / 2, inset, inset / 2)
            background = GradientDrawable().apply {
                cornerRadius = 12 * density
                setColor(Color.BLACK)
            }
        }
        val params = WindowManager.LayoutParams(
            WindowManager.LayoutParams.WRAP_CONTENT, WindowManager.LayoutParams.WRAP_CONTENT,
            WindowManager.LayoutParams.TYPE_APPLICATION_OVERLAY,
            WindowManager.LayoutParams.FLAG_NOT_FOCUSABLE or WindowManager.LayoutParams.FLAG_NOT_TOUCHABLE,
            PixelFormat.TRANSLUCENT
        ).apply {
            alpha = .75f
            gravity = Gravity.TOP or Gravity.END
            x = inset
            y = inset
        }
        window.addView(view, params)
        return view
    }
}
