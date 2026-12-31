import Foundation
import NimboShared

/// Импорт подписки из ссылки, буфера, файла или QR.
///
/// Раньше это умел только экран профилей, и его логика была заперта внутри
/// вида. Общий интерфейс добавления подписки живёт в Compose и вызывает те же
/// действия, поэтому разбор источника вынесен отдельно.
enum NimboSubscriptionImporter {

    /// Больше пятнадцати мегабайт подписки не бывает: всё, что крупнее, —
    /// либо ошибка, либо попытка занять память.
    private static let maximumBytes = 15 * 1_024 * 1_024

    enum ImportError: LocalizedError {
        case http(Int)
        case invalidSize
        case emptySource
        case protectedLink
        case invalidWrapper

        var errorDescription: String? {
            switch self {
            case let .http(code): NimboSubscriptionHTTPMessage.text(code)
            case .invalidSize: "Ответ подписки пуст или слишком велик (IOS_SUBSCRIPTION_SIZE)."
            case .protectedLink: "Ссылка зашифрована. Запросите у провайдера открытую ссылку подписки."
            case .invalidWrapper: "Не удалось прочитать ссылку импорта. Проверьте её формат."
            case .emptySource: "Пустая ссылка или конфигурация (IOS_SUBSCRIPTION_EMPTY)."
            }
        }
    }

    // Only unwrap explicit import actions. Signed query strings must keep their original escapes.
    static func unwrap(_ input: String) throws -> String {
        let text = input.trimmingCharacters(in: .whitespacesAndNewlines)
        guard let separator = text.range(of: "://"),
              ["happ", "incy", "v2raytun"].contains(text[..<separator.lowerBound].lowercased()) else { return input }
        let rest = String(text[separator.upperBound...])
        if rest.lowercased().hasPrefix("crypt") { throw ImportError.protectedLink }
        guard let prefix = ["add/", "import/", "add?url=", "import?url="].first(where: {
            rest.lowercased().hasPrefix($0)
        }) else { throw ImportError.invalidWrapper }
        let inner = String(rest.dropFirst(prefix.count))
        let plain = inner.range(of: "^[a-zA-Z0-9+-]+://", options: .regularExpression) != nil
        guard let value = plain ? Optional(inner) : inner.removingPercentEncoding,
              value.rangeOfCharacter(from: .controlCharacters) == nil,
              let schemeEnd = value.range(of: "://") else { throw ImportError.invalidWrapper }
        switch value[..<schemeEnd.lowerBound].lowercased() {
        case "http", "https":
            guard let url = URL(string: value), url.host?.isEmpty == false,
                  url.user == nil, url.password == nil else { throw ImportError.invalidWrapper }
        case "vless", "vmess", "ss", "trojan", "hy2", "hysteria2", "wg", "wireguard",
             "awg", "amneziawg", "tt", "naive", "naive+https", "naive+quic": break
        default: throw ImportError.invalidWrapper
        }
        return value
    }

    /// Скачивает подписку по ссылке либо принимает готовую конфигурацию как
    /// есть: `vless://…`, JSON и AWG/WireGuard INI приходят готовым текстом.
    static func resolve(_ rawSource: String) async throws -> (data: Data, source: String?) {
        let source = rawSource.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !source.isEmpty else { throw ImportError.emptySource }

        if let url = URL(string: source), ["http", "https"].contains(url.scheme?.lowercased() ?? "") {
            let request = try NimboNetworkSession.subscriptionRequest(url: url)
            let (data, response) = try await NimboNetworkSession.shared.data(for: request)
            guard let http = response as? HTTPURLResponse, (200 ... 299).contains(http.statusCode) else {
                throw ImportError.http((response as? HTTPURLResponse)?.statusCode ?? -1)
            }
            guard !data.isEmpty, data.count <= maximumBytes else { throw ImportError.invalidSize }
            return (data, source)
        }

        guard let data = rawSource.data(using: .utf8), data.count <= maximumBytes else {
            throw ImportError.invalidSize
        }
        return (data, nil)
    }

    /// Импорт не требует прав системного VPN. VpnController передаёт
    /// сохранённую конфигурацию расширению непосредственно перед запуском.
    @discardableResult
    static func importProfile(_ input: String) async throws -> NimboSubscriptionProfile {
        let source = try unwrap(input)
        var trimmed = source.trimmingCharacters(in: .whitespacesAndNewlines)
        // A TrustTunnel v2 deep link may carry the endpoint's own HTTPS
        // subscription; it becomes the refreshable source.
        if let subscription = TrustTunnelLink.shared.subscriptionUrl(link: trimmed) {
            trimmed = subscription
        }
        let profile: NimboSubscriptionProfile
        if let url = URL(string: trimmed), ["http", "https"].contains(url.scheme?.lowercased() ?? "") {
            profile = try await NimboSubscriptionRepository.shared.importRemote(trimmed)
        } else {
            let resolved = try await resolve(source)
            profile = try await NimboSubscriptionRepository.shared.importPayloadAsync(
                resolved.data, source: resolved.source
            )
            NimboSubscriptionMetaStore.save(.empty)
        }
        await NimboDiagnostics.shared.record(
            .info,
            stage: .config,
            code: "IOS_SUBSCRIPTION_IMPORTED",
            message: "Подписка импортирована",
            metadata: ["servers": "\(profile.servers.count)"]
        )
        return profile
    }
}
