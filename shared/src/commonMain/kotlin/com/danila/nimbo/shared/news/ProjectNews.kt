package com.danila.nimbo.shared.news

import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.booleanOrNull
import kotlinx.serialization.json.longOrNull

/**
 * Одна запись ленты «Новости проекта».
 *
 * Модель намеренно плоская: её одинаково сериализуют кэш, JSON-фолбэк и
 * SwiftUI/Compose-строки. `summary` уже очищен от markdown и HTML, поэтому
 * рендереры не знают о разметке GitHub.
 */
@Serializable
data class ProjectNewsItem(
    val id: Long,
    val tag: String,
    val title: String,
    val summary: String,
    val publishedAt: String,
    val url: String,
    val prerelease: Boolean = false,
    val version: String = ""
)

/** Кэш ленты: время загрузки нужно, чтобы решать, свежий он или нет. */
@Serializable
data class ProjectNewsCache(
    val fetchedAtEpochMillis: Long,
    val items: List<ProjectNewsItem> = emptyList()
)

/** Откуда взялась показанная лента. */
enum class ProjectNewsOrigin { NETWORK, CACHE, FALLBACK, NONE }

/**
 * Результат загрузки.
 *
 * `origin == NONE` означает ошибку: сети нет, кэша нет, бандл пуст. Пустой
 * список при любом другом origin — это честное «новостей пока нет».
 */
data class ProjectNewsSnapshot(
    val items: List<ProjectNewsItem> = emptyList(),
    val origin: ProjectNewsOrigin = ProjectNewsOrigin.NONE,
    val fetchedAtEpochMillis: Long = 0L
) {
    val failed: Boolean get() = origin == ProjectNewsOrigin.NONE
    val isEmpty: Boolean get() = items.isEmpty()
}

/**
 * Чистые правила ленты новостей, общие для Android, iOS и десктопа.
 *
 * Никакого HTTP и файлов здесь нет: сеть и кэш подставляет платформа, а
 * парсер, фильтры и форматирование живут в одном месте и покрыты тестами.
 */
object ProjectNews {
    const val MAX_ITEMS = 10
    const val SUMMARY_LIMIT = 200
    const val CACHE_TTL_MILLIS = 6L * 60L * 60L * 1000L
    const val RELEASES_URL = "https://api.github.com/repos/BBGGVP5/nimbo/releases?per_page=10"

    private val json = Json {
        ignoreUnknownKeys = true
        isLenient = true
        encodeDefaults = true
    }

    // v1.3.0, 1.2.0-beta.5, V2.0.0+build — но не служебные теги вроде
    // `android-deps`, которые тоже живут в списке релизов.
    private val versionTag = Regex("""^[vV]?\d+\.\d+(?:\.\d+)?(?:[-+][0-9A-Za-z.\-]+)?$""")
    private val releaseUrl = Regex("""^https://github\.com/BBGGVP5/nimbo(?:/.*)?$""", RegexOption.IGNORE_CASE)
    private val codeFence = Regex("```.*?```", RegexOption.DOT_MATCHES_ALL)
    private val htmlTag = Regex("<[^>]+>")
    private val markdownImage = Regex("""!\[([^\]]*)]\([^)]*\)""")
    private val markdownLink = Regex("""\[([^\]]+)]\([^)]*\)""")
    private val emphasisUnderscore = Regex("""_([^_]+)_""")
    private val heading = Regex("""^#{1,6}\s""")
    private val horizontalRule = Regex("""^(-{3,}|\*{3,}|_{3,})$""")
    private val tableRow = Regex("""^\|.*\|?$""")
    private val githubAlert = Regex("""^\[![A-Za-z]+]$""")
    private val listBullet = Regex("""^([-*+]|\d+\.)\s+""")
    private val blockQuote = Regex("""^>\s?""")
    private val whitespace = Regex("""\s+""")

    fun isReleaseUrlAllowed(url: String): Boolean = releaseUrl.matches(url.trim())

    /** `true`, если строка — JSON-массив релизов (даже пустой). */
    fun isReleasesPayload(raw: String): Boolean =
        runCatching { json.parseToJsonElement(raw) }.getOrNull() is JsonArray

    /**
     * Разбирает ответ GitHub Releases.
     *
     * Возвращает `null` для невалидного JSON и пустой список для валидного
     * пустого массива — вызывающая сторона различает эти случаи.
     */
    fun parseReleasesOrNull(raw: String): List<ProjectNewsItem>? {
        val array = runCatching { json.parseToJsonElement(raw) }.getOrNull() as? JsonArray ?: return null
        return array
            .mapNotNull(::itemFromRelease)
            .sortedWith(
                compareByDescending<ProjectNewsItem> { it.publishedAt }
                    .thenByDescending { it.id }
            )
            .take(MAX_ITEMS)
    }

    /** Удобная обёртка для Swift/desktop: невалидный JSON даёт пустой список. */
    fun parseReleases(raw: String): List<ProjectNewsItem> = parseReleasesOrNull(raw).orEmpty()

    fun summarize(body: String, limit: Int = SUMMARY_LIMIT): String {
        if (body.isBlank()) return ""
        val text = body
            .replace(codeFence, " ")
            .replace(htmlTag, " ")
            .lines()
            .asSequence()
            .map { it.trim() }
            .filter { it.isNotEmpty() }
            .filterNot { heading.containsMatchIn(it) }
            .filterNot { horizontalRule.matches(it) }
            .filterNot { tableRow.matches(it) }
            .map(::stripInlineMarkdown)
            .filter { it.isNotEmpty() }
            .filterNot { githubAlert.matches(it) }
            .filterNot { it.startsWith("Full Changelog", ignoreCase = true) }
            .joinToString(" ")
            .replace(whitespace, " ")
            .trim()
        return truncate(text, limit)
    }

    fun encodeCache(cache: ProjectNewsCache): String = json.encodeToString(ProjectNewsCache.serializer(), cache)

    fun decodeCache(raw: String): ProjectNewsCache? =
        runCatching { json.decodeFromString(ProjectNewsCache.serializer(), raw) }.getOrNull()

    fun isFresh(cache: ProjectNewsCache, nowEpochMillis: Long, ttlMillis: Long = CACHE_TTL_MILLIS): Boolean =
        nowEpochMillis - cache.fetchedAtEpochMillis <= ttlMillis

    private fun itemFromRelease(element: JsonElement): ProjectNewsItem? {
        val obj = element as? JsonObject ?: return null
        if (obj.boolean("draft") == true) return null

        val tag = obj.string("tag_name")?.trim().orEmpty()
        if (tag.isEmpty() || !versionTag.matches(tag)) return null

        val url = obj.string("html_url")?.trim().orEmpty()
        if (!isReleaseUrlAllowed(url)) return null

        val publishedAt = obj.string("published_at").orEmpty()
        val title = obj.string("name")?.trim()?.takeIf { it.isNotEmpty() } ?: tag
        val body = obj.string("body").orEmpty()
        val id = obj.long("id") ?: tag.hashCode().toLong()

        return ProjectNewsItem(
            id = id,
            tag = tag,
            title = title,
            summary = summarize(body),
            publishedAt = publishedAt,
            url = url,
            prerelease = obj.boolean("prerelease") == true,
            version = tag.removePrefix("v").removePrefix("V")
        )
    }

    private fun stripInlineMarkdown(line: String): String {
        var text = blockQuote.replaceFirst(line, "")
        text = listBullet.replaceFirst(text, "")
        text = markdownImage.replace(text, "")
        text = markdownLink.replace(text, "$1")
        text = text.replace("**", "").replace("__", "").replace("~~", "")
        text = emphasisUnderscore.replace(text, "$1")
        text = text.replace("*", "").replace("`", "")
        text = htmlTag.replace(text, " ")
        return text.trim()
    }

    private fun truncate(text: String, limit: Int): String {
        if (text.length <= limit) return text
        val hard = text.take(limit)
        val boundary = hard.lastIndexOf(' ')
        val cut = if (boundary >= limit / 2) hard.take(boundary) else hard
        return cut.trimEnd(' ', ',', ';', ':', '-', '—', '(', '"', '\'').trimEnd() + "…"
    }

    private fun JsonObject.string(key: String): String? =
        (this[key] as? kotlinx.serialization.json.JsonPrimitive)?.takeIf { it.isString }?.content

    private fun JsonObject.boolean(key: String): Boolean? =
        (this[key] as? kotlinx.serialization.json.JsonPrimitive)?.booleanOrNull

    private fun JsonObject.long(key: String): Long? =
        (this[key] as? kotlinx.serialization.json.JsonPrimitive)?.longOrNull
}
