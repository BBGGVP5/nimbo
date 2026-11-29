package com.danila.nimbo.shared.ui

import androidx.compose.ui.ImageComposeScene
import androidx.compose.ui.unit.Density
import androidx.compose.ui.use
import java.io.File
import kotlin.test.Test

/** Temporary: iPhone-sized (1170×2532 @3x) store screenshots of the shared iOS pages. Not committed. */
class StoreShotsTmpTest {
    @Test fun captureStoreShots() {
        val servers = listOf(
            NimboServerUi("demo-fi", "Финляндия", "vless", security = "reality", selected = true, ping = 48),
            NimboServerUi("demo-de", "Германия", "vless", security = "reality", ping = 61),
            NimboServerUi("demo-nl", "Нидерланды", "trojan", ping = 57),
            NimboServerUi("demo-se", "Швеция", "hysteria2", ping = 73),
            NimboServerUi("demo-pl", "Польша", "vless", security = "reality", ping = 66),
        )
        fun state(vpn: String) = NimboUiState(
            appearance = NimboAppearance(themeMode = "dark"), vpnState = vpn,
            profileCount = 1, serverCount = servers.size, activeProfileName = "Моя подписка",
            activeServerName = "Финляндия", activeServerId = "demo-fi", servers = servers,
            profileTrafficUsed = 12, profileTrafficTotal = 100, profileTrafficLabel = "12 / 100 ГБ",
            profileExpiryLabel = "Бессрочно", profileUpdatedLabel = "12:00",
            profileAnnounce = "🇫🇮 Финляндия · 🇩🇪 Германия · 🇳🇱 Нидерланды\nДоступные локации и обновления профиля.",
            pings = servers.associate { it.id to (it.ping ?: 0) },
            navIconMotion = false, showSpeedWidget = false, showMemoryWidget = false,
            pingOnLaunch = false, pingAfterRefresh = false
        )
        val output = File("build/reports/store-shots"); output.mkdirs()
        val shots = listOf(
            Triple(NimboScreen.HOME, "connected", "1-home"),
            Triple(NimboScreen.PROFILES, "idle", "2-profiles"),
            Triple(NimboScreen.STATS, "connected", "3-stats"),
            Triple(NimboScreen.SETTINGS, "idle", "4-settings"),
        )
        for ((screen, vpn, name) in shots) {
            ImageComposeScene(1170, 2532, density = Density(3f)) {
                NimboAppShell(screen, state(vpn), NimboUiActions(onOpenCoreSettings = {}), showBottomBar = true)
            }.use { scene ->
                repeat(6) { scene.render(it * 500_000_000L).close() }
                val bytes = scene.render(4_000_000_000L).use { frame -> frame.encodeToData()!!.use { it.bytes } }
                File(output, "$name.png").writeBytes(bytes)
            }
        }
    }
}
