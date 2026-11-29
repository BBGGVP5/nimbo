package com.danila.nimbo.shared.news

import kotlinx.serialization.json.Json
import java.io.File
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNotNull
import kotlin.test.assertTrue

/**
 * Cross-language parity: the Kotlin parser must produce exactly the same items
 * as the TypeScript mirror for `news/fixtures/releases-sample.json`.
 */
class ProjectNewsFixtureTest {
    private val newsDir = File("../news")
    private val json = Json { ignoreUnknownKeys = true }

    @Test
    fun kotlinParserMatchesTheCheckedInExpectedFixture() {
        val sample = File(newsDir, "fixtures/releases-sample.json").readText()
        val expected = json.decodeFromString(
            ListSerializer,
            File(newsDir, "fixtures/releases-expected.json").readText()
        )

        val parsed = ProjectNews.parseReleasesOrNull(sample)

        assertNotNull(parsed)
        assertEquals(expected, parsed)
        assertEquals(10, parsed.size, "only the ten newest releases survive")
        assertEquals(
            listOf("v1.4.0-beta.1", "v1.3.0", "v1.3.0-beta.1", "v1.2.0", "v1.1.0"),
            parsed.take(5).map { it.tag }
        )
        assertTrue(parsed.none { it.tag == "android-deps" || it.tag == "v1.2.9" || it.tag == "v1.2.1" })
    }

    @Test
    fun bundledFallbackParsesToAtLeastFiveReleases() {
        val fallback = File(newsDir, "news-fallback.json").readText()

        val parsed = ProjectNews.parseReleasesOrNull(fallback)

        assertNotNull(parsed)
        assertTrue(parsed.size >= 5, "fallback has ${parsed.size} releases")
        assertEquals("v1.3.0", parsed.first().tag)
        assertTrue(parsed.all { ProjectNews.isReleaseUrlAllowed(it.url) })
        assertTrue(parsed.all { it.summary.length <= ProjectNews.SUMMARY_LIMIT + 1 })
    }

    private companion object {
        val ListSerializer = kotlinx.serialization.builtins.ListSerializer(ProjectNewsItem.serializer())
    }
}
