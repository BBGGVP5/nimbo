import Foundation
import CryptoKit
import Network
import NetworkExtension

final class PacketTunnelProvider: NEPacketTunnelProvider {
    private let lifecycleQueue = DispatchQueue(label: "com.nimbo.packet-tunnel.lifecycle")
    private let core = LibXrayBridge()
    private let awg = AmneziaWGBridge()
    private let naive = NaiveProxyBridge()
    private let trustTunnel = TrustTunnelBridge()
    private let mihomo = MihomoPacketBridge()
    private var previousPathInterfaces: Set<String>?
    private var lifecycleGeneration: UInt64 = 0
    private var starting = false
    private var started = false
    private var activeAdBlockingEnabled: Bool?
    /// Сколько исходящих в текущей конфигурации.
    ///
    /// Сама конфигурация здесь не хранится: её JSON занимает сотни килобайт, а
    /// после запуска ядра нужен только этот счётчик — при пределе памяти
    /// расширения такую разницу видно.
    private var outboundCount = 0
    // Всё, что нужно, чтобы поднять ядро заново без пересборки конфига.
    private var lastCoreConfiguration: String?
    private var lastTunnelDescriptor: Int32?
    private var lastAssetDirectory: String?
    private var coreRestarts = 0
    private static let maximumCoreRestarts = 5
    /// Имя utun, который выдала система: по нему считаются байты туннеля.
    private var tunnelInterfaceName: String?
    /// Проверка, жив ли ещё процесс ядра.
    private var watchdog: DispatchSourceTimer?
    /// Сколько проверок подряд ядро промолчало.
    private var watchdogMisses = 0
    /// Наблюдение за сетью: смена Wi-Fi на сотовую и обратно.
    private var pathMonitor: NWPathMonitor?
    /// Была ли сеть доступна при прошлой проверке.
    private var networkWasSatisfied = true
    private var pingRoute: NimboPingRoute?
    private var pingServerID = ""
    private var pingTasks: [String: Task<Void, Never>] = [:]
    private var pingGeneration: UInt64 = 0

    override func startTunnel(
        options: [String: NSObject]?,
        completionHandler: @escaping (Error?) -> Void
    ) {
        lifecycleQueue.async { [weak self] in
            guard let self else {
                completionHandler(PacketTunnelError.providerUnavailable)
                return
            }
            guard !self.starting, !self.started else {
                completionHandler(nil)
                return
            }
            self.lifecycleGeneration &+= 1
            self.cancelPings()
            self.clearRetainedStartupState()
            let generation = self.lifecycleGeneration
            self.starting = true

            Task {
                do {
                    try await self.startTunnelInternal(generation: generation)
                    self.lifecycleQueue.async {
                        guard generation == self.lifecycleGeneration else {
                            completionHandler(PacketTunnelError.startCancelled)
                            return
                        }
                        self.starting = false
                        self.started = true
                        self.startWatchdog()
                        self.startPathMonitor()
                        completionHandler(nil)
                    }
                } catch {
                    self.lifecycleQueue.async {
                        // A cancelled start must not stop a newer generation.
                        guard generation == self.lifecycleGeneration else {
                            completionHandler(PacketTunnelError.startCancelled)
                            return
                        }
                        if (try? self.core.isRunning()) == true { try? self.core.stop() }
                        self.awg.close()
                        self.naive.close()
                        self.trustTunnel.close()
                        self.mihomo.stop()
                        self.starting = false
                        self.started = false
                        self.clearRetainedStartupState()
                        completionHandler(Self.transportableError(error))
                    }
                }
            }
        }
    }

    override func stopTunnel(
        with reason: NEProviderStopReason,
        completionHandler: @escaping () -> Void
    ) {
        mihomo.cancelPendingStart()
        lifecycleQueue.async { [weak self] in
            guard let self else {
                completionHandler()
                return
            }
            self.lifecycleGeneration &+= 1
            self.cancelPings()
            self.stopWatchdog()
            self.stopPathMonitor()
            let stopError: Error?
            do {
                if (try? self.core.isRunning()) == true { try self.core.stop() }
                stopError = nil
            } catch {
                stopError = error
            }
            self.awg.close()
            self.naive.close()
            self.trustTunnel.close()
            self.mihomo.stop()
            self.starting = false
            self.started = false
            self.clearRetainedStartupState()

            Task {
                await NimboDiagnostics.shared.record(
                    stopError == nil ? .info : .warning,
                    stage: .stop,
                    code: stopError == nil ? "IOS_PACKET_TUNNEL_STOP" : "IOS_PACKET_TUNNEL_STOP_FAILED",
                    message: stopError.map { NimboRedactor.redact($0.localizedDescription) }
                        ?? "Packet Tunnel остановлено",
                    metadata: ["reason": "\(reason.rawValue)"]
                )
                completionHandler()
            }
        }
    }

    override func handleAppMessage(
        _ messageData: Data,
        completionHandler: ((Data?) -> Void)? = nil
    ) {
        if let request = (try? JSONSerialization.jsonObject(with: messageData)) as? [String: Any],
           request["command"] as? String == "cancelMihomoProbe" {
            let cancelled = (request["requestID"] as? String).flatMap { id in
                (request["sourceSHA256"] as? String).map { self.mihomo.cancelProbe(id, sourceHash: $0) }
            } ?? false
            completionHandler?(Self.responseData(["ok": cancelled]))
            return
        }
        lifecycleQueue.async { [weak self] in
            guard let self else {
                completionHandler?(Self.responseData(["ok": false, "error": "provider unavailable"]))
                return
            }
            let request = (try? JSONSerialization.jsonObject(with: messageData)) as? [String: Any]
            let command = request?["command"] as? String ?? "status"
            switch command {
            case "nimboPing", "httpPing":
                self.handlePing(request ?? [:], completion: completionHandler)
            case "cancelNimboPing":
                if let id = request?["requestID"] as? String { self.pingTasks.removeValue(forKey: id)?.cancel() }
                completionHandler?(Self.responseData(["ok": true]))
            case "status":
                let running = self.mihomo.isConfigured ? self.mihomo.isRunning : (((try? self.core.isRunning()) ?? false) && (!self.naive.isConfigured || self.naive.isRunning) && (!self.trustTunnel.isConfigured || self.trustTunnel.isRunning))
                let version = self.mihomo.isConfigured ? "Mihomo v1.19.36" : self.awg.isConfigured ? "AmneziaWG \(NimboAWGConfiguration.version)" : self.naive.isConfigured ? "NaiveProxy \(NaiveProxyBridge.version)" : self.trustTunnel.isConfigured ? "TrustTunnel \(TrustTunnelBridge.version)" : ((try? self.core.version()) ?? "unknown")
                completionHandler?(Self.responseData([
                    "ok": true,
                    "running": running,
                    "version": version,
                    "outbounds": self.outboundCount
                ]))
            case "metrics":
                guard self.started else {
                    completionHandler?(Self.responseData(["ok": false]))
                    return
                }
                // Счётчики берём у своего интерфейса: приложение видит все utun
                // и не может отличить наш от служебного.
                if self.mihomo.isConfigured {
                    let counters = self.mihomo.counters
                    var response: [String: Any] = ["ok": true, "received": counters.received,
                        "sent": counters.sent, "generation": self.lifecycleGeneration,
                        "memoryMb": NimboInterfaceCounters.memoryFootprintMb()]
                    // Optional, read-only and generation-checked. Old native bridges
                    // and transient failures never interfere with the packet pump.
                    if request?["includeTelemetry"] as? Bool == true,
                       let reply = try? self.mihomo.command("telemetry"),
                       let telemetry = NimboTrafficTelemetry.decode(reply["data"]) {
                        response["telemetry"] = telemetry.providerValue
                        response["activeAdBlockingEnabled"] = self.activeAdBlockingEnabled
                    }
                    completionHandler?(Self.responseData(response))
                    return
                }
                guard let counters = self.tunnelInterfaceName
                    .flatMap({ NimboInterfaceCounters.counters(interface: $0) }) else {
                    completionHandler?(Self.responseData(["ok": false]))
                    return
                }
                completionHandler?(Self.responseData([
                    "ok": true,
                    "received": counters.received,
                    "sent": counters.sent,
                    "generation": self.lifecycleGeneration,
                    "activeAdBlockingEnabled": self.activeAdBlockingEnabled.map { $0 as Any } ?? NSNull(),
                    // Предел памяти система ставит расширению, поэтому важна
                    // именно его занятая память, а не приложения.
                    "memoryMb": NimboInterfaceCounters.memoryFootprintMb()
                ]))
            case "mihomoSnapshot", "mihomoSelect", "mihomoDelay":
                guard self.started, self.mihomo.isConfigured else {
                    completionHandler?(Self.responseData(["ok": false, "error": "MIHOMO_NOT_RUNNING"]))
                    return
                }
                do {
                    let status = try self.mihomo.command("status")["data"] as? [String: Any]
                    guard let sourceHash = status?["sourceSHA256"] as? String,
                          request?["sourceSHA256"] as? String == sourceHash else {
                        throw MihomoPacketError.native("STALE_SOURCE")
                    }
                    let operation = command == "mihomoSnapshot" ? "snapshot" : command == "mihomoSelect" ? "select" :
                        (request?["httpMethod"] as? String == "GET" ? "nimboDelay" : "delay")
                    var fields: [String: Any] = [:]
                    for key in ["group", "name", "url", "timeoutMs", "expectedStatus"] {
                        fields[key] = request?[key]
                    }
                    guard let requestID = request?["requestID"] as? String, UUID(uuidString: requestID) != nil else {
                        throw MihomoPacketError.native("INVALID_REQUEST_ID")
                    }
                    let reply = try self.mihomo.command(operation, fields: fields, requestID: requestID)
                    completionHandler?(Self.responseData(["ok": true, "sourceSHA256": sourceHash, "reply": reply]))
                } catch {
                    completionHandler?(Self.responseData(["ok": false, "error": NimboRedactor.redact(error.localizedDescription)]))
                }
            case "awgStats":
                completionHandler?(Self.responseData(
                    (try? self.awg.stats()) ?? ["ok": false, "error": "IOS_AWG_STATS_FAILED"]
                ))
            case "diagnostics":
                let running = self.mihomo.isConfigured ? self.mihomo.isRunning : (((try? self.core.isRunning()) ?? false) && (!self.naive.isConfigured || self.naive.isRunning) && (!self.trustTunnel.isConfigured || self.trustTunnel.isRunning))
                let version = self.mihomo.isConfigured ? "Mihomo v1.19.36" : self.awg.isConfigured ? "AmneziaWG \(NimboAWGConfiguration.version)" : self.naive.isConfigured ? "NaiveProxy \(NaiveProxyBridge.version)" : self.trustTunnel.isConfigured ? "TrustTunnel \(TrustTunnelBridge.version)" : ((try? self.core.version()) ?? "unknown")
                let outboundCount = self.outboundCount
                Task {
                    let records = (try? await NimboDiagnostics.shared.recentRecordsData(maxBytes: 384 * 1_024)) ?? Data()
                    completionHandler?(Self.responseData([
                        "ok": true,
                        "running": running,
                        "version": version,
                        "outbounds": outboundCount,
                        "records": String(decoding: records, as: UTF8.self)
                    ]))
                }
            default:
                completionHandler?(Self.responseData(["ok": false, "error": "unsupported command"]))
            }
        }
    }

    /// Наблюдение за ядром.
    ///
    /// Раньше сторож при первой же неудачной проверке отменял туннель. Но
    /// «не ответило» и «остановилось» — разные вещи: вызов к ядру может
    /// не пройти на секунду, а туннель при этом жив. Из-за этого рабочее
    /// соединение обрывалось на ровном месте, поэтому сторож только пишет в
    /// диагностику, и лишь после трёх молчаливых проверок подряд.
    private func startWatchdog() {
        stopWatchdog()
        watchdogMisses = 0
        let timer = DispatchSource.makeTimerSource(queue: lifecycleQueue)
        timer.schedule(deadline: .now() + 60, repeating: 60, leeway: .seconds(15))
        timer.setEventHandler { [weak self] in
            guard let self, self.started, !self.starting else { return }
            if self.mihomo.isConfigured {
                if self.mihomo.isRunning { self.watchdogMisses = 0; return }
                self.watchdogMisses += 1
                if self.watchdogMisses >= 3 {
                    self.failActiveTunnel(MihomoPacketError.packetFlow)
                }
                return
            }
            let awgHealthy = !self.awg.isConfigured || self.awg.suspended ||
                ((try? self.awg.stats())?["running"] as? Bool == true)
            if (try? self.core.isRunning()) == true, awgHealthy, (!self.naive.isConfigured || self.naive.isRunning) && (!self.trustTunnel.isConfigured || self.trustTunnel.isRunning) {
                self.watchdogMisses = 0
                return
            }
            self.watchdogMisses += 1
            guard self.watchdogMisses >= 3 else { return }
            self.stopWatchdog()
            if self.naive.isConfigured, !self.naive.isRunning {
                self.failActiveTunnel(NimboNaiveError.runtimeFailure)
                return
            }
            if self.trustTunnel.isConfigured, !self.trustTunnel.isRunning {
                self.failActiveTunnel(NimboTrustTunnelError.runtimeFailure)
                return
            }
            if self.awg.isConfigured {
                self.failActiveTunnel(NimboAWGError.runtimeFailure)
                return
            }
            Task {
                await NimboDiagnostics.shared.record(
                    .warning,
                    stage: .coreLoad,
                    code: "IOS_XRAY_SILENT",
                    message: "VPN-ядро не отвечает на проверки состояния"
                )
            }
            // Прежде здесь всё заканчивалось записью в диагностику: сторож
            // выключал себя, а туннель оставался поднятым и нерабочим.
            if self.restartCore() {
                self.watchdogMisses = 0
                self.startWatchdog()
            } else {
                self.failActiveTunnel(PacketTunnelError.coreStoppedUnexpectedly)
            }
        }
        timer.resume()
        watchdog = timer
    }

    private func stopWatchdog() {
        watchdog?.cancel()
        watchdog = nil
    }

    /// Смена сети — обычное дело для телефона: Wi-Fi дома, сотовая на улице.
    ///
    /// AWG пересоздаёт внешние UDP-сокеты на новом физическом пути;
    /// системный TUN остаётся тем же на протяжении всей VPN-сессии.
    private func startPathMonitor() {
        stopPathMonitor()
        let monitor = NWPathMonitor()
        monitor.pathUpdateHandler = { [weak self] path in
            guard let self else { return }
            self.lifecycleQueue.async {
                self.handleNetworkPath(path)
            }
        }
        monitor.start(queue: lifecycleQueue)
        pathMonitor = monitor
    }

    private func stopPathMonitor() {
        pathMonitor?.cancel()
        pathMonitor = nil
        previousPathInterfaces = nil
    }

    private func handleNetworkPath(_ path: Network.NWPath) {
        guard started, !starting else { return }
        let satisfied = path.status == .satisfied
        let returned = satisfied && !networkWasSatisfied
        networkWasSatisfied = satisfied
        let interfaces = Set(path.availableInterfaces.filter { path.usesInterfaceType($0.type) }.map(\.name))
        let changed = previousPathInterfaces.map { $0 != interfaces } ?? false
        previousPathInterfaces = interfaces
        if !satisfied || returned || changed { invalidatePingSamples() }

        if naive.isConfigured, satisfied, returned || changed { naive.networkChanged() }
        if trustTunnel.isConfigured, satisfied, returned || changed { trustTunnel.networkChanged() }
        if mihomo.isConfigured { return } // Dedicated physical binder owns Mihomo path handoff.
        if awg.isConfigured {
            // Never reinstall network settings or replace Xray's TUN FD.
            // Extension-originated AWG UDP sockets use the underlying network,
            // like the existing Xray outbound sockets.
            if satisfied, !awg.suspended, returned || changed { restartAWG() }
            return
        }

        Task {
            await NimboDiagnostics.shared.record(
                .info,
                stage: .route,
                code: "IOS_NETWORK_PATH_CHANGED",
                message: satisfied ? "Сеть доступна" : "Сеть недоступна",
                metadata: [
                    "wifi": path.usesInterfaceType(Network.NWInterface.InterfaceType.wifi) ? "да" : "нет",
                    "cellular": path.usesInterfaceType(Network.NWInterface.InterfaceType.cellular) ? "да" : "нет",
                    "expensive": path.isExpensive ? "да" : "нет"
                ]
            )
        }

        // Xray creates fresh outbound sockets itself. Reapplying settings here
        // would leave its active TUN reader with a stale system descriptor.
    }

    override func sleep(completionHandler: @escaping () -> Void) {
        mihomo.cancelLiveProbe()
        lifecycleQueue.async {
            self.invalidatePingSamples()
            self.naive.networkChanged()
            self.trustTunnel.networkChanged()
            if self.awg.isConfigured { self.awg.suspend() }
            completionHandler()
        }
    }

    override func wake() {
        mihomo.cancelLiveProbe()
        lifecycleQueue.async { [weak self] in
            guard let self, self.started else { return }
            self.naive.networkChanged()
            self.trustTunnel.networkChanged()
            if self.awg.isConfigured {
                self.restartAWG()
                return
            }
            if self.mihomo.isConfigured {
                guard self.mihomo.isRunning else {
                    self.failActiveTunnel(MihomoPacketError.packetFlow); return
                }
                // A sleep/wake without interface-index change still retires
                // stale pools. No system routes or Internet probes are needed.
                do { _ = try self.mihomo.command("networkChanged") }
                catch { self.failActiveTunnel(MihomoPacketError.packetFlow) }
                return
            }
            guard (try? self.core.isRunning()) != true else { return }
            // Сразу после пробуждения ядро может не ответить, оставаясь живым.
            // Рвать из-за этого рабочее соединение нельзя, поэтому спрашиваем
            // ещё раз чуть погодя.
            let generation = self.lifecycleGeneration
            self.lifecycleQueue.asyncAfter(deadline: .now() + 3) {
                guard generation == self.lifecycleGeneration, self.started, !self.starting,
                      !self.mihomo.isConfigured, !self.awg.isConfigured,
                      (try? self.core.isRunning()) != true else { return }
                // Рвать туннель — крайняя мера: сначала пробуем поднять ядро
                // на том же конфиге, ради этого пробуждение и существует.
                if self.restartCore() { return }
                self.failActiveTunnel(PacketTunnelError.coreStoppedUnexpectedly)
            }
        }
    }

    /// Called only on lifecycleQueue. The server identity is frozen at core startup,
    /// so changing selection/preferences while connected cannot relabel a route sample.
    private func handlePing(_ request: [String: Any], completion: ((Data?) -> Void)?) {
        let method = request["command"] as? String == "nimboPing" ? "GET" : (request["method"] as? String ?? "")
        guard started, !starting, !reasserting, networkWasSatisfied,
              ["GET", "HEAD"].contains(method),
              (try? core.isRunning()) == true, !awg.suspended,
              let route = pingRoute, !pingServerID.isEmpty,
              let id = request["requestID"] as? String, UUID(uuidString: id) != nil,
              pingTasks.isEmpty,
              let rawURL = request["url"] as? String, let url = NimboPingPolicy.checkedURL(rawURL),
              let targets = request["serverIDs"] as? [String], targets.contains(pingServerID),
              let milliseconds = request["timeoutMs"] as? Int else {
            completion?(Self.responseData(["ok": false, "latency": -1]))
            return
        }
        let generation = pingGeneration
        let serverID = pingServerID
        pingTasks[id] = Task {
            let value = await NimboHTTPProbe.measure(url: url, method: method,
                                                     timeout: NimboPingPolicy.timeout(milliseconds: milliseconds), socks: route.socks)
            self.lifecycleQueue.async {
                let pending = self.pingTasks.removeValue(forKey: id) != nil
                let valid = pending && generation == self.pingGeneration && self.started && !self.starting &&
                    !self.reasserting && self.networkWasSatisfied && !self.awg.suspended &&
                    (try? self.core.isRunning()) == true && self.pingServerID == serverID
                completion?(Self.responseData(["ok": valid && value >= 0, "serverID": serverID,
                                               "latency": valid ? value : -1]))
            }
        }
    }

    private func cancelPings() {
        invalidatePingSamples()
        pingRoute = nil
        pingServerID = ""
    }

    private func invalidatePingSamples() {
        pingGeneration &+= 1
        for task in pingTasks.values { task.cancel() }
        pingTasks.removeAll()
    }

    private func clearRetainedStartupState() {
        activeAdBlockingEnabled = nil
        lastCoreConfiguration = nil
        lastTunnelDescriptor = nil
        lastAssetDirectory = nil
        tunnelInterfaceName = nil
        outboundCount = 0
        coreRestarts = 0
        networkWasSatisfied = true
    }

    /// Lifecycle queue only. Cancel ownership first so a queued wake/pump callback
    /// cannot act on a new session. Release source/FD references after core join.
    private func failActiveTunnel(_ error: Error) {
        lifecycleGeneration &+= 1
        mihomo.cancelPendingStart()
        cancelPings()
        stopWatchdog()
        stopPathMonitor()
        try? core.stop()
        awg.close()
        naive.close()
        trustTunnel.close()
        mihomo.stop()
        starting = false
        started = false
        clearRetainedStartupState()
        cancelTunnelWithError(error)
    }

    /// Поднимает ядро на последнем подготовленном конфиге.
    ///
    /// iOS выгружает и будит расширение постоянно, и ядро переживает это не
    /// всегда. Раньше исход был один из двух, и оба плохие: после пробуждения
    /// туннель рвался, а по сторожу оставался «подключённым», но мёртвым.
    /// Число попыток ограничено — если ядро не встаёт, дальше уже сеть или
    /// сам узел, и бесконечный цикл только жжёт батарею.
    @discardableResult
    private func restartCore() -> Bool {
        guard let configuration = lastCoreConfiguration,
              coreRestarts < Self.maximumCoreRestarts else { return false }
        coreRestarts += 1

        if (try? core.isRunning()) == true { try? core.stop() }
        do {
            // Дескриптор туннеля живёт в окружении процесса: после выгрузки
            // расширения его надо поставить заново, иначе ядро поднимется в
            // пустоту.
            if let descriptor = lastTunnelDescriptor, let assets = lastAssetDirectory {
                try core.configureRuntimeEnvironment(
                    tunnelFileDescriptor: descriptor,
                    assetDirectory: assets
                )
            }
            try core.run(configurationJSON: configuration)
            return (try? core.isRunning()) == true
        } catch {
            return false
        }
    }

    private func restartAWG() {
        guard started, !starting else { return }
        invalidatePingSamples()
        do {
            guard try core.isRunning() else { throw PacketTunnelError.coreStoppedUnexpectedly }
            try awg.restart()
        } catch {
            // Close both cores on failure; iOS can create a new provider via
            // the existing on-demand policy, with a fresh TUN descriptor.
            failActiveTunnel(NimboAWGError.runtimeFailure)
        }
    }

    private func startTunnelInternal(generation: UInt64) async throws {
        await NimboDiagnostics.shared.record(
            .info,
            stage: .tunnelStart,
            code: "IOS_PACKET_TUNNEL_START",
            message: "Packet Tunnel extension запущено"
        )

        guard let tunnelProtocol = protocolConfiguration as? NETunnelProviderProtocol,
              let data = tunnelProtocol.providerConfiguration?["configData"] as? Data,
              !data.isEmpty else {
            throw await recorded(PacketTunnelError.missingConfiguration, stage: .config, code: "IOS_PACKET_TUNNEL_CONFIG_MISSING")
        }

        // Every entry point (app, widget, system quick start/on-demand) must pass
        // admission before routes/DNS or native runtime state are changed.
        let engine = try NimboCoreAdmission.validate(
            preference: tunnelProtocol.providerConfiguration?[NimboCorePreference.providerKey],
            data: data,
            declaredEngine: tunnelProtocol.providerConfiguration?[NimboCorePreference.profileEngineKey]
        )

        let routingOptions = NimboRoutingOptions(
            providerValue: (protocolConfiguration as? NETunnelProviderProtocol)?
                .providerConfiguration?["routing"]
        )
        if engine == .mihomo {
            try await startMihomo(generation: generation, data: data, options: routingOptions,
                gaming: tunnelProtocol.providerConfiguration?["gaming"] as? Bool ?? false,
                selections: tunnelProtocol.providerConfiguration?["mihomoSelections"] as? [String: String] ?? [:])
            return
        }
        XrayConfigurationBuilder.moduleRulesJSON =
            tunnelProtocol.providerConfiguration?["modules"] as? String ?? ""
        XrayConfigurationBuilder.gaming = tunnelProtocol.providerConfiguration?["gaming"] as? Bool ?? false
        XrayConfigurationBuilder.routingProfileJSON =
            tunnelProtocol.providerConfiguration?["routingProfile"] as? String ?? ""
        // Наборы geo видно в журнале: именно они упираются в предел памяти
        // расширения, и без записи причину падения приходится угадывать.
        await NimboDiagnostics.shared.record(
            .info,
            stage: .config,
            code: "IOS_ROUTING_PROFILE_LOADED",
            message: "Правила профиля маршрутизации получены",
            metadata: [
                "geo_sets": XrayConfigurationBuilder.routingGeoCodes().joined(separator: ",")
            ]
        )

        do {
            let awgConfiguration = try NimboAWGConfiguration.parseIfPresent(String(decoding: data, as: UTF8.self))
            try await ensureStartIsCurrent(generation)
            try await applyNetworkSettings(PacketTunnelNetwork.settings(options: routingOptions, awg: awgConfiguration, naiveDNS: engine == .naive))
            await NimboDiagnostics.shared.record(
                .info,
                stage: .route,
                code: "IOS_TUNNEL_NETWORK_SETTINGS_APPLIED",
                message: "Системные IPv4/IPv6 маршруты и DNS применены"
            )
        } catch {
            throw await recorded(error, stage: .route, code: "IOS_TUNNEL_NETWORK_SETTINGS_FAILED")
        }
        try await ensureStartIsCurrent(generation)

        guard let descriptorInfo = PacketTunnelNetwork.utunDescriptorInfo() else {
            throw await recorded(PacketTunnelError.utunUnavailable, stage: .route, code: "IOS_UTUN_FD_NOT_FOUND")
        }

        // Имя интерфейса нужно позже для счётчиков: искать его повторно
        // бессмысленно, а угадывать по адресу — ошибочно.
        tunnelInterfaceName = descriptorInfo.interfaceName
        guard let assets = Bundle.main.resourceURL?.path,
              FileManager.default.fileExists(atPath: "\(assets)/geoip.dat"),
              FileManager.default.fileExists(atPath: "\(assets)/geosite.dat") else {
            throw await recorded(PacketTunnelError.geoDataMissing, stage: .coreLoad, code: "IOS_GEO_DATA_MISSING")
        }

        do {
            let startup = try await runCore(
                generation: generation,
                sourceData: data,
                pingServerID: tunnelProtocol.providerConfiguration?["pingServerID"] as? String ?? "",
                descriptor: descriptorInfo.descriptor,
                interfaceName: descriptorInfo.interfaceName,
                assetDirectory: assets,
                options: routingOptions
            )

            await NimboDiagnostics.shared.record(
                .info,
                stage: .coreLoad,
                code: "IOS_XRAY_STARTED",
                message: "VPN-ядро запущено",
                metadata: [
                    "core": startup.coreVersion,
                    "outbounds": "\(startup.outboundCount)",
                    "tun_fd": "available",
                    "tun_interface": descriptorInfo.interfaceName
                ]
            )
        } catch {
            throw await recorded(error, stage: .coreLoad, code: "IOS_XRAY_START_FAILED")
        }
    }

    private func startMihomo(generation: UInt64, data: Data, options: NimboRoutingOptions, gaming: Bool,
                             selections: [String: String]) async throws {
        let binding = try await withCheckedThrowingContinuation { (continuation: CheckedContinuation<MihomoPhysicalBinding, Error>) in
            lifecycleQueue.async {
                guard self.lifecycleGeneration == generation, self.starting else {
                    continuation.resume(throwing: PacketTunnelError.startCancelled); return
                }
                self.mihomo.onFailure = { [weak self] in
                    guard let self else { return }
                    self.lifecycleQueue.async {
                        guard self.lifecycleGeneration == generation else { return }
                        self.failActiveTunnel(MihomoPacketError.packetFlow)
                    }
                }
                let binding = self.mihomo.prepareBinding { [weak self] in
                    guard let self else { return }
                    self.lifecycleQueue.async {
                        guard self.lifecycleGeneration == generation, self.started, self.mihomo.isConfigured else { return }
                        self.invalidatePingSamples()
                        // Close stale native sockets/DNS pools; fresh packets use
                        // the binder's new physical interface, not the old utun.
                        do { _ = try self.mihomo.command("networkChanged") }
                        catch { self.failActiveTunnel(MihomoPacketError.packetFlow) }
                    }
                }
                continuation.resume(returning: binding)
            }
        }
        for _ in 0..<100 {
            try await ensureStartIsCurrent(generation)
            if binding.isReady { break }
            try await Task.sleep(nanoseconds: 20_000_000)
        }
        guard binding.isReady else { throw MihomoPacketError.physicalPath }
        try await ensureStartIsCurrent(generation)
        try await applyNetworkSettings(PacketTunnelNetwork.mihomoSettings(options: options))
        try await ensureStartIsCurrent(generation)
        try await withCheckedThrowingContinuation { (continuation: CheckedContinuation<Void, Error>) in
            lifecycleQueue.async {
                guard self.lifecycleGeneration == generation, self.starting else {
                    continuation.resume(throwing: PacketTunnelError.startCancelled); return
                }
                do {
                    // Source-specific native caches prevent another subscription's
                    // restored group choices/fake IP map from becoming authoritative.
                    let hash = SHA256.hash(data: data).map { String(format: "%02x", $0) }.joined()
                    let directory = try FileManager.default.url(for: .cachesDirectory, in: .userDomainMask,
                        appropriateFor: nil, create: true).appendingPathComponent("Mihomo/" + hash, isDirectory: true)
                    try FileManager.default.createDirectory(at: directory, withIntermediateDirectories: true)
                    for (source, target) in [("geoip", "GeoIP.dat"), ("geosite", "GeoSite.dat")] {
                        guard let resource = Bundle.main.url(forResource: source, withExtension: "dat") else {
                            throw PacketTunnelError.geoDataMissing
                        }
                        let destination = directory.appendingPathComponent(target)
                        if !FileManager.default.fileExists(atPath: destination.path) {
                            try FileManager.default.copyItem(at: resource, to: destination)
                        }
                    }
                    try self.mihomo.start(source: data, directory: directory, flow: self.packetFlow, selections: selections,
                                          adBlocking: options.adBlockingEnabled, gaming: gaming)
                    guard self.mihomo.isRunning else { throw MihomoPacketError.packetFlow }
                    self.activeAdBlockingEnabled = options.adBlockingEnabled
                    self.outboundCount = 0; self.tunnelInterfaceName = nil
                    continuation.resume(returning: ())
                } catch { self.mihomo.stop(); continuation.resume(throwing: error) }
            }
        }
        await NimboDiagnostics.shared.record(.info, stage: .coreLoad, code: "IOS_MIHOMO_PACKET_FLOW_STARTED",
            message: "Mihomo запущено через системный пакетный туннель")
    }

    private func ensureStartIsCurrent(_ generation: UInt64) async throws {
        try await withCheckedThrowingContinuation { (continuation: CheckedContinuation<Void, Error>) in
            lifecycleQueue.async {
                guard generation == self.lifecycleGeneration, self.starting else {
                    continuation.resume(throwing: PacketTunnelError.startCancelled)
                    return
                }
                continuation.resume(returning: ())
            }
        }
    }

    private func runCore(
        generation: UInt64,
        sourceData: Data,
        pingServerID: String,
        descriptor: Int32,
        interfaceName: String,
        assetDirectory: String,
        options: NimboRoutingOptions
    ) async throws -> CoreStartupResult {
        try await withCheckedThrowingContinuation { (continuation: CheckedContinuation<CoreStartupResult, Error>) in
            lifecycleQueue.async {
                guard generation == self.lifecycleGeneration, self.starting else {
                    continuation.resume(throwing: PacketTunnelError.startCancelled)
                    return
                }
                do {
                    self.cancelPings()
                    if (try? self.core.isRunning()) == true { try self.core.stop() }
                    self.awg.close()
                    self.naive.close()
                    self.trustTunnel.close()
                    try self.core.configureRuntimeEnvironment(
                        tunnelFileDescriptor: descriptor,
                        assetDirectory: assetDirectory
                    )
                    let awgConfiguration = try NimboAWGConfiguration.parseIfPresent(String(decoding: sourceData, as: UTF8.self))
                    let xraySource: Data
                    if let awgConfiguration {
                        xraySource = try self.awg.start(awgConfiguration)
                    } else if let naiveConfiguration = try NimboNaiveConfiguration.parseIfPresent(String(decoding: sourceData, as: UTF8.self)) {
                        xraySource = try self.naive.start(naiveConfiguration)
                    } else if let trustTunnelConfiguration = try NimboTrustTunnelConfiguration.parseIfPresent(String(decoding: sourceData, as: UTF8.self)) {
                        xraySource = try self.trustTunnel.start(trustTunnelConfiguration)
                    } else {
                        xraySource = sourceData
                    }
                    let candidatePingRoute = NimboPingRoute.make()
                    let configuration = try XrayConfigurationBuilder.prepare(
                        sourceData: xraySource,
                        tunnelFileDescriptor: descriptor,
                        tunnelInterfaceName: interfaceName,
                        assetDirectory: assetDirectory,
                        options: options,
                        tunnelMTU: awgConfiguration?.mtu ?? PacketTunnelNetwork.mtu,
                        pingRoute: candidatePingRoute,
                        bridge: self.core,
                        naiveDNS: self.naive.isConfigured
                    )
                    try self.core.run(configurationJSON: configuration.json)
                    guard try self.core.isRunning() else { throw PacketTunnelError.coreDidNotStart }
                    self.lastCoreConfiguration = configuration.json
                    self.lastTunnelDescriptor = descriptor
                    self.lastAssetDirectory = assetDirectory
                    self.coreRestarts = 0
                    self.pingRoute = configuration.pingRouteVerified ? candidatePingRoute : nil
                    self.pingServerID = pingServerID
                    let xrayVersion = try self.core.version()
                    let coreVersion = self.naive.isConfigured ? "NaiveProxy \(NaiveProxyBridge.version) / Xray \(xrayVersion)"
                        : self.trustTunnel.isConfigured ? "TrustTunnel \(TrustTunnelBridge.version) / Xray \(xrayVersion)" : xrayVersion
                    self.outboundCount = configuration.outboundCount
                    self.activeAdBlockingEnabled = options.adBlockingEnabled
                    continuation.resume(returning: CoreStartupResult(
                        outboundCount: configuration.outboundCount,
                        coreVersion: coreVersion
                    ))
                } catch {
                    if (try? self.core.isRunning()) == true { try? self.core.stop() }
                    self.awg.close()
                    self.naive.close()
                    self.trustTunnel.close()
                    continuation.resume(throwing: error)
                }
            }
        }
    }

    private func applyNetworkSettings(_ settings: NEPacketTunnelNetworkSettings) async throws {
        try await withCheckedThrowingContinuation { (continuation: CheckedContinuation<Void, Error>) in
            setTunnelNetworkSettings(settings) { error in
                if let error { continuation.resume(throwing: error) }
                else { continuation.resume(returning: ()) }
            }
        }
    }

    /// Через границу процесса у NSError выживают только домен и код: userInfo
    /// с текстом до приложения не доезжает, а собственные записи расширения без
    /// App Group лежат в чужом контейнере и в выгрузку не попадают. Поэтому
    /// причину упаковываем прямо в домен — это единственный канал наружу.
    private static func transportableError(_ error: Error) -> NSError {
        let text = NimboRedactor.redact(
            (error as? LocalizedError)?.errorDescription ?? error.localizedDescription
        )
        let bridged = error as NSError
        return NSError(
            domain: "Nimbo: \(text.prefix(400))",
            code: bridged.code,
            userInfo: [NSLocalizedDescriptionKey: text]
        )
    }

    private func recorded(
        _ error: Error,
        stage: NimboDiagnosticStage,
        code: String
    ) async -> Error {
        await NimboDiagnostics.shared.record(
            .error,
            stage: stage,
            code: code,
            message: NimboRedactor.redact(error.localizedDescription)
        )
        return error
    }

    private static func responseData(_ object: [String: Any]) -> Data? {
        try? JSONSerialization.data(withJSONObject: object, options: [.sortedKeys])
    }
}

private struct CoreStartupResult {
    let outboundCount: Int
    let coreVersion: String
}

private enum PacketTunnelError: LocalizedError {
    case missingConfiguration
    case providerUnavailable
    case utunUnavailable
    case geoDataMissing
    case coreDidNotStart
    case coreStoppedUnexpectedly
    case startCancelled

    var errorDescription: String? {
        switch self {
        case .missingConfiguration:
            "Конфигурация VPN не передана расширению (IOS_PACKET_TUNNEL_CONFIG_MISSING)."
        case .providerUnavailable:
            "Расширение VPN недоступно (IOS_PACKET_TUNNEL_UNAVAILABLE)."
        case .utunUnavailable:
            "Не найден системный интерфейс iOS utun (IOS_UTUN_FD_NOT_FOUND)."
        case .geoDataMissing:
            "В расширении отсутствуют geoip.dat или geosite.dat (IOS_GEO_DATA_MISSING)."
        case .coreDidNotStart:
            "VPN-ядро не перешло в рабочее состояние (IOS_XRAY_NOT_RUNNING)."
        case .coreStoppedUnexpectedly:
            "VPN-ядро остановилось после пробуждения устройства (IOS_XRAY_STOPPED)."
        case .startCancelled:
            "Запуск VPN отменён новым системным событием (IOS_TUNNEL_START_CANCELLED)."
        }
    }
}
