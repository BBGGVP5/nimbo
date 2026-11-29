package com.danila.nimbo.shared.news

import kotlinx.coroutines.runBlocking
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue

class ProjectNewsTest {
    private val release = """
        {
          "id": 101,
          "tag_name": "v1.3.0",
          "name": "Nimbo 1.3.0",
          "body": "## Что нового\n\n- **Mihomo** обновлён до `1.19.34`\n- Исправлен [импорт](https://example.com) подписки\n\nПолный список: https://github.com/BBGGVP5/nimbo/releases",
          "published_at": "2026-11-10T16:25:00Z",
          "html_url": "https://github.com/BBGGVP5/nimbo/releases/tag/v1.3.0",
          "draft": false,
          "prerelease": false
        }
    """.trimIndent()

    private fun releases(vararg items: String) = items.joinToString(prefix = "[", postfix = "]")

    @Test
    fun parsesNewestReleasesAndDropsDrafts() {
        val older = release
            .replace("\"id\": 101", "\"id\": 100")
            .replace("v1.3.0", "v1.2.0")
            .replace("2026-11-10T16:25:00Z", "2026-09-13T17:28:01Z")
        val draft = release.replace("\"draft\": false", "\"draft\": true")

        val parsed = ProjectNews.parseReleasesOrNull(releases(older, release, draft))

        assertNotNull(parsed)
        assertEquals(listOf("v1.3.0", "v1.2.0"), parsed.map { it.tag })
        assertEquals("1.3.0", parsed.first().version)
        assertFalse(parsed.first().prerelease)
    }

    @Test
    fun keepsOnlyTenNewestVersionReleases() {
        val items = (1..12).map { index ->
            release
                .replace("\"id\": 101", "\"id\": $index")
                .replace("v1.3.0", "v1.0.$index")
                .replace("2026-11-10T16:25:00Z", "2026-01-${(10 + index).toString().padStart(2, '0')}T00:00:00Z")
        }
        val service = release.replace("v1.3.0", "android-deps")

        val parsed = ProjectNews.parseReleasesOrNull(releases(*(items + service).toTypedArray()))

        assertNotNull(parsed)
        assertEquals(10, parsed.size)
        assertEquals("v1.0.12", parsed.first().tag)
        assertTrue(parsed.none { it.tag == "android-deps" })
    }

    @Test
    fun malformedAndNonArrayPayloadsAreInvalid() {
        assertNull(ProjectNews.parseReleasesOrNull("{"))
        assertNull(ProjectNews.parseReleasesOrNull("null"))
        assertNull(ProjectNews.parseReleasesOrNull("\"releases\""))
        assertFalse(ProjectNews.isReleasesPayload("{"))
    }

    @Test
    fun emptyArrayIsValidButEmpty() {
        assertEquals(emptyList(), ProjectNews.parseReleasesOrNull("[]"))
        assertTrue(ProjectNews.isReleasesPayload("[]"))
        assertTrue(ProjectNews.parseReleases("[]").isEmpty())
    }

    @Test
    fun stripsMarkdownAndHtmlFromSummary() {
        val summary = ProjectNews.summarize(
            "## Заголовок\n\n<p>Привет <b>мир</b></p>\n\n- **Mihomo** до `1.19.34`\n- [Ссылка](https://example.com)\n\n---\n\nFull Changelog: https://github.com/x"
        )

        assertEquals("Привет мир Mihomo до 1.19.34 Ссылка", summary)
    }

    @Test
    fun dropsTablesImagesAndGithubAlertsFromSummary() {
        val summary = ProjectNews.summarize(
            "| Платформа | Скачать |\n|:--|:--|\n| Android | APK |\n\n![Скриншот](https://example.com/a.png)\n\n> [!IMPORTANT]\n\nГотово"
        )

        assertEquals("Готово", summary)
    }

    @Test
    fun summaryIsCappedAndEndsWithEllipsis() {
        val summary = ProjectNews.summarize("слово ".repeat(100))

        assertTrue(summary.length <= ProjectNews.SUMMARY_LIMIT + 1, "length=${summary.length}")
        assertTrue(summary.endsWith("…"))
        assertFalse(summary.contains("  "))
        assertTrue(summary.startsWith("слово "))
    }

    @Test
    fun releaseUrlsMustPointAtTheNimboRepository() {
        assertTrue(ProjectNews.isReleaseUrlAllowed("https://github.com/BBGGVP5/nimbo/releases/tag/v1.3.0"))
        assertTrue(ProjectNews.isReleaseUrlAllowed("https://github.com/bbggvp5/nimbo"))
        assertFalse(ProjectNews.isReleaseUrlAllowed("https://evil.example/BBGGVP5/nimbo"))
        assertFalse(ProjectNews.isReleaseUrlAllowed("https://github.com/attacker/nimbo/releases/tag/v1.3.0"))
        assertFalse(ProjectNews.isReleaseUrlAllowed("javascript:alert(1)"))
    }

    @Test
    fun releasesWithForeignUrlsAreDropped() {
        val foreign = release.replace(
            "https://github.com/BBGGVP5/nimbo/releases/tag/v1.3.0",
            "https://github.com/attacker/nimbo/releases/tag/v1.3.0"
        )

        assertEquals(emptyList(), ProjectNews.parseReleasesOrNull(releases(foreign)))
    }

    @Test
    fun cacheRoundTripsAndRejectsCorruption() {
        val item = ProjectNews.parseReleases(releases(release)).single()
        val cache = ProjectNewsCache(fetchedAtEpochMillis = 1234L, items = listOf(item))

        val decoded = ProjectNews.decodeCache(ProjectNews.encodeCache(cache))

        assertEquals(cache, decoded)
        assertNull(ProjectNews.decodeCache("not json"))
        assertNull(ProjectNews.decodeCache("""{"fetchedAtEpochMillis": "x"}"""))
    }

    @Test
    fun cacheIsFreshForSixHours() {
        val cache = ProjectNewsCache(fetchedAtEpochMillis = 1_000L)
        val ttl = ProjectNews.CACHE_TTL_MILLIS

        assertTrue(ProjectNews.isFresh(cache, 1_000L + ttl))
        assertFalse(ProjectNews.isFresh(cache, 1_001L + ttl))
    }

    @Test
    fun repositoryPrefersNetworkAndWritesCache() = runBlocking {
        val gateway = FakeGateway(payload = releases(release))
        val store = InMemoryProjectNewsCacheStore()

        val snapshot = ProjectNewsRepository(gateway, store, fallbackJson = "[]").load(nowEpochMillis = 10_000L)

        assertEquals(ProjectNewsOrigin.NETWORK, snapshot.origin)
        assertEquals(1, snapshot.items.size)
        assertEquals(1, gateway.calls)
        assertEquals(1, ProjectNews.decodeCache(store.readCacheJson()!!)!!.items.size)
    }

    @Test
    fun freshCacheAvoidsTheNetwork() = runBlocking {
        val cached = ProjectNewsCache(5_000L, ProjectNews.parseReleases(releases(release)))
        val gateway = FakeGateway(error = IllegalStateException("offline"))
        val store = InMemoryProjectNewsCacheStore(ProjectNews.encodeCache(cached))

        val snapshot = ProjectNewsRepository(gateway, store, fallbackJson = "[]").load(nowEpochMillis = 6_000L)

        assertEquals(ProjectNewsOrigin.CACHE, snapshot.origin)
        assertEquals(0, gateway.calls)
    }

    @Test
    fun networkFailureServesStaleCache() = runBlocking {
        val cached = ProjectNewsCache(1L, ProjectNews.parseReleases(releases(release)))
        val gateway = FakeGateway(error = IllegalStateException("offline"))
        val store = InMemoryProjectNewsCacheStore(ProjectNews.encodeCache(cached))

        val snapshot = ProjectNewsRepository(gateway, store, fallbackJson = "[]").load(nowEpochMillis = 10_000_000_000L)

        assertEquals(ProjectNewsOrigin.CACHE, snapshot.origin)
        assertEquals(1, snapshot.items.size)
        assertEquals(1, gateway.calls)
    }

    @Test
    fun networkFailureWithoutCacheUsesBundledFallback() = runBlocking {
        val gateway = FakeGateway(error = IllegalStateException("offline"))
        val store = InMemoryProjectNewsCacheStore()

        val snapshot = ProjectNewsRepository(gateway, store, fallbackJson = releases(release)).load(nowEpochMillis = 1L)

        assertEquals(ProjectNewsOrigin.FALLBACK, snapshot.origin)
        assertEquals(1, snapshot.items.size)
    }

    @Test
    fun everythingEmptyIsAFailureForRetryUi() = runBlocking {
        val gateway = FakeGateway(error = IllegalStateException("offline"))
        val store = InMemoryProjectNewsCacheStore()

        val snapshot = ProjectNewsRepository(gateway, store, fallbackJson = "[]").load(nowEpochMillis = 1L)

        assertEquals(ProjectNewsOrigin.NONE, snapshot.origin)
        assertTrue(snapshot.failed)
        assertTrue(snapshot.isEmpty)
    }

    @Test
    fun validEmptyNetworkPayloadIsAnEmptyListNotAnError() = runBlocking {
        val gateway = FakeGateway(payload = "[]")
        val store = InMemoryProjectNewsCacheStore()

        val snapshot = ProjectNewsRepository(gateway, store, fallbackJson = releases(release)).load(nowEpochMillis = 1L)

        assertEquals(ProjectNewsOrigin.NETWORK, snapshot.origin)
        assertTrue(snapshot.items.isEmpty())
        assertFalse(snapshot.failed)
        assertTrue(snapshot.isEmpty)
    }

    @Test
    fun retryForcesRefreshEvenWithFreshCache() = runBlocking {
        val cached = ProjectNewsCache(5_000L, ProjectNews.parseReleases(releases(release)))
        val gateway = FakeGateway(payload = "[]")
        val store = InMemoryProjectNewsCacheStore(ProjectNews.encodeCache(cached))

        val snapshot = ProjectNewsRepository(gateway, store, fallbackJson = "[]").load(nowEpochMillis = 6_000L, forceRefresh = true)

        assertEquals(ProjectNewsOrigin.NETWORK, snapshot.origin)
        assertEquals(1, gateway.calls)
    }

    @Test
    fun brokenCacheJsonFallsThroughToFallback() = runBlocking {
        val gateway = FakeGateway(error = IllegalStateException("offline"))
        val store = InMemoryProjectNewsCacheStore("{broken")

        val snapshot = ProjectNewsRepository(gateway, store, fallbackJson = releases(release)).load(nowEpochMillis = 1L)

        assertEquals(ProjectNewsOrigin.FALLBACK, snapshot.origin)
    }

    private class FakeGateway(
        val payload: String? = null,
        val error: Throwable? = null
    ) : ProjectNewsFetchGateway {
        var calls = 0
        override suspend fun fetchReleasesJson(): String? {
            calls += 1
            error?.let { throw it }
            return payload
        }
    }
}
