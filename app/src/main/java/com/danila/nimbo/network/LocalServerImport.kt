package com.danila.nimbo.network

import com.danila.nimbo.ui.screens.SubscriptionProfile
import java.util.UUID

/** A list of share links is a local profile. Its identifier must not contain credentials. */
internal object LocalServerImport {
    private const val PREFIX = "local-servers://"
    fun isLocal(url: String) = url.startsWith(PREFIX)

    fun parse(text: String, title: String): SubscriptionProfile {
        val id = PREFIX + UUID.randomUUID()
        val servers = text.lineSequence().map { it.trim() }
            .filter { it.isNotBlank() && !it.startsWith('#') }
            .distinct().map { link ->
                require("://" in link)
                val server = LinkParser.parse(link)
                require(server.host.isNotBlank() && server.port in 1..65535)
                if (server.protocol.equals("vless", true)) require(server.uuid.isNotBlank())
                server.copy(profileUrl = id)
            }.toList()
        require(servers.isNotEmpty())
        return SubscriptionProfile(
            url = id, name = servers.singleOrNull()?.name ?: title,
            servers = servers, configType = "local-servers"
        )
    }
}
