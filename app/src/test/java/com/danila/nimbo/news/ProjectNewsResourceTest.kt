package com.danila.nimbo.news

import com.danila.nimbo.shared.news.ProjectNews
import com.danila.nimbo.shared.news.ProjectNewsCache
import com.danila.nimbo.shared.news.ProjectNewsOrigin
import com.danila.nimbo.shared.news.ProjectNewsRepository
import com.danila.nimbo.shared.news.InMemoryProjectNewsCacheStore
import kotlinx.coroutines.runBlocking
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File

/**
 * Компиляция ресурсов и общий репозиторий на JVM: проверяем, что Android
 * действительно везёт свежий `news_fallback.json` и умеет отдать его без сети.
 */
class ProjectNewsResourceTest {
    @Test
    fun androidRawFallbackMatchesCanonicalFile() {
        val raw = File("src/main/res/raw/news_fallback.json").readText()
        val canonical = File("../news/news-fallback.json").readText()

        assertEquals(canonical, raw)
        val parsed = ProjectNews.parseReleasesOrNull(raw)
        assertNotNull(parsed)
        requireNotNull(parsed)
        assertTrue(parsed.size >= 5)
        assertTrue(parsed.all { ProjectNews.isReleaseUrlAllowed(it.url) })
    }

    @Test
    fun offlineWithoutCacheServesTheAndroidBundledFallback() = runBlocking {
        val fallback = File("src/main/res/raw/news_fallback.json").readText()
        val repository = ProjectNewsRepository(
            gateway = object : com.danila.nimbo.shared.news.ProjectNewsFetchGateway {
                override suspend fun fetchReleasesJson(): String? = null
            },
            cacheStore = InMemoryProjectNewsCacheStore(),
            fallbackJson = fallback
        )

        val snapshot = repository.load(1L)

        assertEquals(ProjectNewsOrigin.FALLBACK, snapshot.origin)
        assertTrue(snapshot.items.size >= 5)
    }

    @Test
    fun aboutScreenMountsTheNewsSectionAboveTheDescription() {
        val about = File("src/main/java/com/danila/nimbo/ui/screens/AboutScreen.kt").readText()

        assertTrue(about.contains("ProjectNewsSection(client = projectNewsClient)"))
        assertTrue(about.indexOf("ProjectNewsSection(") < about.indexOf("// Описание"))
        assertTrue(about.contains("ProjectNewsClient(application)"))
    }

    @Test
    fun everyNewsLabelIsLocalizedInStringsXml() {
        val strings = File("src/main/res/values/strings.xml").readText()
        for (key in listOf(
            "project_news_title", "project_news_loading", "project_news_empty",
            "project_news_error", "project_news_retry", "project_news_prerelease",
            "project_news_offline", "project_news_open_hint"
        )) {
            assertTrue("missing $key", strings.contains("name=\"$key\""))
        }
    }

    @Test
    fun newsClientUsesTheSharedParserAndAllowlist() {
        val source = File("src/main/java/com/danila/nimbo/network/ProjectNewsClient.kt").readText()

        assertTrue(source.contains("ProjectNewsRepository("))
        assertTrue(source.contains("R.raw.news_fallback"))
        assertTrue(source.contains("Accept\", \"application/vnd.github+json"))
        assertTrue(source.contains("User-Agent"))
        assertTrue(!source.contains("token", ignoreCase = true))
    }

    @Test
    fun cacheRoundTripIsSharedWithEveryPlatform() {
        val fallback = File("../news/news-fallback.json").readText()
        val items = ProjectNews.parseReleases(fallback)
        val encoded = ProjectNews.encodeCache(ProjectNewsCache(42L, items))
        val decoded = ProjectNews.decodeCache(encoded)

        assertNotNull(decoded)
        requireNotNull(decoded)
        assertEquals(42L, decoded.fetchedAtEpochMillis)
        assertEquals(items.map { it.tag }, decoded.items.map { it.tag })
    }
}
