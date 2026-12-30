package com.danila.nimbo.shared.ui

import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.*
import androidx.compose.runtime.remember
import androidx.compose.ui.*
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.input.pointer.PointerEventType
import androidx.compose.ui.input.pointer.PointerType
import androidx.compose.ui.semantics.*
import androidx.compose.ui.unit.dp
import kotlin.test.*

class NimboFlowTest {
    @Test fun mobileGamingAndLibrary() {
        val output = System.getenv("NIMBO_FLOW_PREVIEW")?.let { java.io.File(it).apply { mkdirs() } }
        val servers = List(16) { i ->
            val city = listOf("Amsterdam", "Helsinki", "Frankfurt", "Warsaw")[i % 4]
            NimboServerUi(i.toString(), "$city · #${i / 4 + 1}", if (i%2 == 0) "vless" else "trojan",
                security = "tls", selected = i == 0)
        }
        val model = NimboUiState(servers = servers, serverCount = servers.size, profileCount = 1,
            activeProfileName = "Nimbo Premium", activeServerId = "0", activeServerName = servers.first().name,
            connectStyle = "compact", appearance = NimboAppearance(themeMode = "dark", interfaceStyle = "glass"))
        for ((screen, name) in listOf(NimboScreen.HOME to "MobileHome", NimboScreen.GAMING to "MobileGaming",
                NimboScreen.PROFILES to "MobileServers")) {
            ImageComposeScene(780, 1688, density = androidx.compose.ui.unit.Density(2f)) {
                NimboAppShell(screen, model, NimboUiActions(onGamingBaseline = {}))
            }.use { scene ->
                repeat(6) { frame ->
                    scene.render((frame + 1L) * 90_000_000L).use { image ->
                        if (output != null && frame == 5) image.encodeToData()!!.use { data ->
                            java.io.File(output, "$name.png").writeBytes(data.bytes)
                        }
                    }
                }
                if (screen == NimboScreen.PROFILES) scene.center("Страны")
                if (screen == NimboScreen.GAMING) scene.center("Gaming 2.0")
            }
        }
    }

    /** Optional frame capture from the same composables and input events as the app. */
    @Test fun previewMotion() {
        val output = System.getenv("NIMBO_FLOW_PREVIEW")?.let { java.io.File(it).apply { mkdirs() } } ?: return
        val servers = listOf("🇳🇱 Амстердам", "🇫🇮 Хельсинки", "🇵🇱 Варшава", "🇩🇪 Франкфурт",
            "🇬🇧 Лондон", "🇫🇷 Париж", "🇸🇪 Стокгольм", "🇯🇵 Токио", "🇺🇸 Нью-Йорк").mapIndexed { i, name ->
            NimboServerUi(i.toString(), name, if (i % 3 == 2) "hysteria2" else "vless",
                security = "tls", selected = i == 0, ping = listOf(14, 21, 25, 27, 38, 42, 44, 131, 147)[i])
        }
        val state = NimboUiState(servers = servers, serverCount = servers.size, profileCount = 1,
            activeProfileName = "Nimbo Premium", activeServerId = "0", activeServerName = servers.first().name,
            connectStyle = "compact", pingProtocol = "tcp")
        var count = 0
        for (motion in listOf("bounce", "cascade", "smooth")) {
            val model = state.copy(appearance = NimboAppearance(themeMode = "dark", interfaceStyle = "glass", glassMotion = motion))
            val visibility = mutableListOf<Boolean>()
            ImageComposeScene(390, 844) {
                NimboAppShell(NimboScreen.HOME, model, NimboUiActions(onFlowVisibility = { visibility += it }))
            }.use { scene ->
                fun tap(p: Offset) {
                    scene.sendPointerEvent(PointerEventType.Press, p, type = PointerType.Touch)
                    scene.sendPointerEvent(PointerEventType.Release, p, type = PointerType.Touch)
                }
                repeat(if (motion == "bounce") 258 else 68) { frame ->
                    when (frame) {
                        10 -> tap(scene.center("Добавить подписку"))
                        51, 213 -> tap(Offset(36f, 332f))
                        73 -> tap(scene.center("Амстердам"))
                        110, 150, 182 -> tap(scene.center("Высота списка"))
                    }
                    scene.render((frame + 1L) * 33_333_333L).use { image ->
                        image.encodeToData()!!.use { data ->
                            java.io.File(output, "%04d.png".format(count++)).writeBytes(data.bytes)
                        }
                    }
                }
                assertEquals(if (motion == "bounce") listOf(true, false, true, false) else listOf(true, false), visibility)
            }
        }
    }

    @Test fun glassOnlyChangesTheVisibleControlAndPreservesTouchTargets() {
        fun sample(style: String, reduce: Boolean = false, animate: Boolean = true): Pair<List<Byte>, List<Byte>> {
            val state = NimboFlowState()
            var clicks = 0
            return ImageComposeScene(52, 48) {
                NimboFlowHost(state, colors, style, "bounce", animate, reduceTransparency = reduce, onImport = {}) {
                    Box(Modifier.fillMaxSize()
                        .nimboLens(androidx.compose.foundation.shape.CircleShape, visualHeight = 32.dp)
                        .clickable(interactionSource = remember { MutableInteractionSource() }, indication = null) { clicks++ })
                }
            }.use { scene ->
                fun imageAt(t: Long) = scene.render(t * 1_000_000L).use { image ->
                    image.encodeToData()!!.use { it.bytes.toList() }
                }
                scene.settle(0)
                val idle = imageAt(1000)
                // Tap above the visible switch but within the original accessibility target.
                val point = Offset(26f, 4f)
                scene.sendPointerEvent(PointerEventType.Press, point, type = PointerType.Touch)
                scene.settle(1100)
                val pressed = imageAt(2150)
                scene.sendPointerEvent(PointerEventType.Release, point, type = PointerType.Touch)
                scene.settle(2200)
                assertEquals(1, clicks, style)
                return@use idle to pressed
            }
        }
        val original = sample("classic")
        assertEquals(original, sample("material"))
        assertEquals(original, sample("glass", reduce = true))
        val (idle, pressed) = sample("glass")
        assertNotEquals(original.first, idle)
        assertNotEquals(idle, pressed)
        assertEquals(idle to idle, sample("glass", animate = false))
        val accessible = NimboAppearance(interfaceStyle = "glass", reduceTransparency = true)
        assertEquals(nimboColors(NimboAppearance(), true), nimboColors(accessible, true))
    }

    @Test fun snapPositionsAndVelocity() {
        assertEquals(.22f, flowStop(.25f, .22f, 0f))
        assertEquals(.52f, flowStop(.46f, .22f, 0f))
        assertEquals(1f, flowStop(.32f, .22f, -840f))
        assertEquals(1f, flowStop(.88f, .22f, 0f))
        assertEquals(0f, flowStop(.16f, .22f, 1550f))
    }

    private val colors = FlowColors(Color(0xff202020), Color.White, Color(0xfff9cd69), Color.Gray)
    private fun ImageComposeScene.settle(t: Int) {
        repeat(10) { render((t + it * 100L) * 1_000_000L).close() }
    }
    private fun ImageComposeScene.center(label: String) = semanticsOwners.flatMap {
        it.getAllSemanticsNodes(mergingEnabled = false)
    }.first {
        label in it.config.getOrNull(SemanticsProperties.ContentDescription).orEmpty() ||
            it.config.getOrNull(SemanticsProperties.Text).orEmpty().any { text -> text.text == label }
    }.boundsInRoot.center

    @Test fun slideFromButtonChoosesExactlyOneAction() {
        for (preset in listOf("smooth", "bounce", "cascade", "off")) {
            val state = NimboFlowState()
            val imports = mutableListOf<Int>()
            ImageComposeScene(320, 620) {
                NimboFlowHost(state, colors, "glass", preset, true, onImport = { imports += it }) {
                    Box(Modifier.fillMaxSize().padding(12.dp)) {
                        NimboFlowAdd(Modifier.align(Alignment.TopEnd).size(48.dp)) { fail("unexpected fallback") }
                    }
                }
            }.use { scene ->
                scene.settle(0)
                val trigger = scene.center("Добавить подписку")
                scene.sendPointerEvent(PointerEventType.Press, trigger, type = PointerType.Touch)
                scene.settle(1000)
                assertTrue(state.visible, preset)
                val target = scene.center("Из файла")
                scene.sendPointerEvent(PointerEventType.Move, target, type = PointerType.Touch)
                scene.sendPointerEvent(PointerEventType.Release, target, type = PointerType.Touch)
                scene.settle(2000)
                assertEquals(listOf(2), imports, preset)
                assertFalse(state.visible, preset)
            }
        }
    }

    @Test fun dragSheetToFullHeightAndDismiss() {
        val state = NimboFlowState()
        state.showServers((0..20).map { FlowServer("Server $it", "TLS", "—", it == 0) }, { fail() }) { fail() }
        ImageComposeScene(360, 750) {
            NimboFlowHost(state, colors, "glass", "smooth", true, onImport = {}) { }
        }.use { scene ->
            fun drag(t: Long, endY: Float) {
                val start = scene.center("Высота списка")
                fun event(kind: PointerEventType, y: Float, step: Int) {
                    val time = t + 20L * step
                    scene.sendPointerEvent(kind, Offset(start.x, y), type = PointerType.Touch, timeMillis = time)
                    scene.render(time * 1_000_000L).close()
                }
                event(PointerEventType.Press, start.y, 0)
                for (i in 1..12) event(PointerEventType.Move, start.y + (endY - start.y) * i / 12, i)
                event(PointerEventType.Release, endY, 13)
            }
            scene.settle(0)
            val halfY = scene.center("Высота списка").y
            assertEquals(378f, halfY, 3f, "middle snap")
            drag(1000L, 36f)
            scene.settle(1300)
            assertEquals(18f, scene.center("Высота списка").y, 3f, "full height")
            drag(2300L, 738f)
            scene.settle(2600)
            assertFalse(state.visible)
        }
    }

    @Test fun sheetSelectsOriginalIndexEvenWhenSelectionIsSortedFirst() {
        val state = NimboFlowState()
        val picked = mutableListOf<Int>()
        state.showServers((0..4).map { FlowServer("Server $it", "TLS", "—", it == 3) }, { fail() }) { picked += it }
        ImageComposeScene(360, 750) {
            NimboFlowHost(state, colors, "glass", "smooth", true, onImport = {}) { }
        }.use { scene ->
            scene.settle(0)
            val item = scene.center("Server 0")
            assertTrue(scene.center("Server 3").y < item.y)
            scene.sendPointerEvent(PointerEventType.Press, item, type = PointerType.Touch)
            scene.sendPointerEvent(PointerEventType.Release, item, type = PointerType.Touch)
            scene.settle(1000)
            assertEquals(listOf(0), picked)
            assertFalse(state.visible)
        }
    }
}
