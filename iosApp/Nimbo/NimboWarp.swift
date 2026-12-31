import CryptoKit
import Foundation

/// Registration is explicit. Only the local Mihomo document is persisted.
enum NimboWarp {
    enum Transport: String, CaseIterable {
        case awg = "AmneziaWG"
        case masque = "MASQUE"

        var ports: [Int] { self == .awg ? [2408, 500, 4500] : [443, 500] }
    }

    enum Failure: LocalizedError {
        case consent, invalid, rejected(Int)
        var errorDescription: String? {
            switch self {
            case .consent: return "Сначала примите условия WARP."
            case .invalid: return "Cloudflare вернул неполные данные WARP."
            case .rejected(let status): return "Cloudflare WARP вернул HTTP \(status)."
            }
        }
    }

    private static let endpoint = URL(string: "https://api.cloudflareclient.com/v0a4471/reg")!

    private final class NoRedirect: NSObject, URLSessionTaskDelegate {
        func urlSession(_ session: URLSession, task: URLSessionTask, willPerformHTTPRedirection response: HTTPURLResponse,
                        newRequest request: URLRequest, completionHandler: @escaping (URLRequest?) -> Void) {
            completionHandler(nil)
        }
    }

    private static func send(_ session: URLSession, fields: [String: String], id: UUID? = nil,
                             token: String? = nil) async throws -> [String: Any] {
        let url = id.map { endpoint.appendingPathComponent($0.uuidString.lowercased()) } ?? endpoint
        var request = URLRequest(url: url)
        request.httpMethod = id == nil ? "POST" : "PATCH"
        request.setValue("application/json; charset=utf-8", forHTTPHeaderField: "Content-Type")
        request.setValue("Nimbo", forHTTPHeaderField: "User-Agent")
        request.setValue("a-6.35-4471", forHTTPHeaderField: "CF-Client-Version")
        if let token { request.setValue("Bearer " + token, forHTTPHeaderField: "Authorization") }
        request.httpBody = try JSONSerialization.data(withJSONObject: fields)
        let (bytes, response) = try await session.bytes(for: request)
        guard let http = response as? HTTPURLResponse else { throw Failure.invalid }
        guard (200...299).contains(http.statusCode) else { throw Failure.rejected(http.statusCode) }
        var body = Data()
        for try await byte in bytes {
            guard body.count < 131_072 else { throw Failure.invalid }
            body.append(byte)
        }
        guard let record = try JSONSerialization.jsonObject(with: body) as? [String: Any] else { throw Failure.invalid }
        return record
    }

    static func create(_ transport: Transport, accepted: Bool) async throws -> NimboFullConfiguration {
        guard accepted else { throw Failure.consent }
        let config = URLSessionConfiguration.ephemeral
        config.timeoutIntervalForResource = 18
        config.httpShouldSetCookies = false
        config.urlCache = nil
        let session = URLSession(configuration: config, delegate: NoRedirect(), delegateQueue: nil)
        defer { session.invalidateAndCancel() }
        let wg = Curve25519.KeyAgreement.PrivateKey()
        let timestamp = ISO8601DateFormatter()
        timestamp.formatOptions = [.withInternetDateTime, .withFractionalSeconds]
        let serial = UUID().uuidString.replacingOccurrences(of: "-", with: "").prefix(16)
        let account = try await send(session, fields: [
            "key": wg.publicKey.rawRepresentation.base64EncodedString(), "key_type": "curve25519",
            "tunnel_type": "wireguard", "locale": "en_US", "model": "iPhone", "serial_number": String(serial),
            "tos": timestamp.string(from: Date()), "os_version": "", "install_id": "", "fcm_token": ""
        ])
        if transport == .awg { return try profile(transport, account: account, key: wg.rawRepresentation) }
        guard let value = account["id"] as? String, let id = UUID(uuidString: value),
              let token = account["token"] as? String, !token.isEmpty,
              token.rangeOfCharacter(from: .controlCharacters) == nil else { throw Failure.invalid }
        try Task.checkCancellation()
        let key = P256.Signing.PrivateKey()
        let enrolled = try await send(session, fields: [
            "key": key.publicKey.derRepresentation.base64EncodedString(), "key_type": "secp256r1",
            "tunnel_type": "masque"
        ], id: id, token: token)
        // Mihomo expects RFC 5915 ECPrivateKey with named curve prime256v1.
        var sec1 = Data([0x30, 0x31, 0x02, 0x01, 0x01, 0x04, 0x20])
        sec1.append(key.rawRepresentation)
        sec1.append(contentsOf: [0xa0, 0x0a, 0x06, 0x08, 0x2a, 0x86, 0x48, 0xce, 0x3d, 0x03, 0x01, 0x07])
        return try profile(transport, account: enrolled, key: sec1)
    }

    private static func octets(_ value: String) throws -> [UInt8] {
        let bytes = value.split(separator: ".", omittingEmptySubsequences: false).compactMap { UInt8($0) }
        guard bytes.count == 4, bytes.map({ String($0) }).joined(separator: ".") == value else { throw Failure.invalid }
        return bytes
    }

    static func profile(_ transport: Transport, account: [String: Any], key: Data) throws -> NimboFullConfiguration {
        guard let config = account["config"] as? [String: Any],
              let interface = config["interface"] as? [String: Any],
              let addresses = interface["addresses"] as? [String: Any], let ip = addresses["v4"] as? String,
              let peer = (config["peers"] as? [[String: Any]])?.first,
              let endpoint = peer["endpoint"] as? [String: Any], let v4 = endpoint["v4"] as? String,
              let host = v4.components(separatedBy: ":").first,
              let raw = peer["public_key"] as? String else { throw Failure.invalid }
        _ = try octets(ip)
        let bytes = try octets(host)
        let a = bytes[0], b = bytes[1]
        guard a > 0, a != 10, a != 127, a < 224, !(a == 172 && (16...31).contains(b)),
              !(a == 192 && b == 168), !(a == 169 && b == 254) else { throw Failure.invalid }
        let encoded = raw.replacingOccurrences(of: "-----BEGIN PUBLIC KEY-----", with: "")
            .replacingOccurrences(of: "-----END PUBLIC KEY-----", with: "").filter { !$0.isWhitespace }
        guard let publicKey = Data(base64Encoded: encoded) else { throw Failure.invalid }
        var node: [String: Any] = ["server": host, "ip": ip, "udp": true, "mtu": 1280,
                                    "public-key": encoded, "private-key": key.base64EncodedString()]
        switch transport {
        case .awg:
            guard publicKey.count == 32, key.count == 32, let id = config["client_id"] as? String,
                  let reserved = Data(base64Encoded: id), reserved.count == 3 else { throw Failure.invalid }
            node["type"] = "wireguard"
            node["reserved"] = reserved.map { Int($0) }
            node["amnezia-wg-option"] = ["jc": 3, "jmin": 40, "jmax": 70]
        case .masque:
            _ = try P256.Signing.PublicKey(derRepresentation: publicKey)
            node["type"] = "masque"
        }
        let names = transport.ports.map { "\(transport.rawValue) · UDP \($0)" }
        let proxies = transport.ports.enumerated().map { index, port -> [String: Any] in
            var value = node
            value["name"] = names[index]
            value["port"] = port
            return value
        }
        let dns: [String: Any] = ["enable": true, "nameserver": ["https://1.1.1.1/dns-query#WARP"]]
        let group: [String: Any] = ["name": "WARP", "type": "select", "proxies": names]
        let document: [String: Any] = ["proxies": proxies, "rules": ["MATCH,WARP"], "proxy-groups": [group], "dns": dns]
        let data = try JSONSerialization.data(withJSONObject: document, options: [.sortedKeys, .withoutEscapingSlashes])
        return try NimboFullConfiguration(data: data, source: nil, title: "WARP · " + transport.rawValue)
    }
}
