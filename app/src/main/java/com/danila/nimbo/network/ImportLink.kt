package com.danila.nimbo.network

import okhttp3.HttpUrl.Companion.toHttpUrlOrNull
import java.net.URLDecoder

/** No remote resolver. Leave plain URLs (including signed query strings) byte-for-byte intact. */
internal object ImportLink {
    class Invalid(val encrypted: Boolean) : IllegalArgumentException()
    private val allowed = setOf("vless","vmess","ss","trojan","hy2","hysteria2","wg","wireguard",
        "awg","amneziawg","tt","naive","naive+https","naive+quic")
    fun unwrap(raw: String): String {
        val text = raw.trim()
        if (text.substringBefore("://").lowercase() !in setOf("happ", "incy", "v2raytun")) return raw
        val rest = text.substringAfter("://")
        if (rest.startsWith("crypt", true)) throw Invalid(true)
        val prefix = listOf("add/", "import/", "add?url=", "import?url=")
            .firstOrNull { rest.startsWith(it, true) } ?: throw Invalid(false)
        val inner = rest.drop(prefix.length)
        val value = if (Regex("^[a-zA-Z0-9+-]+://").containsMatchIn(inner)) inner
            else try { URLDecoder.decode(inner.replace("+", "%2B"), "UTF-8") }
            catch (_: IllegalArgumentException) { throw Invalid(false) }
        if (value.any { it.isISOControl() } || "://" !in value) throw Invalid(false)
        when (value.substringBefore("://").lowercase()) {
            "http", "https" -> {
                val url = value.toHttpUrlOrNull() ?: throw Invalid(false)
                if (url.username.isNotEmpty() || url.password.isNotEmpty()) throw Invalid(false)
            }
            !in allowed -> throw Invalid(false)
        }
        return value
    }
}
