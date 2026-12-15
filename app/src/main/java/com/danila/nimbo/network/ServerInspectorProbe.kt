package com.danila.nimbo.network

import android.content.Context
import android.os.SystemClock
import com.danila.nimbo.model.Server
import com.danila.nimbo.vpn.AutoSelectionProbe
import com.danila.nimbo.vpn.HealthProxySessions
import com.danila.nimbo.vpn.LocalProxyConfig
import com.danila.nimbo.vpn.XrayManager
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import okhttp3.OkHttpClient
import okhttp3.Request
import java.net.InetSocketAddress
import java.net.Proxy
import java.net.Socket
import java.net.URLEncoder
import java.util.Locale
import java.util.concurrent.TimeUnit

data class ServerInspectResult(
    val serverKey: String,
    val tcpMs: Long? = null,
    val ttfbMs: Long? = null,
    val downloadMbps: Double? = null,
    val exitIp: String? = null,
    val exitCountry: String? = null,
    val viaActiveTunnel: Boolean = false,
    val error: String? = null
)

internal object ServerInspectorProbe {

    internal fun parseCloudflareTrace(body: String): Pair<String?, String?> {
        var ip: String? = null
        var country: String? = null
        for (line in body.lineSequence()) {
            val trimmed = line.trim()
            if (trimmed.startsWith("ip=")) {
                ip = trimmed.removePrefix("ip=").trim().takeIf { it.isNotEmpty() }
            } else if (trimmed.startsWith("loc=")) {
                val code = trimmed.removePrefix("loc=").trim().uppercase(Locale.ROOT)
                if (code.length == 2 && code.all { it in 'A'..'Z' } && code != "XX") {
                    country = code
                }
            }
        }
        return ip to country
    }

    internal fun buildServerShareText(server: Server): String {
        val proto = server.protocol.lowercase(Locale.ROOT)
        val frag = URLEncoder.encode(server.name, "UTF-8").replace("+", "%20")
        return when {
            proto == "vless" && server.uuid.isNotBlank() -> {
                val params = mutableListOf(
                    "type=${server.network ?: "tcp"}",
                    "security=${server.security ?: if (server.tls == true) "tls" else "none"}"
                )
                server.flow?.takeIf { it.isNotBlank() }?.let { params += "flow=${enc(it)}" }
                server.sni?.takeIf { it.isNotBlank() }?.let { params += "sni=${enc(it)}" }
                server.fingerprint?.takeIf { it.isNotBlank() }?.let { params += "fp=${enc(it)}" }
                server.publicKey?.takeIf { it.isNotBlank() }?.let { params += "pbk=${enc(it)}" }
                server.shortId?.takeIf { it.isNotBlank() }?.let { params += "sid=${enc(it)}" }
                server.serviceName?.takeIf { it.isNotBlank() }?.let { params += "serviceName=${enc(it)}" }
                server.path?.takeIf { it.isNotBlank() }?.let { params += "path=${enc(it)}" }
                "vless://${server.uuid}@${server.host}:${server.port}?${params.joinToString("&")}#$frag"
            }
            proto == "trojan" && server.uuid.isNotBlank() -> {
                val params = mutableListOf("type=${server.network ?: "tcp"}")
                server.sni?.takeIf { it.isNotBlank() }?.let { params += "sni=${enc(it)}" }
                "trojan://${enc(server.uuid)}@${server.host}:${server.port}?${params.joinToString("&")}#$frag"
            }
            proto.startsWith("hysteria") || proto == "hy2" -> {
                val params = mutableListOf<String>()
                server.sni?.takeIf { it.isNotBlank() }?.let { params += "sni=${enc(it)}" }
                server.hysteriaObfs?.takeIf { it.isNotBlank() }?.let { params += "obfs=${enc(it)}" }
                server.hysteriaFinalMask?.takeIf { it.isNotBlank() }?.let { params += "fm=${enc(it)}" }
                val q = if (params.isEmpty()) "" else "?${params.joinToString("&")}"
                "hysteria2://${enc(server.uuid)}@${server.host}:${server.port}$q#$frag"
            }
            else -> "${server.name} · ${server.protocol.uppercase(Locale.ROOT)} · ${server.host}:${server.port}"
        }
    }

    private fun enc(v: String): String = URLEncoder.encode(v, "UTF-8").replace("+", "%20")

    suspend fun inspect(
        context: Context,
        server: Server,
        isConnectedToThisServer: Boolean,
        isAnyVpnActive: Boolean
    ): ServerInspectResult = withContext(Dispatchers.IO) {
        val key = server.pingKey()
        val tcpMs = if (server.host.isNotBlank() && server.port > 0) {
            runCatching {
                val start = SystemClock.elapsedRealtime()
                Socket().use { socket ->
                    socket.connect(InetSocketAddress(server.host, server.port), 3000)
                }
                (SystemClock.elapsedRealtime() - start).coerceAtLeast(1L)
            }.getOrNull()
        } else null

        if (isConnectedToThisServer) {
            val session = HealthProxySessions.active
            val builder = OkHttpClient.Builder()
                .connectTimeout(5, TimeUnit.SECONDS)
                .readTimeout(12, TimeUnit.SECONDS)
                .callTimeout(15, TimeUnit.SECONDS)
            if (session != null) {
                builder.proxy(Proxy(Proxy.Type.HTTP, InetSocketAddress(LocalProxyConfig.HOST, LocalProxyConfig.PORT)))
                val auth = okhttp3.Credentials.basic(session.username, session.password)
                builder.proxyAuthenticator { _, resp ->
                    if (resp.request.header("Proxy-Authorization") != null) null
                    else resp.request.newBuilder().header("Proxy-Authorization", auth).build()
                }
            }
            val client = builder.build()
            var exitIp: String? = null
            var exitCountry: String? = null
            var ttfbMs: Long? = null
            var error: String? = null

            runCatching {
                val t0 = SystemClock.elapsedRealtime()
                client.newCall(Request.Builder().url("https://www.cloudflare.com/cdn-cgi/trace").build())
                    .execute().use { resp ->
                        ttfbMs = (SystemClock.elapsedRealtime() - t0).coerceAtLeast(1L)
                        val body = resp.body?.string().orEmpty()
                        val parsed = parseCloudflareTrace(body)
                        exitIp = parsed.first
                        exitCountry = parsed.second
                    }
            }.onFailure {
                error = "Не удалось получить trace через активный туннель"
            }

            val downloadMbps = runCatching {
                val t0 = SystemClock.elapsedRealtime()
                client.newCall(Request.Builder().url("https://speed.cloudflare.com/__down?bytes=2000000").build())
                    .execute().use { resp ->
                        val bytes = resp.body?.bytes()?.size?.toLong() ?: 0L
                        val secs = ((SystemClock.elapsedRealtime() - t0).coerceAtLeast(1L)) / 1000.0
                        if (bytes > 0L) kotlin.math.round((bytes * 8.0 / secs / 1_000_000.0) * 10.0) / 10.0 else null
                    }
            }.getOrNull()

            return@withContext ServerInspectResult(
                serverKey = key,
                tcpMs = tcpMs,
                ttfbMs = ttfbMs,
                downloadMbps = downloadMbps,
                exitIp = exitIp,
                exitCountry = exitCountry,
                viaActiveTunnel = true,
                error = error
            )
        }

        if (!isAnyVpnActive) {
            val diagConfig: String? = runCatching {
                XrayManager.diagnosticConfig(server, null, emptyList())
            }.getOrNull()
            if (!diagConfig.isNullOrBlank()) {
                val rawTtfb = runCatching {
                    NimboNodePing.measure(context, diagConfig, "https://www.cloudflare.com/cdn-cgi/trace", 5000)
                }.getOrDefault(-1)
                val ttfb = rawTtfb.takeIf { it >= 0 }?.toLong()
                return@withContext ServerInspectResult(
                    serverKey = key,
                    tcpMs = tcpMs,
                    ttfbMs = ttfb,
                    downloadMbps = null,
                    exitIp = null,
                    exitCountry = null,
                    viaActiveTunnel = false,
                    error = "Подключитесь к серверу для замера скорости скачивания и выходного IP"
                )
            }
        }

        ServerInspectResult(
            serverKey = key,
            tcpMs = tcpMs,
            ttfbMs = server.ping?.takeIf { it >= 0 }?.toLong(),
            downloadMbps = null,
            exitIp = null,
            exitCountry = null,
            viaActiveTunnel = false,
            error = "Подключитесь к этому серверу для полного теста скорости и IP"
        )
    }
}
