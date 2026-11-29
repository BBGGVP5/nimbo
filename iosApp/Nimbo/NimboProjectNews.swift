import Foundation
import NimboShared

/// Одна строка ленты «Новости проекта» на iOS.
struct ProjectNewsEntry: Identifiable, Equatable, Codable {
    let id: Int64
    let tag: String
    let title: String
    let summary: String
    let publishedAt: String
    let url: URL
    let prerelease: Bool
    let version: String

    init(_ item: ProjectNewsItem) {
        id = item.id
        tag = item.tag
        title = item.title
        summary = item.summary
        publishedAt = item.publishedAt
        url = URL(string: item.url) ?? URL(string: "https://github.com/BBGGVP5/nimbo/releases")!
        prerelease = item.prerelease
        version = item.version
    }
}

enum ProjectNewsOrigin { case network, cache, fallback }

struct ProjectNewsFeed {
    let items: [ProjectNewsEntry]
    let origin: ProjectNewsOrigin
}

/// Загрузка новостей на iOS.
///
/// Парсинг, фильтр черновиков и allowlist ссылок живут в общем Kotlin-модуле;
/// Swift отвечает только за URLSession, файл кэша и бандл-фолбэк.
@MainActor
final class ProjectNewsStore: ObservableObject {
    enum State {
        case loading
        case loaded(ProjectNewsFeed)
        case empty
        case failed
    }

    @Published private(set) var state: State = .loading
    private var didLoad = false

    private static let releasesURL = URL(string: "https://api.github.com/repos/BBGGVP5/nimbo/releases?per_page=10")!
    private static let ttlMillis: Int64 = 6 * 60 * 60 * 1000
    private static let cacheFileName = "nimbo-project-news.json"

    func loadIfNeeded() async {
        guard !didLoad else { return }
        didLoad = true
        await load(forceRefresh: false)
    }

    func retry() {
        Task { await load(forceRefresh: true) }
    }

    private func load(forceRefresh: Bool) async {
        state = .loading
        let cached = readCache()
        if !forceRefresh, let cached, isFresh(cached) {
            state = makeState(cached.items, origin: .cache)
            return
        }

        if let raw = await fetch(), let items = parse(raw) {
            writeCache(items)
            state = makeState(items, origin: .network)
            return
        }

        if let cached {
            state = makeState(cached.items, origin: .cache)
            return
        }

        if let fallback = parseBundledFallback(), !fallback.isEmpty {
            state = makeState(fallback, origin: .fallback)
            return
        }

        state = .failed
    }

    private func makeState(_ items: [ProjectNewsEntry], origin: ProjectNewsOrigin) -> State {
        items.isEmpty ? .empty : .loaded(ProjectNewsFeed(items: items, origin: origin))
    }

    private func parse(_ raw: String) -> [ProjectNewsEntry]? {
        guard ProjectNews.shared.isReleasesPayload(raw: raw) else { return nil }
        return ProjectNews.shared.parseReleases(raw: raw).map(ProjectNewsEntry.init)
    }

    private func parseBundledFallback() -> [ProjectNewsEntry]? {
        guard let url = Bundle.main.url(forResource: "news-fallback", withExtension: "json"),
              let raw = try? String(contentsOf: url, encoding: .utf8) else {
            return nil
        }
        return parse(raw)
    }

    private func fetch() async -> String? {
        var request = URLRequest(url: Self.releasesURL)
        request.setValue("application/vnd.github+json", forHTTPHeaderField: "Accept")
        request.setValue("Nimbo/\(NimboPlatformInfo.displayVersion)", forHTTPHeaderField: "User-Agent")
        request.timeoutInterval = 8
        guard let (data, response) = try? await URLSession.shared.data(for: request),
              let http = response as? HTTPURLResponse,
              (200 ... 299).contains(http.statusCode) else {
            return nil
        }
        return String(data: data, encoding: .utf8)
    }

    private struct CacheFile: Codable {
        let fetchedAtEpochMillis: Int64
        let items: [ProjectNewsEntry]
    }

    private var cacheURL: URL? {
        FileManager.default.urls(for: .cachesDirectory, in: .userDomainMask).first?
            .appendingPathComponent(Self.cacheFileName)
    }

    private func readCache() -> CacheFile? {
        guard let url = cacheURL, let data = try? Data(contentsOf: url) else { return nil }
        return try? JSONDecoder().decode(CacheFile.self, from: data)
    }

    private func writeCache(_ items: [ProjectNewsEntry]) {
        guard let url = cacheURL else { return }
        let file = CacheFile(fetchedAtEpochMillis: Self.nowMillis(), items: items)
        guard let data = try? JSONEncoder().encode(file) else { return }
        try? data.write(to: url, options: .atomic)
    }

    private func isFresh(_ cache: CacheFile) -> Bool {
        Self.nowMillis() - cache.fetchedAtEpochMillis <= Self.ttlMillis
    }

    private static func nowMillis() -> Int64 {
        Int64(Date().timeIntervalSince1970 * 1000)
    }
}
