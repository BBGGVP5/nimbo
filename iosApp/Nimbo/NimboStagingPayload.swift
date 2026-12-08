import Foundation

/// Готовит данные, которые уходят в Packet Tunnel для выбранного сервера.
///
/// Записи вроде «✨ Автобалансировщик» — не настоящий узел: панель подставляет
/// в них реальные серверы через `remnawave.injectHosts`, которого стандартный
/// libXray не понимает. Подключение по такой ссылке поднимается, но трафику
/// идти некуда. Поэтому для них расширение получает список реальных серверов
/// профиля и собирает балансировщик само — так же, как это делает Android.
enum NimboStagingPayload {
    static let automaticServerID = "nimbo:auto"
    /// Сколько узлов уходит в балансировщик.
    private static let maximumBalancerNodes = 16

    /// Virtual selection backed by the Packet Tunnel's leastPing balancer.
    /// It is never mixed into the parsed subscription's real server list.
    static func automaticServer(in profile: NimboSubscriptionProfile) -> NimboSubscriptionServer? {
        guard balancerCandidates(in: profile).count >= 2 else { return nil }
        return NimboSubscriptionServer(
            id: automaticServerID, name: "Автобалансер Nimbo", protocol: "auto",
            host: "", port: 0, transport: "", security: "",
            rawConfiguration: "{\"nimbo\":{\"balancer\":true}}",
            isNativeXrayJson: false
        )
    }

    private static func balancerCandidates(in profile: NimboSubscriptionProfile) -> [NimboSubscriptionServer] {
        profile.servers.filter { candidate in
            !isAutoBalancer(candidate) &&
                ["vless", "vmess", "trojan", "ss", "hysteria2", "hy2", "socks", "socks5"].contains(candidate.protocol.lowercased()) &&
                !candidate.isNativeXrayJson && !candidate.host.isEmpty &&
                candidate.rawConfiguration.contains("://")
        }
    }

    static func make(
        for server: NimboSubscriptionServer,
        in profile: NimboSubscriptionProfile?
    ) -> Data {
        let plain = Data(server.rawConfiguration.utf8)
        // AWG is staged verbatim; its peer is never part of an Xray balancer.
        if ["amneziawg", "awg", "wireguard"].contains(server.protocol.lowercased()) { return plain }
        // A complete provider configuration already owns its routing/balancers.
        guard !server.isNativeXrayJson, isAutoBalancer(server), let profile else { return plain }

        let candidates = balancerCandidates(in: profile)
        // Балансировщику ни к чему вся подписка: каждый узел в нём — это
        // отдельный выход в ядре и отдельная проверка по кругу. На сотне
        // узлов расширение упирается в память, а круг проверок растягивается
        // настолько, что отвалившийся узел замечается через минуты молчания.
        //
        // Отбираются узлы с лучшим замером: брать первые по списку значит
        // сложить балансировщик из тех, кто просто оказался выше в подписке.
        let pool = Array(sortedByLatency(candidates).prefix(maximumBalancerNodes))
        // Балансировать нечего — честнее подключиться по исходной ссылке,
        // чем подсунуть ядру конфигурацию с единственным выходом.
        guard pool.count >= 2 else { return plain }

        let payload: [String: Any] = [
            "nimbo": ["balancer": true],
            "shareLinks": pool.map(\.rawConfiguration)
        ]
        guard let data = try? JSONSerialization.data(
            withJSONObject: payload,
            options: [.sortedKeys]
        ) else {
            return plain
        }
        return data
    }

    /// Only recent, generation-bound per-configuration HTTP proof earns priority.
    /// Legacy presentation values remain unverified. Equal ranks retain input order.
    private static func sortedByLatency(_ servers: [NimboSubscriptionServer]) -> [NimboSubscriptionServer] {
        NimboAutoPingCache.shared.rankedIndices(
            configurations: servers.map(\.rawConfiguration), limit: maximumBalancerNodes
        ).map { servers[$0] }
    }

    /// Те же признаки, что и в `ServerPolicyManager.isAutoBalancerServer`
    /// на Android: панели называют такие записи по-разному.
    static func isAutoBalancer(_ server: NimboSubscriptionServer) -> Bool {
        let normalized = server.name.lowercased()
        guard !normalized.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty else { return false }
        let compact = normalized.filter { !$0.isWhitespace && $0 != "_" && $0 != "-" }
        // Provider shorthand, e.g. «✨ Авто · Обход #3 🌐». Match words,
        // not a substring: «Автономный»/«Автобус» are ordinary node names.
        let words = normalized.split { !$0.isLetter && !$0.isNumber }
        let providerAutoBypass = words.count >= 2 && words[0] == "авто" && words[1] == "обход"
        return providerAutoBypass || normalized.contains("balancer") ||
            normalized.contains("балансер") ||
            normalized.contains("балансиров") ||
            compact.contains("loadbalance") ||
            compact.contains("lastping") ||
            compact.contains("leastping") ||
            compact.contains("leastload") ||
            compact.contains("leastloaded")
    }
}
