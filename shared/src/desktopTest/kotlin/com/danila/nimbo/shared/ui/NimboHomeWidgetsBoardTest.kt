package com.danila.nimbo.shared.ui

import androidx.compose.runtime.mutableStateOf
import androidx.compose.ui.ImageComposeScene
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.semantics.getAllSemanticsNodes
import androidx.compose.ui.semantics.getOrNull
import androidx.compose.ui.use
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

class NimboHomeWidgetsBoardTest {
    @Test fun widgetSlotAndSizeCodecRoundTripsStacks() {
        val slots = listOf("subscriptions", "timer+network+speed", "memory")
        val encoded = encodeSharedHomeWidgets(slots)
        assertEquals(slots, decodeSharedHomeWidgets(encoded))
        assertEquals(listOf(listOf("subscriptions"), listOf("timer", "network", "speed"), listOf("memory")),
            parseSharedHomeWidgetSlots(slots))

        val sizes = mapOf("timer" to "4x2", "subscriptions" to "4x2", "network" to "2x1")
        assertEquals(sizes, decodeSharedHomeWidgetSizes(encodeSharedHomeWidgetSizes(sizes)))
        assertEquals(4 to 2, parseSharedWidgetCells(sizes, "timer"))
        assertEquals(2 to 1, parseSharedWidgetCells(emptyMap(), "network"))
    }

    @Test fun homeBoardSupportsEditAndResetActions() {
        val calls = mutableListOf<Pair<String, String>>()
        val state = mutableStateOf(NimboUiState(vpnState = "connected", connectionDuration = "00:12:34"))
        ImageComposeScene(390, 1200) {
            NimboAppShell(
                NimboScreen.HOME,
                state.value,
                NimboUiActions(onSetAppearance = { k, v -> calls += k to v }),
                showBottomBar = false
            )
        }.use { scene ->
            var frameTime = 0L
            fun settle() { repeat(3) { scene.render(frameTime).close(); frameTime += 1_000_000_000L } }
            fun nodes() = scene.semanticsOwners.flatMap { it.getAllSemanticsNodes(mergingEnabled = true) }
            fun texts() = nodes().flatMap { it.config.getOrNull(SemanticsProperties.Text).orEmpty() }.map { it.text }
            fun clickText(label: String) {
                val node = nodes().first {
                    label in it.config.getOrNull(SemanticsProperties.Text).orEmpty().map { t -> t.text } &&
                        it.config.getOrNull(SemanticsActions.OnClick)?.action != null
                }
                assertTrue(node.config[SemanticsActions.OnClick].action!!.invoke())
                settle()
            }

            settle()
            assertTrue("00:12:34" in texts())
            assertTrue("Настроить" in texts())
            clickText("Настроить")
            assertTrue("Сброс" in texts())
            assertTrue("Готово" in texts())
            clickText("Сброс")
            assertTrue(("resetHomeWidgets" to "true") in calls)
            clickText("Готово")
            assertTrue("Настроить" in texts())
        }
    }

    @Test fun settingsWidgetsPageAppliesPresetsMapGlobeAndReset() {
        val calls = mutableListOf<Pair<String, String>>()
        val state = mutableStateOf(NimboUiState(homeLayout = "button", homeMapGlobe = false))
        ImageComposeScene(390, 1600) {
            NimboAppShell(
                NimboScreen.SETTINGS,
                state.value,
                NimboUiActions(onSetAppearance = { k, v ->
                    calls += k to v
                    when (k) {
                        "homeLayout" -> state.value = state.value.copy(homeLayout = v)
                        "homeMapGlobe" -> state.value = state.value.copy(homeMapGlobe = v == "true")
                        "homeWidgets" -> state.value = state.value.copy(homeWidgets = decodeSharedHomeWidgets(v))
                    }
                }),
                showBottomBar = false
            )
        }.use { scene ->
            var frameTime = 0L
            fun settle() { repeat(3) { scene.render(frameTime).close(); frameTime += 1_000_000_000L } }
            fun nodes() = scene.semanticsOwners.flatMap { it.getAllSemanticsNodes(mergingEnabled = true) }
            fun clickText(label: String) {
                val node = nodes().first {
                    label in it.config.getOrNull(SemanticsProperties.Text).orEmpty().map { t -> t.text } &&
                        it.config.getOrNull(SemanticsActions.OnClick)?.action != null
                }
                assertTrue(node.config[SemanticsActions.OnClick].action!!.invoke())
                settle()
            }

            settle()
            clickText("Виджеты")
            clickText("Карта и 3D-шар")
            assertTrue(("homeLayout" to "map") in calls)
            clickText("Открывать в режиме 3D-шара")
            assertTrue(("homeMapGlobe" to "true") in calls)
            clickText("Умная стопка")
            assertTrue(("homeWidgets" to "subscriptions|timer+network+speed") in calls)
            clickText("Сбросить расположение виджетов")
            assertTrue(("resetHomeWidgets" to "true") in calls)
            clickText("‹ Настройки")
        }
    }
}
