package com.danila.nimbo.shared.subscription

import java.io.File
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue
import kotlin.time.Duration
import kotlin.time.measureTime

/**
 * Mirrors `crates/subscription/examples/bench_parse.rs` on the shared Kotlin parser so
 * `tools/perf/bench-subscription-parse.ps1` can compare both implementations on one fixture.
 */
class SubscriptionParseBenchmarkTest {
    @Test
    fun parsesFiftyNodePayloadWithinBudget() {
        val root = repoRoot()
        val fixture = File(root, "tools/perf/fixtures/subscription-50.links")
        assertTrue(fixture.isFile, "Missing benchmark fixture: ${fixture.absolutePath}")
        val links = fixture.readText()
        val expected = links.lines().count { it.isNotBlank() }
        val payload = SubscriptionPayloadParser.encodeBase64ForTest(links, urlSafe = false)

        val parsed = SubscriptionPayloadParser.parse(payload, "https://perf.nimbo.invalid/sub")
        assertEquals(expected, parsed.servers.size, "parser dropped nodes")

        repeat(WARMUP) {
            val warm = SubscriptionPayloadParser.parse(payload, "https://perf.nimbo.invalid/sub")
            assertEquals(expected, warm.servers.size)
        }

        val samples = ArrayList<Duration>(ITERATIONS)
        repeat(ITERATIONS) {
            var count = 0
            samples += measureTime {
                count = SubscriptionPayloadParser.parse(payload, "https://perf.nimbo.invalid/sub").servers.size
            }
            assertEquals(expected, count)
        }
        val sorted = samples.sorted()
        val p50 = sorted[((sorted.size - 1) * 0.50).toInt()]
        val p95 = sorted[((sorted.size - 1) * 0.95).toInt()]
        val mean = sorted.reduce(Duration::plus) / sorted.size

        val output = File(root, "shared/build/perf/subscription-parse.json")
        output.parentFile.mkdirs()
        output.writeText(
            """
            {"bench":"shared-kotlin","fixture":"tools/perf/fixtures/subscription-50.links","nodes":$expected,"payloadBytes":${payload.length},"iterations":$ITERATIONS,"p50Ms":${p50.inWholeMicroseconds / 1000.0},"p95Ms":${p95.inWholeMicroseconds / 1000.0},"meanMs":${mean.inWholeMicroseconds / 1000.0}}
            """.trimIndent()
        )

        println("shared parser: p50=${p50.inWholeMicroseconds / 1000.0}ms p95=${p95.inWholeMicroseconds / 1000.0}ms")
        assertTrue(p95.inWholeMilliseconds < 250, "50-node parse p95 regressed to $p95")
    }

    private fun repoRoot(): File {
        var candidate: File? = File(System.getProperty("user.dir")).absoluteFile
        while (candidate != null) {
            if (File(candidate, "tools/perf/fixtures/subscription-50.links").isFile) return candidate
            candidate = candidate.parentFile
        }
        error("Cannot locate tools/perf/fixtures from ${System.getProperty("user.dir")}")
    }

    private companion object {
        const val ITERATIONS = 100
        // The JVM needs a long warm profile before C2 stops recompiling the
        // parser; with 20–200 warm parses the same code measured 1.5–3.2 ms.
        const val WARMUP = 500
    }
}
