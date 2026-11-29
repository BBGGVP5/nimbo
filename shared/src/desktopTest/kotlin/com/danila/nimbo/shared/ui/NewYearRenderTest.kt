package com.danila.nimbo.shared.ui

import androidx.compose.ui.ImageComposeScene
import androidx.compose.ui.use
import java.io.File
import kotlin.test.Test
import kotlin.test.assertTrue

/**
 * Renders the shared Compose shell exactly as iOS hosts it, so the seasonal
 * evidence does not depend on a macOS simulator. The PNG is copied to
 * `artifacts/new-year-ios.png` by the Phase 5 evidence script.
 */
class NewYearRenderTest {
    @Test fun renderPhoneHomeWithNewYearPack() {
        val output = File("build/reports/new-year").apply { mkdirs() }
        val state = NimboUiState(
            appearance = NimboAppearance(themeMode = "dark", seasonalTheme = NimboSeasonalTheme.NEW_YEAR),
            backgroundMotion = false,
            appVersion = "1.4.0 beta 1",
            activeProfileName = "Личная подписка",
            activeServerName = "Нидерланды · основной",
            serverCount = 2,
            profileCount = 1,
            servers = listOf(
                NimboServerUi("1", "Нидерланды · основной", "vless", "xhttp", "reality", true, 42),
                NimboServerUi("2", "Германия · резервный", "vless", "grpc", "tls", false, 58)
            )
        )
        ImageComposeScene(390, 844) {
            NimboAppShell(NimboScreen.HOME, state, NimboUiActions())
        }.use { scene ->
            scene.render(0).close()
            scene.render(1_000_000_000L).use { image ->
                val bytes = image.encodeToData()!!.use { it.bytes }
                assertTrue(bytes.size > 5_000)
                File(output, "new-year-home-phone.png").writeBytes(bytes)
            }
        }
    }
}
