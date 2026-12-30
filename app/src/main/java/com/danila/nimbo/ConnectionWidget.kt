package com.danila.nimbo

import android.app.PendingIntent
import android.appwidget.AppWidgetManager
import android.appwidget.AppWidgetProvider
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.widget.RemoteViews
import androidx.compose.runtime.snapshotFlow
import com.danila.nimbo.vpn.VpnManager
import com.danila.nimbo.vpn.VpnState
import kotlinx.coroutines.*

class ConnectionWidget : AppWidgetProvider() {
    override fun onUpdate(context: Context, manager: AppWidgetManager, ids: IntArray) = update(context, manager, ids)

    companion object {
        fun observe(app: Context) {
            CoroutineScope(SupervisorJob() + Dispatchers.Main.immediate).launch {
                snapshotFlow { VpnManager.state.value to VpnManager.connectedServer.value?.name }.collect {
                    runCatching {
                        val manager = AppWidgetManager.getInstance(app)
                        val ids = manager.getAppWidgetIds(ComponentName(app, ConnectionWidget::class.java))
                        if (ids.isNotEmpty()) update(app, manager, ids)
                    }
                }
            }
        }

        private fun update(ctx: Context, manager: AppWidgetManager, ids: IntArray) {
            val ru = ctx.resources.configuration.locales[0].language == "ru"
            val label = when (VpnManager.state.value) {
                VpnState.CONNECTED -> VpnManager.connectedServer.value?.name?.takeUnless {
                    it.isBlank() || "://" in it || '@' in it || '?' in it
                }?.take(52) ?: if (ru) "Подключено" else "Connected"
                VpnState.CONNECTING -> if (ru) "Подключение…" else "Connecting…"
                VpnState.DISCONNECTED -> if (ru) "Отключено" else "Disconnected"
            }
            fun open(target: Class<*>) = PendingIntent.getActivity(ctx, 0,
                Intent(ctx, target).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK),
                PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT)
            manager.updateAppWidget(ids, RemoteViews(ctx.packageName, R.layout.nimbo_connection_widget).apply {
                setTextViewText(R.id.nimbo_widget_status, label)
                setTextViewText(R.id.nimbo_widget_action, if (ru) "Серверы" else "Servers")
                setOnClickPendingIntent(R.id.nimbo_widget_body, open(MainActivity::class.java))
                setOnClickPendingIntent(R.id.nimbo_widget_action, open(QuickControlsActivity::class.java))
            })
        }
    }
}
