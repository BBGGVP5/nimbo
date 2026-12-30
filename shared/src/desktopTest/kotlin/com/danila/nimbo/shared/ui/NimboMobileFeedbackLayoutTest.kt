package com.danila.nimbo.shared.ui

import androidx.compose.ui.ImageComposeScene
import androidx.compose.ui.input.pointer.PointerEventType
import androidx.compose.ui.input.pointer.PointerType
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.semantics.getAllSemanticsNodes
import androidx.compose.ui.semantics.getOrNull
import androidx.compose.ui.text.TextLayoutResult
import androidx.compose.ui.use
import java.io.File
import kotlin.math.abs
import kotlin.test.Test
import kotlin.test.assertTrue

/** Production Compose pages only; native SwiftUI navigation is checked on iOS separately. */
class NimboMobileFeedbackLayoutTest {
    @Test fun sectionBaselineAndSettingsStayAlignedAtPhoneWidths() {
        val output = File("build/reports/mobile-feedback").apply { mkdirs() }
        for (width in listOf(320, 390, 430)) for (theme in listOf("light", "dark")) {
            val state = NimboUiState(
                appearance = NimboAppearance(themeMode = theme, textScale = 1.25f),
                vpnState = "connected", profileCount = 1, serverCount = 2,
                activeProfileName = "Моя подписка", activeServerName = "Финляндия",
                activeServerId = "demo", nativeTopClearance = 59f, nativeBottomClearance = 134f,
                servers = listOf(NimboServerUi("demo", "Финляндия", "naive", selected = true)),
                profileAnnounce = "Строка 1\nСтрока 2\nСтрока 3\nСтрока 4\nСтрока 5", navIconMotion = false,
                showMemoryWidget = false, showSpeedWidget = false
            )
            for (page in listOf(NimboScreen.HOME, NimboScreen.SETTINGS)) {
                val opened = mutableListOf<String>()
                ImageComposeScene(width, 932) {
                    NimboAppShell(page, state, NimboUiActions(onOpenCoreSettings = {}, onOpenOnDemandSettings = {},
                        onOpenScreen = { opened.add(it) }), showBottomBar = false)
                }.use { scene ->
                    repeat(4) { scene.render(it * 1_000_000_000L).close() }
                    val nodes = scene.semanticsOwners.flatMap { it.getAllSemanticsNodes(mergingEnabled = false) }
                    if (page == NimboScreen.HOME) {
                        val header = nodes.single { it.config.getOrNull(SemanticsProperties.TestTag) == "subscription-header" }
                        scene.sendPointerEvent(PointerEventType.Press, header.boundsInRoot.center, type = PointerType.Touch)
                        scene.sendPointerEvent(PointerEventType.Release, header.boundsInRoot.center, type = PointerType.Touch)
                        repeat(2) { scene.render((5 + it) * 1_000_000_000L).close() }
                        val expandedNodes = scene.semanticsOwners.flatMap { it.getAllSemanticsNodes(mergingEnabled = false) }
                        val announcement = expandedNodes.single { n ->
                            n.config.getOrNull(SemanticsProperties.Text).orEmpty().any { it.text == state.profileAnnounce }
                        }
                        val announcementLayouts = mutableListOf<TextLayoutResult>()
                        assertTrue(announcement.config[SemanticsActions.GetTextLayoutResult].action!!.invoke(announcementLayouts))
                        val announcementLayout = announcementLayouts.single()
                        assertTrue(announcementLayout.lineCount == 5 && !announcementLayout.isLineEllipsized(4),
                            "Provider announcement truncated at $width/$theme")
                        val baselines = listOf("Мои подписки", "Все профили").map { label ->
                            val node = nodes.single { n -> n.config.getOrNull(SemanticsProperties.Text).orEmpty().any { it.text == label } }
                            val layouts = mutableListOf<TextLayoutResult>()
                            assertTrue(node.config[SemanticsActions.GetTextLayoutResult].action!!.invoke(layouts))
                            assertTrue(node.boundsInRoot.left >= 0 && node.boundsInRoot.right <= width)
                            val layout = layouts.single()
                            // Skia reports fractional advance overflow after rounding to integer pixels.
                            assertTrue(layout.lineCount == 1 && !layout.isLineEllipsized(0) &&
                                layout.getLineRight(0) <= layout.size.width + 1f &&
                                layout.getLineBottom(0) <= layout.size.height + 1f,
                                "$label clipped at $width/$theme: ${layout.size}")
                            node.boundsInRoot.top + layouts.single().firstBaseline
                        }
                        assertTrue(abs(baselines[0] - baselines[1]) <= 1f, "Section baselines differ: $baselines")
                        val profiles = scene.semanticsOwners.flatMap { it.getAllSemanticsNodes(mergingEnabled = true) }
                            .single { it.config.getOrNull(SemanticsProperties.Text).orEmpty().any { t -> t.text == "Все профили" } }
                        assertTrue(profiles.config[SemanticsProperties.Role] == Role.Button)
                        assertTrue(profiles.boundsInRoot.height >= 48f)
                        // The space above the visible capsule must be part of the tap target.
                        val tap = profiles.boundsInRoot.center.copy(y = profiles.boundsInRoot.top + 2f)
                        scene.sendPointerEvent(PointerEventType.Press, tap, type = PointerType.Touch)
                        scene.sendPointerEvent(PointerEventType.Release, tap, type = PointerType.Touch)
                        assertTrue(opened == listOf(NimboScreen.PROFILES.wireName), "Profile tap at $width/$theme: $opened")
                    } else {
                        val title = nodes.single { n -> n.config.getOrNull(SemanticsProperties.Text).orEmpty().any { it.text == "Настройки" } }
                        assertTrue(title.boundsInRoot.top >= 59f, "Controls must remain below the system status area")
                        val texts = nodes.flatMap { it.config.getOrNull(SemanticsProperties.Text).orEmpty() }.map { it.text }
                        assertTrue("Автоподключение" in texts)
                        assertTrue("Настройки" in texts)
                    }
                    val bytes = scene.render(4_000_000_000L).use { frame -> frame.encodeToData()!!.use { it.bytes } }
                    File(output, "$theme-$width-${page.wireName}.png").writeBytes(bytes)
                }
            }
        }
    }
}
