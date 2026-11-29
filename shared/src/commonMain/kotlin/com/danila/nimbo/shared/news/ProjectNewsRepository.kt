package com.danila.nimbo.shared.news

/** Сеть: возвращает сырой JSON GitHub Releases или `null` при ошибке. */
interface ProjectNewsFetchGateway {
    suspend fun fetchReleasesJson(): String?
}

/** Кэш: платформа решает, где лежит строка (файл, prefs, localStorage). */
interface ProjectNewsCacheStore {
    fun readCacheJson(): String?
    fun writeCacheJson(json: String)
}

/** Простое хранилище в памяти — для тестов и превью. */
class InMemoryProjectNewsCacheStore(private var value: String? = null) : ProjectNewsCacheStore {
    override fun readCacheJson(): String? = value
    override fun writeCacheJson(json: String) { value = json }
}

/**
 * Загрузка ленты с TTL-кэшем и офлайн-фолбэком.
 *
 * Правила (одинаковые на всех платформах):
 * 1. Свежий кэш (моложе [ttlMillis]) отдаётся без сети.
 * 2. Иначе — запрос; успех перезаписывает кэш.
 * 3. Ошибка или битый JSON — отдаём кэш, даже просроченный.
 * 4. Нет кэша — отдаём бандл-фолбэк из `news/news-fallback.json`.
 * 5. Пусто везде — ошибка (`origin == NONE`), UI показывает «Повторить».
 */
class ProjectNewsRepository(
    private val gateway: ProjectNewsFetchGateway,
    private val cacheStore: ProjectNewsCacheStore,
    private val fallbackJson: String,
    private val ttlMillis: Long = ProjectNews.CACHE_TTL_MILLIS
) {
    suspend fun load(nowEpochMillis: Long, forceRefresh: Boolean = false): ProjectNewsSnapshot {
        val cached = cacheStore.readCacheJson()?.let(ProjectNews::decodeCache)

        if (!forceRefresh && cached != null && ProjectNews.isFresh(cached, nowEpochMillis, ttlMillis)) {
            return snapshot(cached, ProjectNewsOrigin.CACHE)
        }

        val raw = try {
            gateway.fetchReleasesJson()
        } catch (cancellation: kotlin.coroutines.cancellation.CancellationException) {
            throw cancellation
        } catch (_: Throwable) {
            null
        }
        val fetched = raw?.let(ProjectNews::parseReleasesOrNull)
        if (fetched != null) {
            val stored = ProjectNewsCache(fetchedAtEpochMillis = nowEpochMillis, items = fetched)
            cacheStore.writeCacheJson(ProjectNews.encodeCache(stored))
            return snapshot(stored, ProjectNewsOrigin.NETWORK)
        }

        if (cached != null) return snapshot(cached, ProjectNewsOrigin.CACHE)

        val fallback = ProjectNews.parseReleasesOrNull(fallbackJson).orEmpty()
        return snapshot(
            ProjectNewsCache(fetchedAtEpochMillis = 0L, items = fallback),
            if (fallback.isEmpty()) ProjectNewsOrigin.NONE else ProjectNewsOrigin.FALLBACK
        )
    }

    private fun snapshot(cache: ProjectNewsCache, origin: ProjectNewsOrigin) =
        ProjectNewsSnapshot(
            items = cache.items,
            origin = origin,
            fetchedAtEpochMillis = cache.fetchedAtEpochMillis
        )
}
