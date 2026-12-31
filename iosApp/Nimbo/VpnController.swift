import Foundation
import NetworkExtension
import WidgetKit
// Правила модулей разбирает общий модуль: конфигурацию туннеля собирает он же.
import NimboShared

@MainActor
final class VpnController: ObservableObject {
    enum State: Equatable {
        case idle
        case preparing
        case connecting
        case connected
        case disconnecting
        case failed(code: String, message: String)
    }

    @Published private(set) var state: State = .idle {
        didSet { if oldValue != state { refreshLiveActivity() } }
    }
    @Published private(set) var manager: NETunnelProviderManager? {
        didSet {
            if oldValue !== manager {
                observationGate.invalidate()
                observedSystemStatus = nil
                observedConnectedDate = nil
            }
        }
    }
    private(set) var observedSystemStatus: NEVPNStatus?
    private(set) var observedConnectedDate: Date?
    private var observationGate = NimboVpnObservationGate()
    private var stopRequest = NimboVpnStopRequest()
    @Published private(set) var isSavingCorePreference = false
    @Published private(set) var isValidatingCore = false
    private static let preparationWorker = NimboCoreValidationWorker(label: "com.nimbo.core.preparation")
    private var coreValidationWorker: NimboCoreValidationWorker { Self.preparationWorker }
    @Published private(set) var switchingServerID: String?
    private var selectionIntent = UUID()
    private var isStartingConnection = false
    private var isRestoring = false
    private var stopTimedOut = false
    private var startTimeoutState: State?
    private var startCommandLease: NimboVpnCommandLease?
    private var isStagingConfiguration = false
    private var isSavingOnDemand = false

    /// Only observed NE state is published; a button press is not a connection.
    func refreshLiveActivity() {
        let phase: NimboLivePhase
        switch observedSystemStatus {
        case .connected?: phase = .connected
        case .connecting?: phase = .connecting
        case .reasserting?: phase = .recovering
        case .disconnecting?: phase = .disconnecting
        default: phase = .idle
        }
        NimboLiveActivityBridge.synchronize(phase)
    }

    /// Reconcile missed status notifications after returning from Settings/background.
    func refreshSystemStatus() {
        Task { await refreshObservedSystemStatus(force: true, reloadPreferences: true) }
    }

    /// Read-only system snapshots arrive on MainActor, but the native getters
    /// run off-main. Preference reloads replace stale NE connection objects.
    private func refreshObservedSystemStatus(force: Bool = false, reloadPreferences: Bool = false) async {
        synchronizeStatus() // Also runs the watchdog while a native read is pending.
        guard force || (!isStagingConfiguration && !isSavingOnDemand && !isRestoring && !startAttempt.isPreparing) else { return }
        guard let token = observationGate.begin(now: ProcessInfo.processInfo.systemUptime, force: force) else { return }
        let original = manager
        let canReload = reloadPreferences && !isStagingConfiguration && !isSavingOnDemand && !startAttempt.isPreparing
        do {
            let fresh: NETunnelProviderManager?
            if canReload { fresh = try await NimboTunnelControl.manager() }
            else { fresh = original }
            guard let fresh else {
                _ = observationGate.finish(token)
                return
            }
            let sample = await NimboVpnSystemCommands.snapshot(fresh.connection)
            guard observationGate.finish(token), original === manager else { return }
            guard force || (!isStagingConfiguration && !isSavingOnDemand && !startAttempt.isPreparing) else { return }
            manager = fresh
            observedSystemStatus = NEVPNStatus(rawValue: sample.rawStatus)
            observedConnectedDate = sample.connectedDate
            stopRequest.observe(rawStatus: sample.rawStatus)
            synchronizeStatus()
            refreshLiveActivity()
        } catch {
            _ = observationGate.finish(token)
        }
    }

    /// Called before any disconnect, profile selection, or NetworkExtension write.
    @discardableResult
    func validateCore(data: Data) async throws -> NimboCoreProfile {
        (try await validatePreparedProfile(data: data)).engine
    }

    private func prepareOffMain<T: Sendable>(_ work: @escaping @Sendable () throws -> T) async throws -> T {
        guard !NimboSubscriptionRepository.shared.isWorking else { throw NimboSubscriptionOperationGate.GateError.busy }
        guard !isValidatingCore, !isSavingCorePreference, !isStagingConfiguration, !isSavingOnDemand else {
            throw NimboCoreSelectionError.busy
        }
        isValidatingCore = true
        defer { isValidatingCore = false }
        let value = try await coreValidationWorker.perform(work)
        try Task.checkCancellation()
        guard !NimboSubscriptionRepository.shared.isWorking else { throw NimboSubscriptionOperationGate.GateError.busy }
        return value
    }

    private func readConnectionConfiguration(fallback: Data? = nil) async throws -> Data? {
        try await prepareOffMain { try NimboVpnProfilePreparation.configuration(fallback: fallback) }
    }

    private func validatePreparedProfile(data: Data) async throws -> NimboPreparedVpnProfile {
        let preference = try NimboCorePreference.decode(UserDefaults.standard.object(forKey: NimboCorePreference.defaultsKey))
        let adBlockingEnabled = NimboRoutingSettings.current.adBlockingEnabled
        let prepared = try await prepareOffMain {
            try NimboVpnProfilePreparation.prepare(data: data, preference: preference, adBlockingEnabled: adBlockingEnabled)
        }
        try requireCurrentPreparation(prepared)
        return prepared
    }

    private func requireCurrentPreparation(_ prepared: NimboPreparedVpnProfile) throws {
        try Task.checkCancellation()
        guard prepared.storeRevision == NimboConfigurationStore.shared.revision,
              prepared.adBlockingEnabled == NimboRoutingSettings.current.adBlockingEnabled,
              prepared.preference == (try NimboCorePreference.decode(UserDefaults.standard.object(forKey: NimboCorePreference.defaultsKey))) else {
            throw NimboFullConfigurationError.staleRefresh
        }
    }

    /// Saves the next-start choice only. The active provider receives no command.
    func setCorePreference(_ preference: NimboCorePreference) async throws {
        guard preference.isAvailable else { throw NimboCoreSelectionError.unavailable }
        guard !isValidatingCore, !isSavingCorePreference, !isStagingConfiguration, !isSavingOnDemand,
              state != .preparing, state != .connecting, state != .disconnecting else {
            throw NimboCoreSelectionError.busy
        }
        isSavingCorePreference = true
        defer { isSavingCorePreference = false }
        // There is no shared defaults entitlement: the saved protocol is the
        // transport for widget/system starts, even while the app is terminated.
        // Loading existing profiles does not create one or prompt for VPN access.
        let existing = try await NimboTunnelControl.manager()
        if let existing {
            guard let proto = existing.protocolConfiguration?.copy() as? NETunnelProviderProtocol else {
                throw VpnControllerError.managerUnavailable
            }
            var values = proto.providerConfiguration ?? [:]
            values[NimboCorePreference.providerKey] = preference.rawValue
            proto.providerConfiguration = values
            existing.protocolConfiguration = proto
            try await existing.saveToPreferences()
        }
        UserDefaults.standard.set(preference.rawValue, forKey: NimboCorePreference.defaultsKey)
    }

    private var statusObserver: NSObjectProtocol?
    /// Последний увиденный системный статус — для журнала переходов.
    private var lastKnownStatus: NEVPNStatus?
    /// Tracks request acceptance separately from observed NE startup progress.
    private var startAttempt = NimboVpnStartAttempt()
    /// Опрос статуса, пока состояние переходное.
    ///
    /// Уведомление `NEVPNStatusDidChange` приходит не всегда: смена статуса,
    /// случившаяся до загрузки менеджера, теряется, и экран остаётся с
    /// вращающейся кнопкой. Опрос закрывает эту дыру.
    private var statusPollTimer: Timer?
    /// Когда началось текущее переходное состояние: по нему считается предел
    /// ожидания.
    private var transitionStartedAt: Date?
    /// Когда был запрошен запуск: по времени до обрыва видно, «не поднялось
    /// расширение» (доли секунды) или «не удалось достучаться до сервера».
    private var startRequestedAt: Date?

    init() {
        statusObserver = NotificationCenter.default.addObserver(
            forName: .NEVPNStatusDidChange,
            object: nil,
            queue: .main
        ) { [weak self] notification in
            guard notification.object is NEVPNConnection else { return }
            Task { @MainActor in
                guard let self else { return }
                // Status notifications may refer to a replacement NE connection.
                // The reload filters the exact owned provider; foreign VPNs can
                // trigger a read, but can never supply Nimbo's displayed state.
                await self.refreshObservedSystemStatus(reloadPreferences: true)
            }
        }
    }

    deinit {
        if let statusObserver { NotificationCenter.default.removeObserver(statusObserver) }
    }

    /// App launch only observes the existing profile. Permission/staging belongs
    /// to an explicit setup or connect action, never a competing launch task.
    func restore() async {
        guard !isRestoring, !isStartingConnection, !isStagingConfiguration else { return }
        isRestoring = true
        defer { isRestoring = false }
        do {
            manager = try await NimboTunnelControl.manager()
            if manager != nil { await refreshObservedSystemStatus(force: true) }
        } catch {
            fail(code: "IOS_VPN_MANAGER_LOAD_FAILED", error: error)
        }
    }

    private func requireStoppedConnection() throws {
        guard manager != nil else { return }
        guard let status = observedSystemStatus else { throw NimboCoreSelectionError.busy }
        guard status == .disconnected || status == .invalid else {
            synchronizeStatus()
            throw NimboCoreSelectionError.busy
        }
    }

    func prepare() async {
        guard !isRestoring, !isStartingConnection, !isSavingCorePreference, !isStagingConfiguration, !isSavingOnDemand else { return }
        state = .preparing
        await NimboDiagnostics.shared.record(
            .info,
            stage: .permission,
            code: "IOS_VPN_PREPARE",
            message: "Подготовка системной конфигурации VPN",
            metadata: signingContractMetadata
        )
        // Подпись — первое, обо что разбивается запуск туннеля на чужом
        // сертификате, и увидеть её без Mac иначе нечем.
        await NimboDiagnostics.shared.record(
            NimboSigningReport.problem == nil ? .info : .warning,
            stage: .permission,
            code: "IOS_SIGNING_REPORT",
            message: NimboSigningReport.problem ?? "Подпись приложения и расширения выглядит пригодной",
            metadata: NimboSigningReport.summary
        )
        do {
            // Reopening the app must not validate a next-start preference against
            // an already running session or change that session's NE profile.
            let existing = try await NimboTunnelControl.manager()
            if let existing {
                manager = existing
                await refreshObservedSystemStatus(force: true)
                switch observedSystemStatus {
                case .connected, .connecting, .reasserting, .disconnecting:
                    manager = existing
                    synchronizeStatus()
                    return
                default: break
                }
            }
            let stored = try await readConnectionConfiguration()
            if let stored { try await validateCore(data: stored) }
            manager = try await loadOrCreateManager()
            if !hasStagedConfiguration, let stored {
                try await stageConfiguration(data: stored)
            }
            synchronizeStatus()
        } catch {
            fail(code: "IOS_VPN_MANAGER_LOAD_FAILED", error: error)
        }
    }

    func stageConfiguration(json: String) async throws {
        guard let data = json.data(using: .utf8) else {
            throw VpnControllerError.emptyConfiguration
        }
        try await stageConfiguration(data: data)
    }

    func stageConfiguration(data: Data, gaming: Bool = false) async throws {
        guard !data.isEmpty else { throw VpnControllerError.emptyConfiguration }
        guard data.count <= 15 * 1_024 * 1_024 else { throw VpnControllerError.configurationTooLarge }
        await refreshObservedSystemStatus(force: true)
        try requireStoppedConnection()
        let cancellation = startAttempt.cancellationGeneration
        let lease = startCommandLease
        let prepared = try await validatePreparedProfile(data: data)
        try requireCurrentPreparation(prepared)
        guard startAttempt.cancellationGeneration == cancellation, lease?.isActive != false else { throw CancellationError() }
        let profileEngine = prepared.engine
        let preference = prepared.preference
        guard !isSavingCorePreference, !isStagingConfiguration, !isSavingOnDemand else { throw NimboCoreSelectionError.busy }
        isStagingConfiguration = true
        defer { isStagingConfiguration = false }
        if manager == nil { manager = try await NimboTunnelControl.manager() }
        await refreshObservedSystemStatus(force: true)
        try requireStoppedConnection()
        try requireCurrentPreparation(prepared)
        guard startAttempt.cancellationGeneration == cancellation, lease?.isActive != false else { throw CancellationError() }
        if manager == nil { manager = try await loadOrCreateManager() }
        await refreshObservedSystemStatus(force: true)
        try requireStoppedConnection()
        guard let manager,
              let tunnelProtocol = manager.protocolConfiguration as? NETunnelProviderProtocol else {
            throw VpnControllerError.managerUnavailable
        }
        try requireCurrentPreparation(prepared)
        guard startAttempt.cancellationGeneration == cancellation, lease?.isActive != false else { throw CancellationError() }
        // Preserve NetworkExtension's physical-network exemption for sockets
        // created by the provider (including the encrypted AWG UDP endpoint).
        // The default IPv4/IPv6 routes still capture the device's app traffic.
        observationGate.invalidate()
        tunnelProtocol.includeAllNetworks = false
        tunnelProtocol.providerConfiguration = [
            "schema": 2,
            NimboOnDemandRules.providerKey: try JSONEncoder().encode(NimboOnDemandSettings.load()),
            "configData": data,
            "mihomoSelections": prepared.mihomoSelections,
            NimboCorePreference.providerKey: preference.rawValue,
            NimboCorePreference.profileEngineKey: profileEngine.rawValue,
            // Attribute only bytes that actually belong to the selected profile entry.
            "pingServerID": prepared.pingServerID ?? "",
            // Маршрутизация едет отдельным ключом: конфигурацию ядра она не
            // трогает, зато нужна расширению для системных настроек туннеля.
            "routing": NimboRoutingSettings.current.providerValue,
            // Правила пользовательских модулей. Разбирает их общий модуль на
            // Kotlin — расширение получает готовый массив, потому что общих
            // NSUserDefaults у приложения и расширения нет.
            "modules": IosComposeControllerKt.NimboIosModuleRulesJson(),
            "gaming": gaming,
            "routingProfile": gaming ? IosComposeControllerKt.NimboIosGamingRoutingProfileJson()
                                     : IosComposeControllerKt.NimboIosRoutingProfileJson()
        ]
        manager.protocolConfiguration = tunnelProtocol
        try await manager.saveToPreferences()
        try await manager.loadFromPreferences()
        await refreshObservedSystemStatus(force: true)
        await NimboDiagnostics.shared.record(
            .info,
            stage: .config,
            code: "IOS_CONFIG_STAGED",
            message: "Активная конфигурация безопасно передана Packet Tunnel",
            metadata: [
                "bytes": "\(data.count)",
                "schema": "2",
                "selected_server_id_present": prepared.pingServerID == nil ? "false" : "true"
            ]
        )
    }

    func clearConfiguration() async throws {
        guard !NimboSubscriptionRepository.shared.isWorking else { throw NimboSubscriptionOperationGate.GateError.busy }
        guard !isRestoring, !isStartingConnection, !isStagingConfiguration,
              !isSavingCorePreference, !isSavingOnDemand, switchingServerID == nil else {
            throw NimboCoreSelectionError.busy
        }
        isStagingConfiguration = true
        defer { isStagingConfiguration = false }
        if manager == nil { manager = try await NimboTunnelControl.manager() }
        // Nothing installed: deleting an imported profile must not ask for VPN permission.
        guard let manager else { return }
        await refreshObservedSystemStatus(force: true)
        if observedSystemStatus != .disconnected && observedSystemStatus != .invalid {
            await disconnect()
            let deadline = ProcessInfo.processInfo.systemUptime + 15
            while observedSystemStatus != .disconnected && observedSystemStatus != .invalid {
                try Task.checkCancellation()
                guard ProcessInfo.processInfo.systemUptime < deadline else { throw VpnControllerError.switchStopTimeout }
                try await Task.sleep(nanoseconds: 100_000_000)
                await refreshObservedSystemStatus()
            }
            synchronizeStatus()
        }
        try requireStoppedConnection()
        guard let tunnelProtocol = manager.protocolConfiguration?.copy() as? NETunnelProviderProtocol else {
            throw VpnControllerError.managerUnavailable
        }
        // Pause first; a save failure must preserve the imported configuration.
        try await setOnDemand(false, on: manager)
        try requireStoppedConnection()
        tunnelProtocol.providerConfiguration = ["schema": 2]
        manager.protocolConfiguration = tunnelProtocol
        try await manager.saveToPreferences()
        try await manager.loadFromPreferences()
    }

    func providerStatus() async throws -> [String: Any] {
        try await sendProviderCommand("status")
    }

    func providerDiagnostics() async throws -> Data {
        let response = try await sendProviderCommand("diagnostics")
        guard response["ok"] as? Bool == true,
              let records = response["records"] as? String else {
            throw VpnControllerError.providerMessageEmpty
        }
        let summary: [String: Any] = [
            "core_version": response["version"] as? String ?? "unknown",
            "core_running": response["running"] as? Bool ?? false,
            "outbounds": response["outbounds"] as? Int ?? 0
        ]
        var result = (try? JSONSerialization.data(withJSONObject: summary, options: [.prettyPrinted, .sortedKeys])) ?? Data()
        result.append(Data("\n\nPACKET TUNNEL EVENTS\n".utf8))
        result.append(Data(records.utf8))
        return result
    }

    private func sendProviderCommand(_ command: String, fields: [String: Any] = [:]) async throws -> [String: Any] {
        guard let session = manager?.connection as? NETunnelProviderSession else {
            throw VpnControllerError.managerUnavailable
        }
        var requestFields = fields
        requestFields["command"] = command
        let request = try JSONSerialization.data(withJSONObject: requestFields)
        let response: Data = try await withCheckedThrowingContinuation { (continuation: CheckedContinuation<Data, Error>) in
            do {
                try session.sendProviderMessage(request) { data in
                    if let data { continuation.resume(returning: data) }
                    else { continuation.resume(throwing: VpnControllerError.providerMessageEmpty) }
                }
            } catch {
                continuation.resume(throwing: error)
            }
        }
        guard let object = try JSONSerialization.jsonObject(with: response) as? [String: Any] else {
            throw VpnControllerError.providerMessageEmpty
        }
        return object
    }

    /// Показания туннеля: байты и занятая расширением память.
    ///
    /// Спрашиваем у самого расширения: приложение видит несколько utun и не
    /// может отличить наш от системного, а память расширения ему недоступна.
    func tunnelMetrics(includeTelemetry: Bool = false) async -> NimboTunnelReport? {
        guard case .connected = state else { return nil }
        let connectedAt = observedConnectedDate
        guard let response = try? await sendProviderCommand("metrics", fields: ["includeTelemetry": includeTelemetry]),
              case .connected = state, observedConnectedDate == connectedAt else { return nil }
        return NimboTunnelReport.decode(response)
    }

    func connect(selectionOwner: UUID? = nil, gaming: Bool = false) async {
        guard !NimboSubscriptionRepository.shared.isWorking else {
            fail(code: "IOS_SUBSCRIPTION_BUSY", error: NimboSubscriptionOperationGate.GateError.busy)
            return
        }
        guard !isRestoring, !isStartingConnection, switchingServerID == nil || selectionOwner == selectionIntent else { return }
        guard state != .connected, state != .connecting, state != .preparing,
              state != .disconnecting, !isSavingCorePreference, !isStagingConfiguration, !isSavingOnDemand else { return }
        isStartingConnection = true
        defer {
            isStartingConnection = false
            scheduleStatusPollIfNeeded()
        }
        let commandLease = NimboVpnCommandLease()
        startCommandLease = commandLease
        defer { if startCommandLease === commandLease { startCommandLease = nil } }
        let attempt = startAttempt.begin()
        let cancellation = startAttempt.cancellationGeneration
        startTimeoutState = nil
        statusPollTimer?.invalidate()
        statusPollTimer = nil
        transitionStartedAt = nil
        startRequestedAt = nil
        await recordConnectStep("ui_connecting_begin")
        guard startAttempt.isCurrent(attempt) else { return }
        state = .connecting
        scheduleStatusPollIfNeeded()
        await recordConnectStep("ui_connecting_published")
        do {
            // A stale UI timeout must never authorize rewriting a live/stopping
            // provider. Reconcile the real system state before any preference write.
            if manager == nil { manager = try await NimboTunnelControl.manager() }
            if let manager { try await manager.loadFromPreferences() }
            await refreshObservedSystemStatus(force: true)
            guard startAttempt.isCurrent(attempt) else { return }
            if let status = observedSystemStatus,
               status != .invalid && status != .disconnected {
                startAttempt.invalidate()
                synchronizeStatus()
                return
            }
            stopTimedOut = false
            await recordConnectStep("configuration_stage_begin")
            guard startAttempt.isCurrent(attempt) else { return }
            // Read the authoritative full document / selected entry off-main.
            // A rejected Mihomo preference must not create or rewrite a NE profile.
            let stagedFallback = (manager?.protocolConfiguration as? NETunnelProviderProtocol)?
                .providerConfiguration?["configData"] as? Data
            guard let configuration = try await readConnectionConfiguration(fallback: stagedFallback) else {
                throw VpnControllerError.missingConfiguration
            }
            guard startAttempt.isCurrent(attempt) else { return }
            try await stageConfiguration(data: configuration, gaming: gaming)
            await recordConnectStep("configuration_stage_returned")
            guard startAttempt.isCurrent(attempt) else { return }
            if manager == nil {
                let loaded = try await loadOrCreateManager()
                guard startAttempt.isCurrent(attempt) else { return }
                manager = loaded
            }
            guard let manager else { throw VpnControllerError.managerUnavailable }
            guard let tunnelProtocol = manager.protocolConfiguration as? NETunnelProviderProtocol,
                  let configuration = tunnelProtocol.providerConfiguration?["configData"] as? Data,
                  !configuration.isEmpty else {
                throw VpnControllerError.missingConfiguration
            }
            try NimboCoreAdmission.validate(
                preference: tunnelProtocol.providerConfiguration?[NimboCorePreference.providerKey],
                data: configuration,
                declaredEngine: tunnelProtocol.providerConfiguration?[NimboCorePreference.profileEngineKey]
            )
            state = .connecting
            await NimboDiagnostics.shared.record(.info, stage: .tunnelStart, code: "IOS_TUNNEL_START_REQUESTED", message: "Запуск Packet Tunnel запрошен пользователем")
            guard startAttempt.isCurrent(attempt) else { return }
            // Only a user opt-in may arm On Demand. The same admitted staged
            // profile is used by app, widget and subsequent system starts.
            await recordConnectStep("on_demand_save_begin")
            guard startAttempt.isCurrent(attempt) else { return }
            // Selecting another enterprise VPN disables our stored profile.
            // Explicit connect restores this owned profile before saving/reloading.
            manager.isEnabled = true
            try await NimboOnDemandRules.persist(NimboOnDemandSettings.load(), on: manager)
            await refreshObservedSystemStatus(force: true)
            await recordConnectStep("on_demand_save_returned")
            if !startAttempt.isCurrent(attempt) {
                // Success and a watchdog timeout also invalidate the attempt.
                // Only a real user stop should pause/stop this manager here.
                if startAttempt.cancellationGeneration != cancellation {
                    do { try await setOnDemand(false, on: manager) }
                    catch {
                        await NimboVpnSystemCommands.stop(manager.connection)
                        throw error
                    }
                    await NimboVpnSystemCommands.stop(manager.connection)
                }
                synchronizeStatus()
                return
            }
            guard manager.isEnabled else { throw NSError(domain: NEVPNErrorDomain, code: NEVPNError.Code.configurationDisabled.rawValue) }
            startAttempt.requestedStart(for: attempt)
            startRequestedAt = Date()
            transitionStartedAt = startRequestedAt
            // Arming On Demand may already have started the same tunnel.
            // Do not issue a second start or turn a working session into failure.
            switch observedSystemStatus {
            case .connected, .connecting, .reasserting:
                synchronizeStatus()
                return
            case .disconnecting: throw NimboCoreSelectionError.busy
            default: break
            }
            await recordConnectStep("system_start_begin")
            guard startAttempt.isCurrent(attempt) else { return }
            try await NimboVpnSystemCommands.start(manager.connection, lease: commandLease)
            await refreshObservedSystemStatus(force: true, reloadPreferences: true)
            await recordConnectStep("system_start_returned")
            // Статус мог смениться прямо сейчас: уведомления об этом может уже
            // не быть, поэтому спрашиваем сами.
            synchronizeStatus()
        } catch {
            guard startAttempt.isCurrent(attempt) else { return }
            startAttempt.invalidate()
            fail(code: "IOS_TUNNEL_START_FAILED", error: error)
            scheduleStatusPollIfNeeded()
        }
    }

    private func recordConnectStep(_ step: String) async {
        await NimboDiagnostics.shared.record(.debug, stage: .tunnelStart,
            code: "IOS_CONNECT_STEP", message: "Этап подключения VPN",
            metadata: ["step": step])
    }

    func disconnect(invalidateSelection: Bool = true) async {
        if invalidateSelection { selectionIntent = UUID() }
        // Осознанное отключение не должно выглядеть как сбой запуска.
        observationGate.invalidate()
        stopRequest.begin()
        startCommandLease?.invalidate()
        coreValidationWorker.cancelCurrent()
        startAttempt.cancel()
        startTimeoutState = nil
        transitionStartedAt = nil
        stopTimedOut = false
        state = .disconnecting
        scheduleStatusPollIfNeeded()
        // Менеджера может не быть: приложение перезапустили, а туннель поднят
        // системой. Без загрузки остановка не дошла бы до него, и кнопка
        // крутилась бы вечно.
        if manager == nil { manager = try? await NimboTunnelControl.manager() }
        // Stop is issued before the queued preference save, which can stall.
        if let manager { await NimboVpnSystemCommands.stop(manager.connection) }
        // Правило могло остаться от прежней версии: без снятия система
        // подняла бы туннель обратно через секунду, и кнопка выглядела бы
        // сломанной.
        if let manager {
            do { try await setOnDemand(false, on: manager) }
            catch {
                // A failed preferences save must not swallow the user's stop.
                await NimboVpnSystemCommands.stop(manager.connection)
                fail(code: "IOS_ON_DEMAND_PAUSE_FAILED", error: error)
                synchronizeStatus()
                return
            }
        }
        guard let manager else { stopRequest.observe(rawStatus: 1); state = .idle; return }
        await NimboVpnSystemCommands.stop(manager.connection)
        await refreshObservedSystemStatus(force: true, reloadPreferences: true)
        await NimboDiagnostics.shared.record(.info, stage: .stop, code: "IOS_TUNNEL_STOP_REQUESTED", message: "Остановка Packet Tunnel запрошена пользователем")
    }

    /// One owner for native rows and Compose actions. Never start until the old
    /// provider has actually stopped; manual disconnect revokes this intent.
    func selectServer(_ serverID: String, gaming: Bool = false) async throws -> (server: NimboSubscriptionServer, reconnecting: Bool) {
        guard switchingServerID == nil, !isStartingConnection, !isSavingCorePreference, !isStagingConfiguration,
              !isSavingOnDemand, state != .preparing, state != .disconnecting else {
            throw NimboCoreSelectionError.busy
        }
        guard let profile = try NimboSubscriptionRepository.shared.loadProfile(migratingLegacy: false),
              let candidate = serverID == NimboStagingPayload.automaticServerID
                ? NimboStagingPayload.automaticServer(in: profile)
                : profile.servers.first(where: { $0.id == serverID }) else {
            throw NimboSubscriptionRepositoryError.serverNotFound
        }
        let data = NimboStagingPayload.make(for: candidate, in: profile)
        // Incompatible selections must leave the current tunnel untouched.
        _ = try await validateCore(data: data)
        await refreshObservedSystemStatus(force: true)
        let wasActive = state == .connected || state == .connecting ||
            observedSystemStatus == .connected || observedSystemStatus == .connecting ||
            observedSystemStatus == .reasserting
        if wasActive, NimboConfigurationStore.shared.activeServerID == serverID, profile.selectedServer?.id == candidate.id,
           let proto = manager?.protocolConfiguration as? NETunnelProviderProtocol,
           (proto.providerConfiguration?["gaming"] as? Bool ?? false) == gaming,
           proto.providerConfiguration?["configData"] as? Data == data {
            return (candidate, false)
        }
        switchingServerID = serverID
        selectionIntent = UUID()
        let intent = selectionIntent
        defer { switchingServerID = nil }
        let selected = try await NimboProfileSelection.apply(
            validate: { _ = try await self.validateCore(data: data) },
            stop: {
                guard wasActive else { return }
                await self.disconnect(invalidateSelection: false)
                if case let .failed(_, message) = self.state { throw VpnControllerError.switchFailed(message) }
                guard self.manager != nil else { throw VpnControllerError.managerUnavailable }
                let deadline = ProcessInfo.processInfo.systemUptime + 15
                while let status = self.observedSystemStatus, status != .disconnected && status != .invalid {
                    guard self.selectionIntent == intent else { throw CancellationError() }
                    try Task.checkCancellation()
                    guard ProcessInfo.processInfo.systemUptime < deadline else { throw VpnControllerError.switchStopTimeout }
                    try await Task.sleep(nanoseconds: 100_000_000)
                    await self.refreshObservedSystemStatus()
                }
                self.synchronizeStatus()
            },
            persist: {
                guard self.selectionIntent == intent, !Task.isCancelled else { throw CancellationError() }
                return try NimboSubscriptionRepository.shared.select(serverID: serverID)
            },
            stage: { _ in try await self.stageConfiguration(data: data) },
            restart: {
                guard wasActive else { return }
                guard self.selectionIntent == intent, !Task.isCancelled else { throw CancellationError() }
                // connect publishes .connecting before its first suspension.
                await self.connect(selectionOwner: intent, gaming: gaming)
                if case let .failed(_, message) = self.state { throw VpnControllerError.switchFailed(message) }
                guard self.state == .connected || self.state == .connecting else { throw NimboCoreSelectionError.busy }
            }
        )
        return (selected, wasActive)
    }

    /// Reading settings never creates a VPN profile, saves NE preferences or
    /// enables paused rules. Recover the stored choice from the system profile.
    func loadOnDemandSettings() async throws -> (settings: NimboOnDemandSettings, armed: Bool) {
        let existing = try await NimboTunnelControl.manager()
        let proto = existing?.protocolConfiguration as? NETunnelProviderProtocol
        let settings = NimboOnDemandSettings.restored(
            local: UserDefaults.standard.data(forKey: NimboOnDemandSettings.preferenceKey),
            staged: proto?.providerConfiguration?[NimboOnDemandRules.providerKey] as? Data)
        return (settings, existing?.isOnDemandEnabled == true)
    }

    /// Explicit settings save can arm system starts. Never called on launch.
    func saveOnDemandSettings(_ candidate: NimboOnDemandSettings) async throws {
        guard !isSavingOnDemand, !isSavingCorePreference, !isStagingConfiguration,
              state != .preparing, state != .connecting, state != .disconnecting else {
            throw NimboCoreSelectionError.busy
        }
        let settings = try candidate.validated()
        isSavingOnDemand = true
        defer { isSavingOnDemand = false }
        guard let existing = try await NimboTunnelControl.manager() else {
            guard !settings.enabled else { throw VpnControllerError.missingConfiguration }
            UserDefaults.standard.set(try JSONEncoder().encode(settings),
                                      forKey: NimboOnDemandSettings.preferenceKey)
            return
        }
        guard let proto = existing.protocolConfiguration?.copy() as? NETunnelProviderProtocol else {
            throw VpnControllerError.managerUnavailable
        }
        if settings.enabled {
            guard let data = proto.providerConfiguration?["configData"] as? Data, !data.isEmpty else {
                throw VpnControllerError.missingConfiguration
            }
            try NimboCoreAdmission.validate(
                preference: proto.providerConfiguration?[NimboCorePreference.providerKey], data: data,
                declaredEngine: proto.providerConfiguration?[NimboCorePreference.profileEngineKey])
        }
        let encoded = try JSONEncoder().encode(settings)
        var values = proto.providerConfiguration ?? [:]
        values[NimboOnDemandRules.providerKey] = encoded
        proto.providerConfiguration = values
        existing.protocolConfiguration = proto
        existing.isEnabled = true
        try await NimboOnDemandRules.persist(settings, on: existing)
        UserDefaults.standard.set(encoded, forKey: NimboOnDemandSettings.preferenceKey)
        manager = existing
        await refreshObservedSystemStatus(force: true)
    }

    /// Manual stop pauses system rules, but preserves saved opt-in for resume.
    private func setOnDemand(_ enabled: Bool, on manager: NETunnelProviderManager) async throws {
        try await NimboOnDemandRules.persist(
            enabled ? NimboOnDemandSettings.load() : NimboOnDemandSettings(), on: manager)
    }

    private func loadOrCreateManager() async throws -> NETunnelProviderManager {
        let wanted = NimboConstants.packetTunnelBundleIdentifier
        let all = try await NETunnelProviderManager.loadAllFromPreferences()
        let existing = all.first {
            ($0.protocolConfiguration as? NETunnelProviderProtocol)?.providerBundleIdentifier == wanted
        }

        // Наши прежние записи, указывающие на другое расширение, удаляем:
        // конфигурация хранится в системе и переустановку приложения
        // переживает, а подключиться по ней уже нельзя.
        for stale in all where stale !== existing {
            let identifier = (stale.protocolConfiguration as? NETunnelProviderProtocol)?.providerBundleIdentifier
            guard let identifier,
                  identifier != wanted,
                  identifier.hasSuffix(".PacketTunnel") || stale.localizedDescription == "Nimbo" else {
                continue
            }
            try? await stale.removeFromPreferences()
            await NimboDiagnostics.shared.record(
                .warning,
                stage: .config,
                code: "IOS_VPN_STALE_PROFILE_REMOVED",
                message: "Удалена прежняя конфигурация VPN, указывавшая на другое расширение",
                metadata: ["previous": identifier, "current": wanted]
            )
        }

        let value = existing ?? NETunnelProviderManager()
        let tunnelProtocol = (value.protocolConfiguration as? NETunnelProviderProtocol) ?? NETunnelProviderProtocol()
        tunnelProtocol.providerBundleIdentifier = NimboConstants.packetTunnelBundleIdentifier
        tunnelProtocol.serverAddress = "Nimbo"
        // Сон устройства не повод рвать туннель: иначе утром человек находит
        // приложение отключённым.
        tunnelProtocol.disconnectOnSleep = false
        if tunnelProtocol.providerConfiguration == nil {
            tunnelProtocol.providerConfiguration = ["schema": 2]
        }
        value.protocolConfiguration = tunnelProtocol
        value.localizedDescription = "Nimbo"
        value.isEnabled = true
        // Recover preferences used by the next explicit connect. Merely loading
        // a manually paused system profile does not enable its on-demand rules.
        let restored = NimboOnDemandSettings.restored(
            local: UserDefaults.standard.data(forKey: NimboOnDemandSettings.preferenceKey),
            staged: tunnelProtocol.providerConfiguration?[NimboOnDemandRules.providerKey] as? Data)
        UserDefaults.standard.set(try JSONEncoder().encode(restored), forKey: NimboOnDemandSettings.preferenceKey)
        // Preserve opt-in rules on reload. New/legacy profiles without our
        // explicit settings are disabled; old unconditional rules never migrate.
        if existing == nil || tunnelProtocol.providerConfiguration?[NimboOnDemandRules.providerKey] == nil {
            value.isOnDemandEnabled = false
            value.onDemandRules = []
        }
        try await value.saveToPreferences()
        try await value.loadFromPreferences()
        return value
    }

    private func synchronizeStatus() {
        guard let status = observedSystemStatus else {
            // Менеджер ещё не загружен: подождём и спросим снова, иначе
            // состояние застынет на переходном.
            scheduleStatusPollIfNeeded()
            return
        }
        let previous = lastKnownStatus
        lastKnownStatus = status

        if previous != status {
            if #available(iOS 18.0, *) {
                ControlCenter.shared.reloadControls(ofKind: "com.nimbo.control.vpn")
            }
            let statusName = Self.statusName(status)
            Task {
                await NimboDiagnostics.shared.record(
                    .info,
                    stage: .tunnelStart,
                    code: "IOS_VPN_STATUS",
                    message: "Системный статус VPN: \(statusName)",
                    metadata: [
                        "status": statusName,
                        "previous": previous.map(Self.statusName) ?? "unknown"
                    ]
                )
            }
        }

        if stopRequest.pending {
            if !stopTimedOut { state = .disconnecting }
            scheduleStatusPollIfNeeded()
            return
        }
        switch status {
        case .invalid, .disconnected:
            if stopTimedOut {
                stopTimedOut = false
                state = .idle
            }
            switch startAttempt.disconnectedAction() {
            case .waitForStart:
                // startVPNTunnel returns before NE necessarily leaves its old
                // disconnected status. Continue polling, with the 30s watchdog.
                state = .connecting
            case .reportFailure:
                reportUnexpectedDisconnect()
            case .preserveFailure:
                break
            case .idle:
                // Duplicate terminal notifications must not erase real errors.
                if case .failed = state { break }
                state = .idle
            }
        case .connecting, .reasserting:
            if let timeout = startTimeoutState {
                state = timeout
                break
            }
            startAttempt.observedProgress()
            state = .connecting
        case .connected:
            startTimeoutState = nil
            stopTimedOut = false
            startAttempt.invalidate()
            state = .connected
        case .disconnecting:
            if let timeout = startTimeoutState {
                state = timeout
                break
            }
            if stopTimedOut {
                state = .failed(code: "IOS_VPN_STOP_TIMEOUT",
                    message: "iOS ещё останавливает VPN. Дождитесь отключения в настройках iOS и повторите попытку.")
                break
            }
            if startAttempt.isPreparing {
                state = .connecting
            } else {
                startAttempt.observedProgress()
                state = .disconnecting
            }
        @unknown default: state = .failed(code: "IOS_VPN_UNKNOWN_STATE", message: "Неизвестное состояние системного VPN")
        }

        scheduleStatusPollIfNeeded()
    }

    /// Переходное ли состояние: в нём кнопка показывает вращение.
    private var isTransitional: Bool {
        switch state {
        case .preparing, .connecting, .disconnecting: true
        default: false
        }
    }

    /// Пока состояние переходное, статус опрашивается сам.
    ///
    /// Заодно считается предел ожидания: висеть с вращающейся кнопкой хуже,
    /// чем честно сказать, что не получилось.
    private func scheduleStatusPollIfNeeded() {
        // Preparation has its own deadline. Never release write ownership when
        // it expires: an uncompleted NE save can still finish later.
        let observedStatus = observedSystemStatus
        let observingTimedOutStart = startTimeoutState != nil &&
            (isStartingConnection || observedStatus == .connecting ||
             observedStatus == .reasserting || observedStatus == .disconnecting)
        guard isTransitional || stopTimedOut || observingTimedOutStart else {
            statusPollTimer?.invalidate()
            statusPollTimer = nil
            transitionStartedAt = nil
            return
        }

        if transitionStartedAt == nil { transitionStartedAt = Date() }
        if let startedAt = transitionStartedAt {
            let waited = Date().timeIntervalSince(startedAt)
            // Only NE's terminal status means the old provider has stopped.
            // Keep observing after timeout so a late successful stop recovers UI.
            if case .disconnecting = state, !startAttempt.isPending, waited > 30 {
                stopTimedOut = true
                startAttempt.invalidate()
                state = .failed(code: "IOS_VPN_STOP_TIMEOUT",
                    message: "iOS ещё останавливает VPN. Дождитесь отключения в настройках iOS и повторите попытку.")
            }
            let preparing = startAttempt.isPreparing || state == .preparing
            if NimboVpnStartAttempt.deadlineExceeded(elapsed: waited, preparing: preparing),
               !stopTimedOut, startTimeoutState == nil {
                startCommandLease?.invalidate()
                coreValidationWorker.cancelCurrent()
                startAttempt.invalidate()
                let code = preparing ? "IOS_VPN_PREPARATION_TIMEOUT" : "IOS_VPN_START_TIMEOUT"
                let message = preparing
                    ? "iOS не завершила подготовку VPN-профиля за 60 секунд. Проверьте системный запрос разрешения VPN. Откройте диагностику, если ожидание не завершится."
                    : "Система не подняла туннель за 30 секунд. Проверьте профиль VPN в настройках iOS."
                let failure = State.failed(code: code, message: message)
                startTimeoutState = failure
                state = failure
                Task {
                    await NimboDiagnostics.shared.record(.error, stage: .tunnelStart,
                        code: code, message: message,
                        metadata: ["system_status": self.observedSystemStatus.map(Self.statusName) ?? "unloaded",
                                   "preparing": String(preparing), "elapsed_seconds": String(Int(waited))])
                }
            }
        }

        guard statusPollTimer == nil else { return }
        let timer = Timer(timeInterval: 0.5, repeats: true) { [weak self] _ in
            Task { @MainActor in
                guard let self else { return }
                if self.manager == nil, !self.isStartingConnection,
                   !self.isStagingConfiguration, !self.isRestoring {
                    self.manager = try? await NimboTunnelControl.manager()
                }
                await self.refreshObservedSystemStatus(reloadPreferences: true)
            }
        }
        statusPollTimer = timer
        RunLoop.main.add(timer, forMode: .common)
    }

    /// Спрашиваем систему, почему соединение разорвалось. Без этого в логе
    /// оставался только запрос на запуск, а причина не попадала никуда.
    private func reportUnexpectedDisconnect() {
        let attempt = startAttempt.generation
        // NE can recover before its asynchronous error response arrives. Publishing
        // failure here already sends RootView's error toast, even when the scoped
        // callback correctly rejects that response after a successful connection.
        // Keep polling (and the original 30s watchdog) until diagnosis is current.
        // applyDisconnectError preserves both real system errors and unknown drops.
        state = .connecting

        guard let connection = manager?.connection else { return }
        if #available(iOS 16.0, *) {
            connection.fetchLastDisconnectError { [weak self, weak connection] error in
                Task { @MainActor in
                    guard let self, let connection else { return }
                    self.applyDisconnectError(error, attempt: attempt, connection: connection)
                }
            }
        }
    }

    /// Сколько миллисекунд прожила попытка подключения.
    private var elapsedSinceStartMetadata: [String: String] {
        guard let startRequestedAt else { return [:] }
        let elapsed = Int(Date().timeIntervalSince(startRequestedAt) * 1000)
        return ["elapsed_ms": "\(elapsed)"]
    }

    private func applyDisconnectError(_ error: Error?, attempt: UInt64, connection: NEVPNConnection) {
        guard startAttempt.acceptsDisconnectError(for: attempt),
              connection === manager?.connection else { return }
        guard observedSystemStatus == .disconnected || observedSystemStatus == .invalid else {
            // A reconnect may beat its notification to the main queue.
            synchronizeStatus()
            return
        }
        guard let error else {
            state = .failed(
                code: "IOS_TUNNEL_DROPPED",
                message: "VPN отключился до завершения подключения. iOS не сообщила причину. Откройте диагностику и повторите подключение."
            )
            Task {
                await NimboDiagnostics.shared.record(
                    .error,
                    stage: .tunnelStart,
                    code: "IOS_TUNNEL_DROPPED",
                    message: "Расширение остановилось без сообщения об ошибке",
                    metadata: signingContractMetadata.merging(elapsedSinceStartMetadata) { _, new in new }
                )
            }
            return
        }

        let presentation = errorPresentation(defaultCode: "IOS_TUNNEL_DROPPED", error: error)
        state = .failed(
            code: presentation.code,
            message: presentation.message
        )
        Task {
            var metadata = signingContractMetadata
            metadata["error_domain"] = presentation.domain
            metadata["error_number"] = presentation.number
            metadata.merge(elapsedSinceStartMetadata) { _, new in new }
            await NimboDiagnostics.shared.record(
                .error,
                stage: .tunnelStart,
                code: presentation.code,
                message: presentation.message,
                metadata: metadata
            )
        }
    }

    private static func statusName(_ status: NEVPNStatus) -> String {
        switch status {
        case .invalid: return "invalid"
        case .disconnected: return "disconnected"
        case .connecting: return "connecting"
        case .connected: return "connected"
        case .reasserting: return "reasserting"
        case .disconnecting: return "disconnecting"
        @unknown default: return "unknown"
        }
    }

    private var hasStagedConfiguration: Bool {
        guard let tunnelProtocol = manager?.protocolConfiguration as? NETunnelProviderProtocol,
              let data = tunnelProtocol.providerConfiguration?["configData"] as? Data else {
            return false
        }
        return !data.isEmpty
    }

    private func fail(code: String, error: Error) {
        let presentation = errorPresentation(defaultCode: code, error: error)
        state = .failed(code: presentation.code, message: presentation.message)
        Task {
            var metadata = signingContractMetadata
            metadata["error_domain"] = presentation.domain
            metadata["error_number"] = presentation.number
            metadata["raw_error"] = NimboRedactor.redact(error.localizedDescription)
            await NimboDiagnostics.shared.record(
                .error,
                stage: .tunnelStart,
                code: presentation.code,
                message: presentation.message,
                metadata: metadata
            )
        }
    }

    private func errorPresentation(
        defaultCode: String,
        error: Error
    ) -> (code: String, message: String, domain: String, number: String) {
        let nsError = error as NSError
        // Расширение упаковывает причину в домен: только домен и код переживают
        // передачу ошибки между процессами.
        let smuggled = nsError.domain.hasPrefix("Nimbo: ")
            ? String(nsError.domain.dropFirst("Nimbo: ".count))
            : nil
        let described = smuggled ?? error.localizedDescription
        let raw = described.lowercased()
        let permissionDenied = raw.contains("permission denied")
            || raw.contains("not permitted")
            || (nsError.domain == NSCocoaErrorDomain && nsError.code == NSFileWriteNoPermissionError)

        // Configuration storage errors do not prove that the user denied consent.
        // Keep the original domain/code available to diagnostics.
        if nsError.domain == NEVPNErrorDomain,
           let vpnCode = NEVPNError.Code(rawValue: nsError.code),
           vpnCode == .configurationReadWriteFailed || vpnCode == .configurationDisabled {
            return (
                "IOS_VPN_CONFIG_UNAVAILABLE",
                vpnCode == .configurationDisabled
                    ? "Профиль VPN выключен в настройках iOS. Включите профиль Nimbo и повторите подключение."
                    : "iOS не смогла сохранить или прочитать профиль VPN. Повторите подключение; если ошибка останется, откройте диагностику.",
                nsError.domain,
                "\(nsError.code)"
            )
        }

        if permissionDenied {
            return (
                "IOS_VPN_PERMISSION_DENIED",
                "Операция VPN завершилась отказом в доступе. \(NimboRedactor.redact(described))",
                nsError.domain,
                "\(nsError.code)"
            )
        }

        return (
            defaultCode,
            NimboRedactor.redact(described),
            nsError.domain,
            "\(nsError.code)"
        )
    }

    private var signingContractMetadata: [String: String] {
        let extensionURL = Bundle.main.builtInPlugInsURL?
            .appendingPathComponent("NimboPacketTunnel.appex", isDirectory: true)
        return [
            "main_bundle_id": NimboConstants.mainBundleIdentifier,
            "provider_bundle_id": NimboConstants.packetTunnelBundleIdentifier,
            "provider_embedded": extensionURL.map { FileManager.default.fileExists(atPath: $0.path) } == true ? "true" : "false",
            "required_entitlement": "packet-tunnel-provider",
            "install_note": "main app and embedded extension must be re-signed together"
        ]
    }
}

enum VpnControllerError: LocalizedError {
    case emptyConfiguration
    case missingConfiguration
    case managerUnavailable
    case configurationTooLarge
    case providerMessageEmpty
    case switchStopTimeout
    case switchFailed(String)

    var errorDescription: String? {
        switch self {
        case .emptyConfiguration: "Конфигурация пуста (IOS_CONFIG_EMPTY)."
        case .missingConfiguration: "Сначала выберите сервер или импортируйте подписку (IOS_CONFIG_MISSING)."
        case .managerUnavailable: "Системная конфигурация VPN недоступна (IOS_VPN_MANAGER_UNAVAILABLE)."
        case .configurationTooLarge: "Конфигурация превышает лимит 15 МиБ (IOS_CONFIG_TOO_LARGE)."
        case .providerMessageEmpty: "Расширение VPN не вернуло статус (IOS_PROVIDER_MESSAGE_EMPTY)."
        case .switchStopTimeout: "Не удалось дождаться остановки VPN. Новый сервер не запущен."
        case let .switchFailed(message): message
        }
    }
}
