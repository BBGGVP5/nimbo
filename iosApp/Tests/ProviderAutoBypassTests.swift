import Foundation

// Executed with production staging by test-ios-reconnect.py on macOS.
enum ProviderAutoBypassTests {
    static func run() throws {
        func node(_ name: String, id: String = "auto", native: Bool = false) -> NimboSubscriptionServer {
            NimboSubscriptionServer(id: id, name: name, protocol: "vless",
                host: "example.invalid", port: 443, transport: "tcp", security: "reality",
                rawConfiguration: native ? #"{"outbounds":[{"tag":"provider","protocol":"vless"}]}"#
                    : "vless://fixture@example.invalid:443#\(id)", isNativeXrayJson: native)
        }
        let auto = node("✨ Авто · Обход #3 🌐")
        for name in [auto.name, "АВТО · ОБХОД #1", "Авто — Обход #2", "Автобалансер Nimbo", "leastPing"] {
            precondition(NimboStagingPayload.isAutoBalancer(node(name)))
        }
        for name in ["Обход #3", "Автономный обход", "Автобус", "Автострада", "US VLESS"] {
            precondition(!NimboStagingPayload.isAutoBalancer(node(name)))
        }
        let first = node("Обход #1", id: "one")
        let second = node("Обход #2", id: "two")
        let profile = NimboSubscriptionProfile(parserRevision: 1, title: "Fixture", source: nil,
            format: "links", servers: [auto, first, second, node("✨ Авто · Обход #4", id: "other-auto")], diagnosticCode: nil)
        let data = NimboStagingPayload.make(for: auto, in: profile)
        let payload = try JSONSerialization.jsonObject(with: data) as! [String: Any]
        precondition((payload["nimbo"] as? [String: Bool])?["balancer"] == true)
        precondition(payload["shareLinks"] as? [String] == [first.rawConfiguration, second.rawConfiguration],
                     "Provider placeholders must not enter their own candidate pool")
        precondition(NimboStagingPayload.make(for: first, in: profile) == Data(first.rawConfiguration.utf8))
        let native = node(auto.name, native: true)
        precondition(NimboStagingPayload.make(for: native, in: profile) == Data(native.rawConfiguration.utf8),
                     "Complete provider routing must be preserved")
        print("PASS: provider auto bypass recognition, candidate exclusion, individual/native preservation")
    }
}
