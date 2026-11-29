package com.danila.nimbo.network

import android.content.Context
import com.danila.nimbo.R
import com.danila.nimbo.shared.news.ProjectNews
import com.danila.nimbo.shared.news.ProjectNewsCacheStore
import com.danila.nimbo.shared.news.ProjectNewsFetchGateway
import com.danila.nimbo.shared.news.ProjectNewsRepository
import com.danila.nimbo.shared.news.ProjectNewsSnapshot
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import okhttp3.OkHttpClient
import okhttp3.Request
import java.io.File
import java.util.concurrent.TimeUnit

/**
 * Android-обвязка вокруг общего парсера новостей: OkHttp, файл кэша в
 * `cacheDir` и бандл-фолбэк из `res/raw/news_fallback.json`.
 */
class ProjectNewsClient(
    context: Context,
    private val http: OkHttpClient = defaultHttp
) {
    private val appContext = context.applicationContext
    private val cacheFile = File(appContext.cacheDir, CACHE_FILE_NAME)
    private val fallbackJson = runCatching {
        appContext.resources.openRawResource(R.raw.news_fallback)
            .bufferedReader(Charsets.UTF_8)
            .use { it.readText() }
    }.getOrDefault("[]")

    private val repository = ProjectNewsRepository(
        gateway = object : ProjectNewsFetchGateway {
            override suspend fun fetchReleasesJson(): String? = withContext(Dispatchers.IO) {
                val request = Request.Builder()
                    .url(ProjectNews.RELEASES_URL)
                    .header("Accept", "application/vnd.github+json")
                    .header("User-Agent", "Nimbo/${appVersion()}")
                    .build()
                val body = http.newCall(request).execute().use { response ->
                    if (response.isSuccessful) response.body?.string() else null
                }
                body
            }
        },
        cacheStore = object : ProjectNewsCacheStore {
            override fun readCacheJson(): String? =
                runCatching { cacheFile.takeIf { it.isFile }?.readText() }.getOrNull()

            override fun writeCacheJson(json: String) {
                runCatching { cacheFile.writeText(json) }
            }
        },
        fallbackJson = fallbackJson
    )

    suspend fun load(forceRefresh: Boolean = false): ProjectNewsSnapshot =
        repository.load(System.currentTimeMillis(), forceRefresh)

    private fun appVersion(): String = runCatching {
        appContext.packageManager.getPackageInfo(appContext.packageName, 0).versionName
    }.getOrNull().orEmpty().ifEmpty { "1.4.0" }

    private companion object {
        const val CACHE_FILE_NAME = "nimbo-project-news.json"
        val defaultHttp: OkHttpClient = OkHttpClient.Builder()
            .connectTimeout(8, TimeUnit.SECONDS)
            .readTimeout(8, TimeUnit.SECONDS)
            .build()
    }
}
