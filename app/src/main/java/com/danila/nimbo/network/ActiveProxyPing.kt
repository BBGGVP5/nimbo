package com.danila.nimbo.network

import com.danila.nimbo.vpn.HealthProxySession
import com.danila.nimbo.vpn.LocalProxyConfig
import kotlinx.coroutines.suspendCancellableCoroutine
import okhttp3.Call
import okhttp3.Callback
import okhttp3.Credentials
import okhttp3.HttpUrl.Companion.toHttpUrlOrNull
import okhttp3.OkHttpClient
import okhttp3.Request
import okhttp3.Response
import java.io.IOException
import java.net.InetSocketAddress
import java.net.Proxy
import java.util.concurrent.TimeUnit
import kotlin.coroutines.resume

/** No system proxy selector, connection reuse, redirects, cache, or direct retry. */
internal object ActiveProxyPing {
    /** Authenticated local-only metrics channel, bounded independently of target response bodies. */
    suspend fun readinessSnapshot(port: Int, session: HealthProxySession, timeoutMs: Int): String? {
        val client = OkHttpClient.Builder()
            .proxy(Proxy(Proxy.Type.HTTP, InetSocketAddress(LocalProxyConfig.HOST, port)))
            .callTimeout(timeoutMs.toLong(), TimeUnit.MILLISECONDS)
            .followRedirects(false).followSslRedirects(false).retryOnConnectionFailure(false).build()
        try {
            return suspendCancellableCoroutine { continuation ->
                val request = Request.Builder().url("http://nimbo-readiness.invalid/debug/vars")
                    .header("Proxy-Authorization", Credentials.basic(session.username, session.password)).build()
                val call = client.newCall(request)
                continuation.invokeOnCancellation { call.cancel() }
                call.enqueue(object : Callback {
                    override fun onFailure(call: Call, e: IOException) {
                        if (continuation.isActive) continuation.resume(null)
                    }
                    override fun onResponse(call: Call, response: Response) {
                        val snapshot = runCatching {
                            response.use {
                                if (it.code != 200) return@use null
                                val body = it.body ?: return@use null
                                if (body.contentLength() > NimboPingReadiness.MAX_BODY_BYTES) return@use null
                                body.byteStream().use { input ->
                                    val output = java.io.ByteArrayOutputStream()
                                    val buffer = ByteArray(8192)
                                    while (true) {
                                        val count = input.read(buffer)
                                        if (count < 0) break
                                        if (output.size() + count > NimboPingReadiness.MAX_BODY_BYTES) return@use null
                                        output.write(buffer, 0, count)
                                    }
                                    output.toString(Charsets.UTF_8.name())
                                }
                            }
                        }.getOrNull()
                        if (continuation.isActive) continuation.resume(snapshot)
                    }
                })
            }
        } finally {
            client.dispatcher.cancelAll(); client.connectionPool.evictAll(); client.dispatcher.executorService.shutdown()
        }
    }

    fun validUrl(value: String): Boolean {
        val trimmed = value.trim()
        if (!(trimmed.startsWith("https://", true) || trimmed.startsWith("http://", true)) ||
            trimmed.any { it.isISOControl() }) return false
        return trimmed.toHttpUrlOrNull()?.let {
            it.username.isEmpty() && it.password.isEmpty() && it.fragment == null &&
                !value.contains('{') && !value.contains('}')
        } == true
    }

    const val SPEED_URL = "https://speed.cloudflare.com/__down?bytes=2000000"
    internal fun downloadMbps(input: java.io.InputStream, start: Long, current: () -> Boolean): Double? {
        val buffer = ByteArray(16_384)
        var remaining = 2_000_000
        while (remaining > 0) {
            if (!current()) return null
            val n = input.read(buffer, 0, minOf(buffer.size, remaining))
            if (n <= 0) return null
            remaining -= n
        }
        val seconds = (System.nanoTime() - start).coerceAtLeast(1_000_000L) / 1e9
        return kotlin.math.round(160.0 / seconds) / 10.0
    }

    suspend fun measure(
        url: String,
        timeoutMs: Int,
        session: HealthProxySession,
        isCurrent: () -> Boolean,
        method: String = "GET",
        proxyPort: Int = LocalProxyConfig.PORT,
        onDownload: ((Double) -> Unit)? = null,
        acceptsStatus: (Int) -> Boolean = { it in 200..299 }
    ): Int {
        if (!isCurrent() || !validUrl(url)) return -1
        val authorization = Credentials.basic(session.username, session.password)
        val client = OkHttpClient.Builder()
            .proxy(Proxy(Proxy.Type.HTTP, InetSocketAddress(LocalProxyConfig.HOST, proxyPort)))
            .proxyAuthenticator { _, response ->
                if (!isCurrent() || response.request.header("Proxy-Authorization") != null) null
                else response.request.newBuilder().header("Proxy-Authorization", authorization).build()
            }
            .callTimeout(timeoutMs.coerceIn(250, 10_000).toLong(), TimeUnit.MILLISECONDS)
            .followRedirects(false)
            .followSslRedirects(false)
            .retryOnConnectionFailure(false)
            .build()
        try {
            return suspendCancellableCoroutine { continuation ->
                val request = Request.Builder().url(url.trim()).method(method, null)
                    .header("User-Agent", "Nimbo Ping/Android")
                    .header("Cache-Control", "no-cache, no-store")
                    .apply {
                        if (onDownload != null) header("Accept-Encoding", "identity")
                        // HTTPS authenticates CONNECT only; never send proxy credentials to the origin.
                        if (url.trim().startsWith("http://", ignoreCase = true)) {
                            header("Proxy-Authorization", authorization)
                        }
                    }.build()
                val call = client.newCall(request)
                continuation.invokeOnCancellation { call.cancel() }
                if (!isCurrent()) {
                    continuation.resume(-1)
                    return@suspendCancellableCoroutine
                }
                val started = System.nanoTime()
                call.enqueue(object : Callback {
                    override fun onFailure(call: Call, e: IOException) {
                        if (continuation.isActive) continuation.resume(-1)
                    }

                    override fun onResponse(call: Call, response: Response) {
                        val result = response.use {
                            if (isCurrent() && acceptsStatus(it.code)) {
                                val latency = TimeUnit.NANOSECONDS.toMillis(System.nanoTime() - started)
                                    .coerceIn(0, Int.MAX_VALUE.toLong()).toInt()
                                if (onDownload != null && url == SPEED_URL && it.code == 200) {
                                    val body = it.body
                                    if (body.contentLength() == -1L || body.contentLength() == 2_000_000L) {
                                        runCatching { downloadMbps(body.byteStream(), started, isCurrent) }.getOrNull()?.let(onDownload)
                                    }
                                }
                                latency
                            } else -1
                        }
                        if (continuation.isActive) continuation.resume(result)
                    }
                })
            }
        } finally {
            client.dispatcher.cancelAll()
            client.connectionPool.evictAll()
            client.dispatcher.executorService.shutdown()
        }
    }
}
