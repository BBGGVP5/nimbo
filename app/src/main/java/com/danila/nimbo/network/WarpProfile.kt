package com.danila.nimbo.network

import com.google.gson.JsonObject
import com.google.gson.JsonParser
import com.google.gson.Gson
import okhttp3.MediaType.Companion.toMediaType
import okhttp3.OkHttpClient
import okhttp3.Request
import okhttp3.RequestBody.Companion.toRequestBody
import org.bouncycastle.asn1.sec.ECPrivateKey
import org.bouncycastle.asn1.sec.SECObjectIdentifiers
import org.bouncycastle.crypto.params.X25519PrivateKeyParameters
import java.security.KeyFactory
import java.security.KeyPairGenerator
import java.security.SecureRandom
import java.security.interfaces.ECPublicKey
import java.security.spec.ECGenParameterSpec
import java.security.spec.X509EncodedKeySpec
import java.time.Instant
import java.util.Base64
import java.util.UUID
import java.util.concurrent.TimeUnit

/** Creates a local Mihomo document. Never persist the Cloudflare registration token. */
internal object WarpProfile {
    const val TERMS = "https://www.cloudflare.com/application/terms/"
    private const val REG = "https://api.cloudflareclient.com/v0a4471/reg"
    private val gson = Gson()
    private val http by lazy {
        OkHttpClient.Builder().callTimeout(18, TimeUnit.SECONDS).retryOnConnectionFailure(false)
            .followRedirects(false).followSslRedirects(false).build()
    }
    class Rejected(val status: Int) : Exception()
    enum class Transport(val label: String, val ports: List<Int>) {
        AWG("AmneziaWG", listOf(2408, 500, 4500)), MASQUE("MASQUE", listOf(443, 500));
        val title get() = "WARP · $label"
    }

    private fun send(request: Request.Builder): JsonObject {
        val req = request.header("User-Agent", "Nimbo").header("CF-Client-Version", "a-6.35-4471").build()
        return http.newCall(req).execute().use {
            if (!it.isSuccessful) throw Rejected(it.code)
            val source = requireNotNull(it.body).source()
            require(!source.request(131073))
            JsonParser.parseString(source.readUtf8()).asJsonObject
        }
    }

    private fun body(values: Map<String, String>) =
        gson.toJson(values).toRequestBody("application/json; charset=utf-8".toMediaType())
    private fun encode(data: ByteArray) = Base64.getEncoder().encodeToString(data)

    fun create(transport: Transport, accepted: Boolean): String {
        require(accepted)
        val wg = X25519PrivateKeyParameters(SecureRandom())
        val account = send(Request.Builder().url(REG).post(body(mapOf(
            "key" to encode(wg.generatePublicKey().encoded), "key_type" to "curve25519",
            "tunnel_type" to "wireguard", "locale" to "en_US", "model" to "Android",
            "serial_number" to UUID.randomUUID().toString().replace("-", "").take(16),
            "tos" to Instant.now().toString(), "os_version" to "", "install_id" to "", "fcm_token" to ""
        ))))
        if (transport == Transport.AWG) return build(transport, account, encode(wg.encoded))
        val id = UUID.fromString(account.get("id").asString)
        val token = account.get("token").asString.also { require(it.isNotBlank()) }
        val pair = KeyPairGenerator.getInstance("EC").apply { initialize(ECGenParameterSpec("secp256r1")) }.generateKeyPair()
        val key = ECPrivateKey(256, (pair.private as java.security.interfaces.ECPrivateKey).s, SECObjectIdentifiers.secp256r1)
        val enrolled = send(Request.Builder().url("$REG/$id").header("Authorization", "Bearer $token")
            .patch(body(mapOf("key" to encode(pair.public.encoded), "key_type" to "secp256r1", "tunnel_type" to "masque"))))
        return build(transport, enrolled, encode(key.encoded))
    }

    private fun ipv4(value: String): String {
        val parts = value.split('.')
        require(parts.size == 4 && parts.all { it.toIntOrNull() in 0..255 && it.toInt().toString() == it })
        return value
    }

    fun build(transport: Transport, response: JsonObject, key: String): String {
        val config = response.getAsJsonObject("config")
        val peer = config.getAsJsonArray("peers")[0].asJsonObject
        val ip = ipv4(config.getAsJsonObject("interface").getAsJsonObject("addresses").get("v4").asString)
        val server = ipv4(peer.getAsJsonObject("endpoint").get("v4").asString.substringBefore(':'))
        val (a, b) = server.split('.').map { it.toInt() }
        require(a !in listOf(0,10,127) && a < 224 && !(a == 172 && b in 16..31) &&
            !(a == 192 && b == 168) && !(a == 169 && b == 254))
        val public = peer.get("public_key").asString.replace("-----BEGIN PUBLIC KEY-----", "")
            .replace("-----END PUBLIC KEY-----", "").filterNot { it.isWhitespace() }
        val bytes = Base64.getDecoder().decode(public)
        val options = mutableMapOf<String, Any>("server" to server, "ip" to ip, "private-key" to key,
            "public-key" to public, "udp" to true, "mtu" to 1280)
        if (transport == Transport.AWG) {
            require(bytes.size == 32)
            val reserved = Base64.getDecoder().decode(config.get("client_id").asString)
            require(reserved.size == 3)
            options["type"] = "wireguard"
            options["reserved"] = reserved.map { it.toInt() and 255 }
            options["amnezia-wg-option"] = mapOf("jc" to 3, "jmin" to 40, "jmax" to 70)
        } else {
            val pub = KeyFactory.getInstance("EC").generatePublic(X509EncodedKeySpec(bytes)) as ECPublicKey
            require(pub.params.order.bitLength() == 256)
            options["type"] = "masque"
        }
        val nodes = transport.ports.map { options + mapOf("name" to (transport.label + " · UDP " + it), "port" to it) }
        return gson.toJson(mapOf("dns" to mapOf("enable" to true, "nameserver" to listOf("https://1.1.1.1/dns-query#WARP")),
            "proxies" to nodes, "rules" to listOf("MATCH,WARP"),
            "proxy-groups" to listOf(mapOf("name" to "WARP", "type" to "select", "proxies" to nodes.map { it["name"] }))))
    }
}
