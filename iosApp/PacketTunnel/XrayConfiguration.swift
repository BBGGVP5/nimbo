import Darwin
import Foundation

struct PreparedXrayConfiguration {
    let json: String
    let outboundCount: Int
    let pingRouteVerified: Bool
}

enum XrayConfigurationBuilder {
    private static let maximumInputBytes = 15 * 1_024 * 1_024
    private static let proxyTagPrefix = "proxy/"
    private static let balancerTag = "balancer"
    // Explicit Nimbo automatic opt-in. The patched native router owns sticky
    // selection for this marker + leastPing; Swift does not select runtime nodes.
    private static let automaticBalancerTag = "nimbo-auto-sticky-v1"

    static func prepare(
        sourceData: Data,
        tunnelFileDescriptor: Int32,
        tunnelInterfaceName: String,
        assetDirectory: String,
        options: NimboRoutingOptions = .default,
        tunnelMTU: Int = PacketTunnelNetwork.mtu,
        pingRoute: NimboPingRoute? = nil,
        bridge: LibXrayBridge,
        naiveDNS: Bool = false
    ) throws -> PreparedXrayConfiguration {
        guard !tunnelInterfaceName.isEmpty else { throw XrayConfigurationError.tunnelInterfaceUnknown }
        guard !sourceData.isEmpty else { throw XrayConfigurationError.empty }
        guard sourceData.count <= maximumInputBytes else { throw XrayConfigurationError.tooLarge }
        guard let sourceText = String(data: sourceData, encoding: .utf8)?
            .trimmingCharacters(in: .whitespacesAndNewlines),
              !sourceText.isEmpty else {
            throw XrayConfigurationError.invalidEncoding
        }

        let source = try configurationObject(from: sourceText, bridge: bridge)
        var configuration = (withoutNulls(source.configuration) as? [String: Any]) ?? source.configuration
        let outbounds = configuration["outbounds"] as? [[String: Any]] ?? []
        guard !outbounds.isEmpty else { throw XrayConfigurationError.noOutbounds }

        configuration["log"] = normalizedLog(configuration["log"])
        configuration["policy"] = memoryPolicy(configuration["policy"])
        // TUN-дескриптор и каталог гео-данных ядро читает из корневого объекта
        // "env" конфигурации — ровно так их передаёт рабочая сборка Android.
        // Одних переменных окружения процесса недостаточно.
        configuration["env"] = runtimeEnvironment(
            existing: configuration["env"],
            tunnelFileDescriptor: tunnelFileDescriptor,
            assetDirectory: assetDirectory
        )
        configuration["inbounds"] = [
            tunnelInbound(interfaceName: tunnelInterfaceName,
                          sniffing: options.sniffingEnabled || options.adBlockingEnabled || gaming,
                          routeOnly: options.adBlockingEnabled || gaming, mtu: tunnelMTU)
        ]
        let sanitized = sanitizedOutbounds(outbounds, balanced: source.balanced)
        configuration["outbounds"] = appendUtilityOutbounds(to: sanitized)
        // Тег первого выхода приходит из подписки и обычно равен имени сервера,
        // поэтому правила, написанные про «proxy», без подстановки указывали бы
        // на несуществующий выход.
        configuration["routing"] = normalizedRouting(
            configuration["routing"],
            balanced: source.balanced,
            balancerTag: source.automatic ? automaticBalancerTag : balancerTag,
            proxyTag: (sanitized.first?["tag"] as? String) ?? "proxy"
        )
        if source.balanced {
            configuration["observatory"] = observatorySettings(automatic: source.automatic)
        }

        let pingTag = NimboPingRoute.verifiedTag(outbounds: sanitized, balanced: source.balanced)
        if let pingRoute, let pingTag {
            var inbounds = configuration["inbounds"] as? [[String: Any]] ?? []
            inbounds.append(pingRoute.inbound)
            configuration["inbounds"] = inbounds
            var routing = configuration["routing"] as? [String: Any] ?? [:]
            // The private entry cannot match module/profile/direct rules or fall back.
            routing["rules"] = [NimboPingRoute.rule(proxyTag: pingTag)] + (routing["rules"] as? [[String: Any]] ?? [])
            configuration["routing"] = routing
        }

        if naiveDNS {
            configuration = NimboNaiveRouting.applying(to: configuration, dnsServer: options.dnsServers?.first ?? "1.1.1.1")
        }
        configuration = NimboAdBlocking.applying(to: configuration, enabled: options.adBlockingEnabled)
        let data = try JSONSerialization.data(withJSONObject: configuration, options: [.sortedKeys])
        guard data.count <= maximumInputBytes,
              let json = String(data: data, encoding: .utf8) else {
            throw XrayConfigurationError.tooLarge
        }
        return PreparedXrayConfiguration(json: json, outboundCount: outbounds.count,
                                         pingRouteVerified: pingRoute != nil && pingTag != nil)
    }

    private static func configurationObject(
        from sourceText: String,
        bridge: LibXrayBridge
    ) throws -> (configuration: [String: Any], balanced: Bool, automatic: Bool) {
        var object: [String: Any]?
        if let data = sourceText.data(using: .utf8) {
            object = (try? JSONSerialization.jsonObject(with: data)) as? [String: Any]
        }

        // Native user routing takes precedence even with incidental envelope keys.
        // Never retag an imported balancer or replace its observation settings.
        if let object, object["outbounds"] is [Any] {
            return (object, false, false)
        }

        // Конверт приложения для автобалансировщика: реальные серверы профиля
        // приходят списком ссылок, потому что сама запись балансировщика
        // рабочего узла не содержит.
        if let links = object?["shareLinks"] as? [String] {
            let text = links
                .map { $0.trimmingCharacters(in: .whitespacesAndNewlines) }
                .filter { !$0.isEmpty }
                .joined(separator: "\n")
            guard !text.isEmpty else { throw XrayConfigurationError.empty }
            let explicitNimboFlag = (object?["nimbo"] as? [String: Any])?["balancer"] as? Bool
            let requested = explicitNimboFlag ?? true
            let balanced = requested && links.count > 1
            // Legacy envelopes retain leastPing without opting into native stickiness.
            return (try convertShareText(text, bridge: bridge), balanced, balanced && explicitNimboFlag == true)
        }

        return (try convertShareText(sourceText, bridge: bridge), false, false)
    }

    /// Конверсия ссылок силами libXray плюс то, чего его парсер не знает.
    private static func convertShareText(
        _ text: String,
        bridge: LibXrayBridge
    ) throws -> [String: Any] {
        let configuration = try bridge.convertShareText(text)
        return applyHysteriaFinalMask(to: configuration, links: text)
    }

    /// Панели Remnawave кладут блок `finalMask` в параметр `fm` ссылки
    /// hysteria2 — там живут настройки QUIC, например `congestion: bbr`.
    /// Парсер libXray этот параметр не читает вовсе: он собирает finalMask
    /// только из `up`/`down`/`ports`/`obfs`, а когда их нет — отдаёт nil.
    /// В результате узел поднимался с дефолтным QUIC вместо запрошенного, и
    /// соединение не вставало. Дописываем блок сами, уже после конверсии.
    private static func applyHysteriaFinalMask(
        to configuration: [String: Any],
        links text: String
    ) -> [String: Any] {
        let masks = hysteriaFinalMasks(in: text)
        guard !masks.isEmpty,
              var outbounds = configuration["outbounds"] as? [[String: Any]] else {
            return configuration
        }

        var result = configuration
        var changed = false
        for index in outbounds.indices {
            guard (outbounds[index]["protocol"] as? String)?.lowercased() == "hysteria" else { continue }

            var stream = outbounds[index]["streamSettings"] as? [String: Any] ?? [:]
            let settings = outbounds[index]["settings"] as? [String: Any]
            let endpoint = endpointKey(
                host: settings?["address"] as? String,
                port: settings?["port"]
            )
            // По адресу и порту, а при единственном узле — просто по нему:
            // в конфиге с одним hysteria-выходом сопоставлять нечего.
            guard let mask = masks[endpoint] ?? (masks.count == 1 ? masks.values.first : nil) else { continue }

            // Значения, которые libXray всё же вывел из явных параметров
            // ссылки, важнее: они заданы человеком в самой ссылке.
            var merged = mask
            if let existing = stream["finalMask"] as? [String: Any] {
                existing.forEach { merged[$0.key] = $0.value }
            }
            stream["finalMask"] = merged
            outbounds[index]["streamSettings"] = stream
            changed = true
        }

        guard changed else { return configuration }
        result["outbounds"] = outbounds
        return result
    }

    /// `fm` из каждой hysteria2-ссылки, разложенный по «хост:порт».
    private static func hysteriaFinalMasks(in text: String) -> [String: [String: Any]] {
        var masks: [String: [String: Any]] = [:]
        for rawLine in text.split(whereSeparator: \.isNewline) {
            let line = rawLine.trimmingCharacters(in: .whitespacesAndNewlines)
            let scheme = line.prefix(while: { $0 != ":" }).lowercased()
            guard scheme == "hysteria2" || scheme == "hy2",
                  let url = URL(string: line),
                  let items = URLComponents(string: line)?.queryItems,
                  let raw = items.first(where: { $0.name == "fm" })?.value,
                  let mask = decodeFinalMask(raw) else { continue }
            masks[endpointKey(host: url.host, port: url.port)] = mask
        }
        return masks
    }

    /// Параметр приходит либо голым JSON, либо в base64url — встречались оба.
    private static func decodeFinalMask(_ raw: String) -> [String: Any]? {
        func object(from data: Data) -> [String: Any]? {
            (try? JSONSerialization.jsonObject(with: data)) as? [String: Any]
        }
        if let data = raw.data(using: .utf8), let decoded = object(from: data) {
            return decoded
        }
        var encoded = raw.replacingOccurrences(of: "-", with: "+")
            .replacingOccurrences(of: "_", with: "/")
        if encoded.count % 4 != 0 {
            encoded += String(repeating: "=", count: 4 - encoded.count % 4)
        }
        guard let data = Data(base64Encoded: encoded) else { return nil }
        return object(from: data)
    }

    private static func endpointKey(host: String?, port: Any?) -> String {
        let name = (host ?? "").lowercased()
        let number: Int
        switch port {
        case let value as Int: number = value
        case let value as NSNumber: number = value.intValue
        case let value as String: number = Int(value) ?? 0
        default: number = 0
        }
        return "\(name):\(number)"
    }

    /// leastPing выбирает выход по замерам обсерватории; до первого замера она
    /// пуста и стратегия возвращает пустой тег, поэтому у балансировщика есть
    /// fallbackTag — иначе первые соединения после подключения никуда не идут.
    private static func observatorySettings(automatic: Bool) -> [String: Any] {
        [
            "subjectSelector": [proxyTagPrefix],
            "probeURL": "https://www.gstatic.com/generate_204",
            // Nimbo automatic probes every 30 seconds; native sticky selection
            // consumes these observations. Preserve legacy envelope cadence.
            "probeInterval": automatic ? "30s" : "90s",
            // Проверка идёт разом: по очереди круг на десятке узлов
            // растягивался на минуты, и всё это время выбор оставался
            // вчерашним. Всплеск памяти сдерживается размером списка.
            "enableConcurrency": true
        ]
    }

    /// `infra/conf/tun.go` разбирает настройки как `name`/`mtu` строчными
    /// буквами, а имя обязано быть настоящим `utunN`: на Darwin ядро без
    /// дескриптора пытается открыть интерфейс по имени и отвергает «tun0».
    private static func tunnelInbound(interfaceName: String, sniffing: Bool, routeOnly: Bool = false, mtu: Int) -> [String: Any] {
        var inbound: [String: Any] = [
            "tag": "tun-in",
            "protocol": "tun",
            "settings": [
                "name": interfaceName,
                "mtu": mtu
            ]
        ]
        if sniffing {
            inbound["sniffing"] = [
                "enabled": true,
                "routeOnly": routeOnly,
                "destOverride": ["http", "tls", "quic"]
            ]
        }
        return inbound
    }

    /// libXray прячет имя сервера из #fragment ссылки в поле `sendThrough`
    /// (share/xray_json.go, setOutboundName) и использует его как переносчик
    /// названия. Xray-core же ждёт там локальный IP-адрес и отвергает всю
    /// конфигурацию: "unable to send through: <имя сервера>". Поэтому имя
    /// переносим в tag, а из sendThrough оставляем только настоящие адреса.
    /// libXray сериализует структуры Xray целиком, без `omitempty`, поэтому в
    /// готовом JSON оказываются "target": null и "dest": null. Xray-core же
    /// смотрит на наличие ключа, а json.RawMessage от null не пуст — из-за
    /// этого клиентский REALITY уходит в серверную ветку и требует
    /// serverNames. Пустые значения убираем целиком.
    private static func withoutNulls(_ value: Any) -> Any? {
        if value is NSNull { return nil }
        if let dictionary = value as? [String: Any] {
            var result: [String: Any] = [:]
            for (key, item) in dictionary {
                if let cleaned = withoutNulls(item) { result[key] = cleaned }
            }
            return result
        }
        if let array = value as? [Any] {
            return array.compactMap { withoutNulls($0) }
        }
        return value
    }

    private static func sanitizedOutbounds(
        _ outbounds: [[String: Any]],
        balanced: Bool
    ) -> [[String: Any]] {
        outbounds.enumerated().map { index, outbound in
            var result = outbound
            let carried = (result["sendThrough"] as? String)?
                .trimmingCharacters(in: .whitespacesAndNewlines)
            if let carried, !isIPAddress(carried) {
                result.removeValue(forKey: "sendThrough")
            }
            // Балансировщик выбирает выходы по префиксу тега, поэтому имена
            // из подписки здесь не годятся — нумеруем сами.
            if balanced {
                result["tag"] = "\(proxyTagPrefix)\(index)"
                return result
            }
            let tag = (result["tag"] as? String)?
                .trimmingCharacters(in: .whitespacesAndNewlines) ?? ""
            if tag.isEmpty {
                result["tag"] = index == 0 ? "proxy" : "proxy-\(index + 1)"
            }
            return result
        }
    }

    private static func isIPAddress(_ value: String) -> Bool {
        var address4 = in_addr()
        var address6 = in6_addr()
        return value.withCString { pointer in
            inet_pton(AF_INET, pointer, &address4) == 1 ||
                inet_pton(AF_INET6, pointer, &address6) == 1
        }
    }

    private static func appendUtilityOutbounds(to outbounds: [[String: Any]]) -> [[String: Any]] {
        var result = outbounds
        let tags = Set(result.compactMap { $0["tag"] as? String })
        if !tags.contains("direct") {
            result.append(["tag": "direct", "protocol": "freedom", "settings": [:]])
        }
        if !tags.contains("block") {
            result.append(["tag": "block", "protocol": "blackhole", "settings": [:]])
        }
        return result
    }

    private static func runtimeEnvironment(
        existing: Any?,
        tunnelFileDescriptor: Int32,
        assetDirectory: String
    ) -> [String: Any] {
        var environment = existing as? [String: Any] ?? [:]
        environment["xray.tun.fd"] = String(tunnelFileDescriptor)
        environment["xray.location.asset"] = assetDirectory
        return environment
    }

    private static func normalizedRouting(
        _ value: Any?,
        balanced: Bool,
        balancerTag: String,
        proxyTag: String
    ) -> [String: Any] {
        var routing = value as? [String: Any] ?? [:]
        let profile = routingProfile()
        // Стратегия доменов относится ко всей маршрутизации, поэтому её задаёт
        // профиль, а не отдельное правило.
        routing["domainStrategy"] = profile.strategy
            ?? (routing["domainStrategy"] as? String)
            ?? "IPIfNonMatch"
        var rules = routing["rules"] as? [[String: Any]] ?? []

        if balanced {
            routing["balancers"] = [[
                "tag": balancerTag,
                "selector": [proxyTagPrefix],
                "strategy": ["type": "leastPing"],
                "fallbackTag": "\(proxyTagPrefix)0"
            ]]
            // Балансировщик забирает весь остальной трафик, поэтому его
            // правило должно идти последним.
            rules = [[
                "type": "field",
                "network": "tcp,udp",
                "balancerTag": balancerTag
            ]]
        }

        // Модули впереди всего: человек написал их под конкретную задачу, и ни
        // профиль, ни балансировщик не должны перебивать явный маршрут. Затем
        // идёт профиль — он решает, что вообще уходит в туннель.
        routing["rules"] = retargeted(moduleRules(), balanced: balanced, balancerTag: balancerTag, proxyTag: proxyTag)
            + retargeted(profile.rules, balanced: balanced, balancerTag: balancerTag, proxyTag: proxyTag)
            + rules
        return routing
    }

    /// Правила профиля маршрутизации, полученные из конфигурации туннеля.
    ///
    /// Их собирает общий модуль на Kotlin: набор правил обязан совпадать с
    /// андроидным, иначе один и тот же профиль вёл бы себя по-разному.
    static var routingProfileJSON: String = ""
    static var gaming = false

    /// Наборы `geoip:`/`geosite:`, которые ядро загрузит при старте.
    ///
    /// Каждый набор разворачивается в памяти расширения, а её здесь около
    /// 50 МБ: по журналу должно быть видно, что именно загружалось.
    static func routingGeoCodes() -> [String] {
        let rules = routingProfile().rules + moduleRules()
        let values = rules.flatMap { rule -> [String] in
            let domains = rule["domain"] as? [String] ?? []
            let ips = rule["ip"] as? [String] ?? []
            return domains + ips
        }
        return Array(Set(values.filter {
            $0.hasPrefix("geosite:") || $0.hasPrefix("geoip:")
        })).sorted()
    }

    private static func routingProfile() -> (strategy: String?, rules: [[String: Any]]) {
        guard let data = routingProfileJSON.data(using: .utf8),
              let parsed = try? JSONSerialization.jsonObject(with: data) as? [String: Any] else {
            return (nil, [])
        }
        return (
            parsed["domainStrategy"] as? String,
            parsed["rules"] as? [[String: Any]] ?? []
        )
    }

    /// Подстановка настоящего выхода вместо условного «proxy».
    ///
    /// В обычном режиме тег берётся у первого выхода подписки, в режиме
    /// балансировщика правило вместо выхода указывает на сам балансировщик —
    /// иначе выбор быстрейшего узла обходился бы стороной.
    private static func retargeted(
        _ rules: [[String: Any]],
        balanced: Bool,
        balancerTag: String,
        proxyTag: String
    ) -> [[String: Any]] {
        rules.map { rule in
            guard (rule["outboundTag"] as? String) == "proxy" else { return rule }
            var result = rule
            if balanced {
                result.removeValue(forKey: "outboundTag")
                result["balancerTag"] = balancerTag
            } else {
                result["outboundTag"] = proxyTag
            }
            return result
        }
    }

    /// Правила пользовательских модулей, полученные из конфигурации туннеля.
    ///
    /// Текст разбирает общий модуль на Kotlin — Android и iOS обязаны понимать
    /// один и тот же набор одинаково. Расширение получает готовый массив:
    /// линковать сюда Kotlin ради разбора строк незачем.
    static var moduleRulesJSON: String = ""

    private static func moduleRules() -> [[String: Any]] {
        guard let data = moduleRulesJSON.data(using: .utf8),
              let parsed = try? JSONSerialization.jsonObject(with: data) as? [[String: Any]] else {
            return []
        }
        return parsed
    }

    /// Буферы и таймауты под предел памяти расширения.
    ///
    /// Каждое соединение держит внутренний буфер, и при десятках соединений
    /// умолчания ядра съедают больше, чем система вообще даёт расширению.
    /// Простаивающие соединения закрываются быстрее по той же причине: пока
    /// соединение живо, его буфер занят.
    private static func memoryPolicy(_ value: Any?) -> [String: Any] {
        var policy = value as? [String: Any] ?? [:]
        var levels = policy["levels"] as? [String: Any] ?? [:]
        var zero = levels["0"] as? [String: Any] ?? [:]
        zero["handshake"] = 4
        zero["connIdle"] = 120
        zero["uplinkOnly"] = 1
        zero["downlinkOnly"] = 1
        // Размер в килобайтах на соединение.
        zero["bufferSize"] = 4
        levels["0"] = zero
        policy["levels"] = levels

        // Счётчики трафика ядра здесь не нужны: скорость считается по
        // счётчикам самого интерфейса, а статистика ядра держит записи по
        // каждому пользователю и исходящему.
        policy["system"] = [
            "statsInboundUplink": false,
            "statsInboundDownlink": false,
            "statsOutboundUplink": false,
            "statsOutboundDownlink": false
        ]
        return policy
    }

    private static func normalizedLog(_ value: Any?) -> [String: Any] {
        var log = value as? [String: Any] ?? [:]
        // Never enable access logs in the extension: URLs and destination IPs
        // must not end up in a re-signable diagnostic bundle.
        log.removeValue(forKey: "access")
        log.removeValue(forKey: "error")
        log["loglevel"] = "warning"
        return log
    }
}

enum XrayConfigurationError: LocalizedError {
    case empty
    case tooLarge
    case invalidEncoding
    case noOutbounds
    case tunnelInterfaceUnknown

    var errorDescription: String? {
        switch self {
        case .empty:
            "Конфигурация VPN пуста (IOS_CONFIG_EMPTY)."
        case .tooLarge:
            "Подписка слишком велика для безопасной передачи ядру (IOS_CONFIG_TOO_LARGE)."
        case .invalidEncoding:
            "Подписка должна быть текстом UTF-8 (IOS_CONFIG_ENCODING)."
        case .noOutbounds:
            "В подписке не найдено поддерживаемых серверов (IOS_CONFIG_NO_OUTBOUNDS)."
        case .tunnelInterfaceUnknown:
            "Не удалось определить имя utun-интерфейса (IOS_TUN_INTERFACE_UNKNOWN)."
        }
    }
}
