import Foundation
import NetworkExtension
import SwiftUI
import UniformTypeIdentifiers
import NimboShared
import UIKit

struct RootView: View {
    @EnvironmentObject private var vpn: VpnController
    @Environment(\.horizontalSizeClass) private var horizontalSizeClass
    @State private var showProfiles = false
    @State private var showWarp = false
    @State private var benchmarkID: String?
    @State private var benchmarkTask: Task<Void, Never>?
    @State private var expandServersOnOpen = false
    @ObservedObject private var quickAction = NimboQuickAction.shared
    @State private var bottomBarHeight: CGFloat = 74
    @State private var keyboardVisible = false
    @State private var flowVisible = false
    @State private var contentSafeBottom: CGFloat = 0
    @State private var fullConfiguration: NimboFullConfiguration?
    @State private var fullServerCount = 0
    @AppStorage("com.nimbo.appearance.themeMode") private var themeMode = "system"
    /// «button» — Compose-главная с кнопкой, «map» — нативная карта (NimboMapHomeView).
    @AppStorage("com.nimbo.appearance.homeLayout") private var homeLayout = "button"
    @State private var isRefreshingSubscription = false
    @State private var didCheckLaunchSubscription = false
    @AppStorage("com.nimbo.appearance.pingOnLaunch") private var pingOnLaunch = true
    @AppStorage("com.nimbo.appearance.pingAfterRefresh") private var pingAfterRefresh = true
    @AppStorage("com.nimbo.appearance.refreshOnLaunch") private var refreshOnLaunch = false
    @State private var showDiagnostics = false
    @State private var showNetworkCheck = false
    @State private var showAbout = false
    @State private var showCoreSettings = false
    @State private var showOnDemandSettings = false
    @State private var selectedTab: NimboTab = .home
    @State private var metrics = NimboMetricsAccumulator()
    @State private var sessionStartedAt: Date?
    @State private var updatePageUrl: String?
    /// Найденная сборка: из неё берётся файл для загрузки.
    @State private var updateRelease: NimboRelease?
    /// Скачанный файл доступен из нативного листа обновления через ShareLink.
    @State private var updateFileUrl: URL?
    @State private var showUpdateDownload = false
    @State private var isDownloadingUpdate = false
    @State private var updateDownloadError: String?
    /// Проверка «трафик пошёл» после подключения и её однократное лечение.
    @State private var trafficCheck: Task<Void, Never>?
    @State private var pingTask: Task<Void, Never>?
    @State private var retiringPingTask: Task<Void, Never>?
    @State private var pingRunID: UUID?
    @State private var pingTargetID: String?
    @State private var profilePresentationTask: Task<Void, Never>?
    @State private var profilePresentationGeneration: UInt64 = 0
    @State private var toastDismissTask: Task<Void, Never>?
    /// Когда в последний раз записывали «трафик не пошёл»: чаще раза в пять
    /// минут засорять журнал незачем.
    @State private var lastSelfHealAt: Date?
    @State private var backupUrl: URL?
    @State private var showBackupPicker = false
    @State private var showSync = false
    @State private var showQrScanner = false
    @State private var showFileImporter = false
    @Environment(\.scenePhase) private var scenePhase
    @State private var baselineTask: Task<Void, Never>?
    @State private var metricsRequestInFlight = false
    @State private var metricsGeneration: UInt64 = 0
    /// Последнее обработанное состояние VPN: повтор того же значения не трогает State.
    @State private var handledVpnState: VpnController.State?
    @Environment(\.nimboLaunchContext) private var launchContext
    private var shouldPollMetrics: Bool {
        scenePhase == .active && vpn.state == .connected
    }

    var body: some View {
        lifecycleLayer
            .task(id: quickAction.hasPendingServerPicker) {
                if quickAction.takeServerPicker() {
                    expandServersOnOpen = true
                    showProfiles = true
                }
            }
            .sheet(isPresented: $showOnDemandSettings) {
                NavigationStack { NimboOnDemandSettingsView().environmentObject(vpn) }
            }
            // Readiness stays available in Diagnostics. Never stack a launch
            // sheet over import, updates or the system VPN permission alert.
            .preferredColorScheme(themeMode == "light" ? .light : (themeMode == "dark" || themeMode == "oled") ? .dark : nil)
    }

    /// The native panel floats over content; scrolling pages reserve its measured height.
    private var screen: some View {
        Group {
            if UIDevice.current.userInterfaceIdiom == .pad && horizontalSizeClass == .regular {
                HStack(spacing: 0) {
                    NimboWideSidebar(selection: $selectedTab)
                        .onAppear {
                            IosComposeControllerKt.NimboSetIosBottomClearance(points: 0)
                            IosComposeControllerKt.NimboSetIosTopClearance(points: 0)
                        }
                    Group {
                        if selectedTab == .profiles, fullConfiguration != nil {
                            ProfilesContainerView().environmentObject(vpn)
                        } else {
                            // Compose lifts its own fields (imePadding); a host that also
                            // shrinks by the keyboard double-counts it and leaves a black gap.
                            ComposeScreen(tab: selectedTab).ignoresSafeArea(.keyboard)
                        }
                    }
                        .frame(maxWidth: .infinity, maxHeight: .infinity)
                        .overlay { mapHome(bottomInset: 0) }
                }
            } else {
                Group {
                    if selectedTab == .profiles, fullConfiguration != nil {
                        ProfilesContainerView(bottomInset: bottomBarHeight + 12).environmentObject(vpn)
                    } else {
                        GeometryReader { geometry in
                            ComposeScreen(tab: selectedTab)
                                .ignoresSafeArea(.container, edges: .vertical)
                                .onAppear { updateContentInsets(geometry.safeAreaInsets) }
                                .onChange(of: geometry.safeAreaInsets) { updateContentInsets($0) }
                        }
                        // Compose lifts its own fields (imePadding); a host that also
                        // shrinks by the keyboard double-counts it and leaves a black gap.
                        .ignoresSafeArea(.keyboard)
                    }
                }
                    // Compose-контроллер остаётся под картой: при переключении вида
                    // и вкладок он не пересоздаётся.
                    .overlay { mapHome(bottomInset: bottomBarHeight + 12) }
                    .overlay(alignment: .bottom) {
                        // Above the keyboard the floating bar would cover the focused field.
                        if !keyboardVisible {
                            NimboTabBar(selection: $selectedTab)
                                .opacity(flowVisible ? 0 : 1)
                                .allowsHitTesting(!flowVisible)
                                .accessibilityHidden(flowVisible)
                                .onGeometryChange(for: CGFloat.self) { $0.size.height } action: { height in
                                    bottomBarHeight = height
                                    IosComposeControllerKt.NimboSetIosBottomClearance(points: Double(height + contentSafeBottom + 12))
                                }
                        }
                    }
                    .onReceive(NotificationCenter.default.publisher(for: Notification.Name("com.nimbo.action.flow-visible"))) { notification in
                        flowVisible = (notification.object as? String) == "1"
                    }
                    .onReceive(NotificationCenter.default.publisher(for: UIResponder.keyboardWillShowNotification)) { _ in
                        keyboardVisible = true
                        IosComposeControllerKt.NimboSetIosBottomClearance(points: 0)
                    }
                    .onReceive(NotificationCenter.default.publisher(for: UIResponder.keyboardWillHideNotification)) { _ in
                        keyboardVisible = false
                        IosComposeControllerKt.NimboSetIosBottomClearance(points: Double(bottomBarHeight + contentSafeBottom + 12))
                    }
                    .onAppear {
                        IosComposeControllerKt.NimboSetIosBottomClearance(points: Double(bottomBarHeight + contentSafeBottom + 12))
                    }
            }
        }
        .background(NimboNative.canvas.ignoresSafeArea())
        .tint(NimboNative.accent)
        .safeAreaInset(edge: .top, spacing: 0) {
            if selectedTab == .notifications { NimboLiveActivitySettingsView() }

        }
    }

    @ViewBuilder private func mapHome(bottomInset: CGFloat) -> some View {
        if selectedTab == .home && homeLayout == "map" {
            NimboMapHomeView(bottomInset: bottomInset) { selectedTab = .profiles }
                .environmentObject(vpn)
        }
    }

    private func updateContentInsets(_ insets: EdgeInsets) {
        contentSafeBottom = insets.bottom
        IosComposeControllerKt.NimboSetIosTopClearance(points: Double(insets.top))
        IosComposeControllerKt.NimboSetIosBottomClearance(points: Double(bottomBarHeight + insets.bottom + 12))
    }

    /// Startup breadcrumb, recorded once per launch attempt; no-op outside the launch gate.
    private func markLaunchOnce(_ phase: NimboLaunchPhase) {
        guard let launchContext else { return }
        launchContext.coordinator.markOnce(phase, attempt: launchContext.attempt)
    }

    private var lifecycleLayer: some View {
        interfaceLayer
            .onAppear { markLaunchOnce(.rootViewAppeared) }
            .onAppear(perform: synchronizeComposeState)
            .onAppear(perform: publishSessions)
            .onAppear {
                NimboPingNetworkMonitor.shared.start()
                // Persisted ranking belongs to the previous launch/network.
                IosComposeControllerKt.NimboClearIosPings()
                markLaunchOnce(.rootBridgesSynced)
            }
            .onChange(of: scenePhase) { phase in
                invalidatePingsForNetworkChange()
                if phase == .active { vpn.refreshSystemStatus() }
            }
            .onReceive(NotificationCenter.default.publisher(for: .nimboPingNetworkChanged)) { _ in
                invalidatePingsForNetworkChange()
            }
            .task(id: scenePhase) {
                guard scenePhase == .active else { return }
                // Renew only while UI is active. Suspension expires the verified status;
                // no keepalive or permission is added to keep this timer in background.
                while !Task.isCancelled {
                    vpn.refreshLiveActivity()
                    do { try await Task.sleep(nanoseconds: 30_000_000_000) }
                    catch { return }
                }
            }
            .task { if pingOnLaunch { await measurePings() } }
            .task { await loadSubscriptionMetaIfNeeded() }
            .task { await checkForUpdate() }
    }

    private var interfaceLayer: some View {
        vpnLayer
            .onChange(of: selectedTab) { tab in
                IosComposeControllerKt.NimboSetIosScreen(wireName: tab.rawValue)
                if tab != .stats { IosComposeControllerKt.NimboClearIosTrafficTelemetry() }
            }
            .onReceive(NotificationCenter.default.publisher(for: .nimboOpenScreen)) { notification in
                guard let wireName = notification.object as? String,
                      let tab = NimboTab(rawValue: wireName) else { return }
                selectedTab = tab
            }
            .onReceive(NotificationCenter.default.publisher(for: .nimboOpenUrl)) { notification in
                openExternalLink(notification.object as? String)
            }
            .onReceive(NotificationCenter.default.publisher(for: .nimboOpenUpdate)) { _ in
                // Пока проверка не нашла сборку, ссылки на файл нет — открываем
                // страницу релизов: раньше в этом случае кнопка молчала.
                openExternalLink(updatePageUrl ?? NimboUpdateChecker.releasesPageUrl)
            }
            .onReceive(NotificationCenter.default.publisher(for: .nimboCheckUpdate)) { _ in
                Task { await checkForUpdate(manual: true) }
            }
            .onReceive(NotificationCenter.default.publisher(for: .nimboDownloadUpdate)) { _ in
                Task { await downloadUpdate() }
            }
            .onReceive(NotificationCenter.default.publisher(for: Notification.Name("com.nimbo.action.on-demand-settings"))) { _ in
                showOnDemandSettings = true
            }
            .onReceive(NotificationCenter.default.publisher(for: .nimboSystemSettings)) { _ in
                openSystemSettings()
            }
            .onReceive(NotificationCenter.default.publisher(for: .nimboSaveAppRule)) { _ in
                openSystemSettings()
            }
            .onReceive(NotificationCenter.default.publisher(for: .nimboRouting)) { _ in
                Task { await restageConfiguration() }
            }

    }

    private var vpnLayer: some View {
        sheetsLayer
            .onReceive(NotificationCenter.default.publisher(for: Notification.Name("com.nimbo.subscription.restored"))) { _ in
                synchronizeComposeState()
            }
            .onReceive(vpn.$state) { (state: VpnController.State) in
                // SwiftUI may resubscribe on a body update, and @Published then
                // replays the current value. handleVpnState mutates State
                // (metricsGeneration, ping tasks) on every call, so a replay
                // re-rendered the root again — an endless main-thread loop at
                // the first frame. Deduplicate against the last handled value
                // here, outside the per-render publisher chain.
                guard state != handledVpnState else {
                    markLaunchOnce(.vpnStateReplayIgnored)
                    return
                }
                let first = handledVpnState == nil
                handledVpnState = state
                handleVpnState(state)
                if first { markLaunchOnce(.firstVpnStateHandled) }
                if state != .preparing && state != .connecting && state != .disconnecting {
                    Task { await loadSubscriptionMetaIfNeeded() }
                }
            }
            .task(id: shouldPollMetrics && selectedTab == .gaming) {
                guard shouldPollMetrics && selectedTab == .gaming else { return }
                await monitorGamingLatency()
            }
            .task(id: shouldPollMetrics) {
                guard shouldPollMetrics else { return }
                // Только UI: расширение и восстановление туннеля работают независимо.
                while !Task.isCancelled {
                    await publishMetrics()
                    do { try await Task.sleep(nanoseconds: 1_000_000_000) }
                    catch { return }
                }
            }
            .onReceive(NotificationCenter.default.publisher(for: .nimboToggleVpn)) { _ in
                Task { [gaming = selectedTab == .gaming] in await toggleVpn(gaming: gaming) }
            }
            .onReceive(NotificationCenter.default.publisher(for: .nimboRefreshProfile)) { _ in
                Task { await refreshSubscription() }
            }
            .onReceive(NotificationCenter.default.publisher(for: .nimboSelectServer)) { notification in
                guard let serverID = notification.object as? String else { return }
                Task { [gaming = selectedTab == .gaming] in await selectServer(serverID, gaming: gaming) }
            }
            .onReceive(NotificationCenter.default.publisher(for: Notification.Name("com.nimbo.action.benchmark"))) {
                if let payload = $0.object as? String { startBenchmark(payload) }
            }
            .onReceive(NotificationCenter.default.publisher(for: Notification.Name("com.nimbo.action.benchmark-cancel"))) {
                if let id = $0.object as? String, benchmarkID == id { benchmarkTask?.cancel() }
            }
            .onReceive(NotificationCenter.default.publisher(for: .nimboPingServer)) { notification in
                guard let serverID = notification.object as? String else { return }
                togglePing(serverID: serverID)
            }
            .onReceive(NotificationCenter.default.publisher(for: Notification.Name("com.nimbo.action.gaming-baseline"))) { _ in
                measureGamingBaseline()
            }
            .onReceive(NotificationCenter.default.publisher(for: .nimboPingAll)) { _ in
                togglePing(serverID: nil)
            }
            .onReceive(NotificationCenter.default.publisher(for: .nimboConnectFastest)) { _ in
                Task { [gaming = selectedTab == .gaming] in await connectFastest(gaming: gaming) }
            }
            .onReceive(NotificationCenter.default.publisher(for: .nimboCopyText)) { notification in
                guard let text = notification.object as? String, !text.isEmpty else { return }
                UIPasteboard.general.string = text
                notify("info", "Скопировано в буфер обмена")
            }
            .onReceive(NotificationCenter.default.publisher(for: .nimboExportModule)) { notification in
                guard let payload = notification.object as? String else { return }
                // Имя и текст приходят одной строкой: первая строка — название.
                let parts = payload.split(separator: "\n", maxSplits: 1, omittingEmptySubsequences: false)
                let name = parts.first.map(String.init) ?? "module"
                let text = parts.count > 1 ? String(parts[1]) : ""
                guard let url = exportModuleFile(name: name, text: text) else { return }
                backupUrl = url
            }
            .onReceive(NotificationCenter.default.publisher(for: .nimboImportSubscription)) { notification in
                guard let source = notification.object as? String else { return }
                Task { await importSubscription(source) }
            }
            .onReceive(NotificationCenter.default.publisher(for: .nimboImportClipboard)) { _ in
                // Вставка из буфера — самый частый путь: ссылку присылают в
                // мессенджере, и переписывать её руками никто не будет.
                guard let text = UIPasteboard.general.string else { return }
                Task { await importSubscription(text) }
            }
            .onReceive(NotificationCenter.default.publisher(for: .nimboImportFile)) { _ in
                showFileImporter = true
            }
            .onReceive(NotificationCenter.default.publisher(for: .nimboScanQr)) { _ in
                showQrScanner = true
            }
            .fileImporter(
                isPresented: $showFileImporter,
                allowedContentTypes: [.json, .text, .plainText, .data],
                allowsMultipleSelection: false
            ) { result in
                guard case let .success(urls) = result, let url = urls.first else { return }
                Task { await importFile(url) }
            }
            .sheet(isPresented: $showQrScanner) {
                NimboQrScannerView { scanned in
                    showQrScanner = false
                    Task { await importSubscription(scanned) }
                }
            }
    }

    private var sheetsLayer: some View {
        screen
            .onReceive(NotificationCenter.default.publisher(for: Notification.Name("com.nimbo.action.create-warp"))) { _ in
                showWarp = true
            }
            .sheet(isPresented: $showWarp, onDismiss: { synchronizeComposeState() }) {
                NimboWarpSheet {
                    synchronizeComposeState()
                    notify("success", "Профиль WARP добавлен. Выберите порт в группе WARP.")
                }
            }
            .onReceive(NotificationCenter.default.publisher(for: .nimboAddProfile)) { _ in
                showProfiles = true
            }
            .onReceive(NotificationCenter.default.publisher(for: .nimboProfileSettings)) { _ in
                showProfiles = true
            }
            .onReceive(NotificationCenter.default.publisher(for: .nimboDiagnostics)) { _ in
                showDiagnostics = true
            }
            .onReceive(NotificationCenter.default.publisher(for: .nimboNetworkCheck)) { _ in
                showNetworkCheck = true
            }
            .onReceive(NotificationCenter.default.publisher(for: .nimboAbout)) { _ in
                showAbout = true
            }
            .onReceive(NotificationCenter.default.publisher(for: .nimboOpenCoreSettings)) { _ in
                showCoreSettings = true
            }
            .onReceive(NotificationCenter.default.publisher(for: .nimboExportBackup)) { _ in
                backupUrl = NimboBackup.export()
                if backupUrl == nil { notify("error", "Не удалось подготовить резервную копию") }
            }
            .onReceive(NotificationCenter.default.publisher(for: .nimboImportBackup)) { _ in
                showBackupPicker = true
            }
            .onReceive(NotificationCenter.default.publisher(for: .nimboOpenSync)) { _ in
                showSync = true
            }
            .sheet(isPresented: $showProfiles, onDismiss: {
                expandServersOnOpen = false
                synchronizeComposeState()
            }) {
                ProfilesContainerView(openServerList: expandServersOnOpen).environmentObject(vpn)
            }
            .sheet(isPresented: $showDiagnostics) {
                DiagnosticsView().environmentObject(vpn)
            }
            .sheet(isPresented: $showNetworkCheck) {
                NavigationStack {
                    AllowlistCheckView()
                        .toolbar {
                            ToolbarItem(placement: .confirmationAction) {
                                Button("Готово") { showNetworkCheck = false }.frame(minWidth: 44, minHeight: 44)
                            }
                        }
                        .nimboSheetStyle()
                }
            }
            .sheet(isPresented: $showAbout) { AboutView() }
            .sheet(isPresented: $showCoreSettings) {
                NimboCoreSettingsView().environmentObject(vpn)
            }
            .sheet(isPresented: $showSync, onDismiss: synchronizeComposeState) {
                NimboSyncView()
            }
            .sheet(item: $backupUrl) { url in NimboShareSheet(url: url) }
            .sheet(isPresented: $showUpdateDownload) {
                NimboUpdateDownloadView(
                    version: updateRelease?.version ?? "",
                    isDownloading: isDownloadingUpdate,
                    fileURL: updateFileUrl,
                    error: updateDownloadError,
                    retry: { Task { await downloadUpdate() } },
                    openRelease: { openExternalLink(updatePageUrl ?? NimboUpdateChecker.releasesPageUrl) }
                )
            }
            .sheet(isPresented: $showBackupPicker) {
                NimboDocumentPicker { url in
                    showBackupPicker = false
                    Task { await restoreBackup(from: url) }
                }
            }
    }

    /// A retained profile must work offline after reinstall. Only the existing
    /// refresh-on-launch opt-in starts a network refresh, not missing defaults.
    private func loadSubscriptionMetaIfNeeded() async {
        guard vpn.state != .connected, vpn.state != .connecting,
              vpn.state != .preparing, vpn.state != .disconnecting,
              !isRefreshingSubscription,
              !didCheckLaunchSubscription,
              refreshOnLaunch else { return }
        guard (try? await NimboSubscriptionRepository.shared.readRefreshSource()) != nil else { return }
        didCheckLaunchSubscription = true
        await refreshSubscription(manual: false)
    }

    /// Nimbo проверяет каждый сервер отдельным маршрутом, не меняя подключённый VPN.
    /// Only explicit repeated actions cancel. Automatic refresh never interrupts a user check.
    @MainActor private func startBenchmark(_ payload: String) {
        let parts = payload.split(separator: "\n", maxSplits: 1)
        guard parts.count == 2, UUID(uuidString: String(parts[0])) != nil else { return }
        let id = String(parts[0]), serverID = String(parts[1])
        benchmarkTask?.cancel()
        benchmarkID = id
        benchmarkTask = Task { @MainActor in
            var result = NimboDiagnosticProbe.Sample.failed
            var unavailable = true
            defer {
                if benchmarkID == id { benchmarkTask = nil; benchmarkID = nil }
                IosComposeControllerKt.NimboCompleteIosBenchmark(requestId: id, latencyMs: Int32(result.latency),
                    mbps: result.mbps, unavailable: unavailable)
            }
            guard !isRefreshingSubscription, !Task.isCancelled,
                  let profile = try? await NimboSubscriptionRepository.shared.readProfile(),
                  let server = profile.servers.first(where: { $0.id == serverID }),
                  !Task.isCancelled, !server.rawConfiguration.isEmpty else { return }
            unavailable = false
            result = await NimboDiagnosticProbe.benchmark(serverID: serverID, configuration: server.rawConfiguration)
            if Task.isCancelled { result = .failed }
        }
    }

    @MainActor private func togglePing(serverID: String?) {
        if pingTask != nil && (pingTargetID == serverID || pingTargetID == nil) {
            pingRunID = nil
            pingTask?.cancel()
            retiringPingTask = pingTask
            pingTask = nil
            pingTargetID = nil
            IosComposeControllerKt.NimboUpdateIosPings(serverIds: [], values: [], inProgress: false)
            return
        }
        if vpn.state == .connected {
            notify("info", "Проверка идёт через текущую сеть и VPN. Для проверки обхода белых списков сначала отключите VPN.")
        }
        startPing(serverID: serverID)
    }

    @MainActor private func invalidatePingsForNetworkChange() {
        pingRunID = nil
        if let task = pingTask {
            task.cancel()
            retiringPingTask = task // A later run still waits for real native cleanup.
        }
        pingTask = nil
        pingTargetID = nil
        IosComposeControllerKt.NimboClearIosPings()
    }

    @MainActor private func startPing(serverID: String?) {
        guard !isRefreshingSubscription, !NimboSubscriptionRepository.shared.isWorking else { return }
        let previous = pingTask ?? retiringPingTask
        retiringPingTask = nil
        previous?.cancel()
        let runID = UUID()
        pingRunID = runID
        pingTargetID = serverID
        pingTask = Task { @MainActor in
            // The cancelled diagnostic process must retire before the next probe starts.
            await previous?.value
            guard !Task.isCancelled, pingRunID == runID else { return }
            defer {
                if pingRunID == runID {
                    pingTask = nil
                    pingRunID = nil
                    pingTargetID = nil
                    IosComposeControllerKt.NimboUpdateIosPings(serverIds: [], values: [], inProgress: false)
                }
            }
            if let serverID { await measurePing(serverID, runID: runID) }
            else { await measurePings(runID: runID) }
        }
    }

    @MainActor private func measurePings() async {
        guard pingTask == nil else { return }
        startPing(serverID: nil)
        await pingTask?.value
    }

    @MainActor private func measurePings(runID: UUID) async {
        guard let profile = try? await NimboSubscriptionRepository.shared.readProfile(),
              !Task.isCancelled, pingRunID == runID else { return }
        let targets = profile.servers
            .map { (id: $0.id, host: $0.host, port: $0.port) }
        guard !targets.isEmpty else { return }

        // Замер — тоже событие: на Android он подсвечивается теми же частицами.
        IosComposeControllerKt.NimboPushIosBurst(trigger: "activity")
        IosComposeControllerKt.NimboBeginIosPings(serverIds: targets.map(\.id))
        // Признак «идёт замер» снимается в любом случае: если экран закрыли и
        // задачу отменили, надпись «Проверяю…» иначе оставалась навсегда.
        defer {
            if pingRunID == runID { IosComposeControllerKt.NimboUpdateIosPings(serverIds: [], values: [], inProgress: false) }
        }
        guard let results = await NimboPingService.shared.measureAll(targets, session: vpn.manager?.connection as? NETunnelProviderSession,
            configurations: Dictionary(profile.servers.map { ($0.id, $0.rawConfiguration) }, uniquingKeysWith: { first, _ in first }),
            progress: { id, value in
                guard !Task.isCancelled, pingRunID == runID else { return }
                IosComposeControllerKt.NimboUpdateIosPings(serverIds: [id], values: [KotlinInt(int: Int32(value))], inProgress: true)
            }) else { return }
        guard !Task.isCancelled, pingRunID == runID else { return }
        let ordered = results.map { ($0.key, $0.value) }
        IosComposeControllerKt.NimboUpdateIosPings(
            serverIds: ordered.map { $0.0 },
            values: ordered.map { KotlinInt(int: Int32($0.1)) },
            inProgress: false
        )
    }

    /// Сообщение пользователю: всплывает сейчас и остаётся в истории.
    ///
    /// Время форматируется здесь: у приложения есть локаль устройства, а
    /// общий модуль о ней ничего не знает.
    private func notify(_ kind: String, _ message: String) {
        let formatter = DateFormatter()
        formatter.locale = Locale.current
        formatter.dateFormat = "HH:mm"
        IosComposeControllerKt.NimboPushIosNotification(
            kind: kind,
            message: message,
            timeLabel: formatter.string(from: Date()),
            timestampSeconds: Int64(Date().timeIntervalSince1970)
        )
        guard let toastID = IosComposeControllerKt.NimboCurrentIosToastId() else { return }
        toastDismissTask?.cancel()
        let base = IosComposeControllerKt.NimboIosNotificationTimeoutMillis(kind: kind)
        let duration = UIAccessibility.isVoiceOverRunning ? max(base, 12_000) : base
        toastDismissTask = Task { @MainActor in
            do { try await Task.sleep(nanoseconds: UInt64(duration) * 1_000_000) }
            catch { return }
            guard !Task.isCancelled else { return }
            // A delayed old timer must never remove a newer message.
            IosComposeControllerKt.NimboDismissIosToastIfCurrent(id: toastID)
        }
    }

    /// Импорт подписки из строки: ссылка, конфигурация или содержимое QR.
    private func importSubscription(_ source: String) async {
        guard !isRefreshingSubscription else { return }
        isRefreshingSubscription = true
        var imported = false
        IosComposeControllerKt.NimboUpdateIosSubscriptionRefreshing(refreshing: true)
        defer {
            isRefreshingSubscription = false
            IosComposeControllerKt.NimboUpdateIosSubscriptionRefreshing(refreshing: false)
            if imported { Task { await measurePings() } }
        }
        do {
            try await retirePingsForSubscriptionChange()
            let profile = try await NimboSubscriptionImporter.importProfile(source)
            imported = true
            synchronizeComposeState()
            notify("success", "Подписка добавлена: \(profile.servers.count) серверов")
        } catch {
            notify("error", NimboRedactor.redact(error.localizedDescription))
            await NimboDiagnostics.shared.record(
                .error,
                stage: .config,
                code: "IOS_SUBSCRIPTION_IMPORT_FAILED",
                message: NimboRedactor.redact(error.localizedDescription)
            )
        }
    }

    /// Импорт из файла профиля.
    ///
    /// Доступ к файлу за пределами песочницы даётся на время: без
    /// `startAccessingSecurityScopedResource` чтение упало бы на выбранном в
    /// «Файлах» документе.
    private func importFile(_ url: URL) async {
        let scoped = url.startAccessingSecurityScopedResource()
        defer { if scoped { url.stopAccessingSecurityScopedResource() } }
        guard let text = try? String(contentsOf: url, encoding: .utf8) else { return }
        await importSubscription(text)
    }

    /// Замер по одному серверу: нажали на плашку — перемеряли только его.
    /// Гонять весь список ради одной строки долго и незачем.
    @MainActor private func measurePing(_ serverID: String, runID: UUID) async {
        guard let profile = try? await NimboSubscriptionRepository.shared.readProfile(),
              let server = profile.servers.first(where: { $0.id == serverID }),
              !Task.isCancelled, pingRunID == runID else { return }

        IosComposeControllerKt.NimboBeginIosPings(serverIds: [serverID])
        defer {
            if pingRunID == runID { IosComposeControllerKt.NimboUpdateIosPings(serverIds: [], values: [], inProgress: false) }
        }
        let value = await NimboPingService.shared.measureOne(host: server.host, port: server.port, id: server.id,
                                                           session: vpn.manager?.connection as? NETunnelProviderSession,
                                                           configuration: server.rawConfiguration)
        guard !Task.isCancelled, pingRunID == runID else { return }
        IosComposeControllerKt.NimboUpdateIosPings(
            serverIds: [serverID],
            values: [KotlinInt(int: Int32(value))],
            inProgress: false
        )
    }

    /// Смена состояния туннеля: новая сессия обнуляет счётчики, завершённая —
    /// записывается в историю.
    private func handleVpnState(_ state: VpnController.State) {
        invalidatePingsForNetworkChange()
        metricsGeneration &+= 1
        if state != .connected { IosComposeControllerKt.NimboClearIosTrafficTelemetry() }
        // `failed` несёт код и сообщение, поэтому сравнивать его через `==`
        // нельзя — только сопоставлением образца.
        switch state {
        case .connecting, .preparing:
            metrics.reset()
            IosComposeControllerKt.NimboResetIosMetrics()
            sessionStartedAt = Date()
            trafficCheck?.cancel()
            trafficCheck = nil
        case .connected:
            IosComposeControllerKt.NimboPushIosBurst(trigger: "connected")
            startTrafficCheck()
        case .idle, .failed:
            trafficCheck?.cancel()
            trafficCheck = nil
            finishSession()
            IosComposeControllerKt.NimboPushIosBurst(trigger: "disconnected")
            if case let .failed(_, message) = state {
                notify("error", message)
            }
        default:
            break
        }
        synchronizeComposeState(state: state)
    }

    /// Проверка, что после подключения трафик действительно пошёл.
    ///
    /// Туннель считается поднятым, как только система приняла настройки, но
    /// это ещё не значит, что данные ходят: на сотовой сети маршруты иногда
    /// встают позже ядра, и соединение оживает только после перезапуска —
    /// вручную. Проверка только записывает это в диагностику: перезапускать
    /// туннель за человека приложение не берётся — проверочный адрес может
    /// быть недоступен и сам по себе.
    ///
    /// Проверка живёт, пока приложение на экране: в фоне ему работать не дают.
    ///
    /// Запрос идёт из приложения, а не из расширения: свой трафик расширение
    /// в туннель не заворачивает, и проверять им было бы нечего.
    private func startTrafficCheck() {
        trafficCheck?.cancel()
        trafficCheck = Task {
            // Пауза, чтобы маршруты и DNS успели встать: сразу после
            // подключения неудача ничего не значит.
            try? await Task.sleep(nanoseconds: 3_000_000_000)
            guard !Task.isCancelled, vpn.state == .connected else { return }
            if await tunnelCarriesTraffic() { return }

            try? await Task.sleep(nanoseconds: 3_000_000_000)
            guard !Task.isCancelled, vpn.state == .connected else { return }
            if await tunnelCarriesTraffic() { return }

            // Только запись в диагностику. Перезапускать туннель самостоятельно
            // приложение больше не берётся: проверочный адрес может быть
            // недоступен и по чужой причине, а перезапуск на ровном месте
            // оставлял человека вовсе без соединения.
            if let last = lastSelfHealAt, Date().timeIntervalSince(last) < 300 { return }
            lastSelfHealAt = Date()
            await NimboDiagnostics.shared.record(
                .warning,
                stage: .tunnelStart,
                code: "IOS_TUNNEL_NO_TRAFFIC",
                message: "Туннель поднят, но проверочный запрос не прошёл"
            )
        }
    }

    /// An allowlisted network may block one check endpoint while carrying real
    /// traffic. Try independent HTTPS origins through the current VPN route.
    private func tunnelCarriesTraffic() async -> Bool {
        let targets: [(String, Int)] = [
            ("https://www.gstatic.com/generate_204", 204),
            ("https://cp.cloudflare.com/generate_204", 204),
            ("https://captive.apple.com/hotspot-detect.html", 200)
        ]
        let configuration = URLSessionConfiguration.ephemeral
        configuration.timeoutIntervalForRequest = 3
        configuration.timeoutIntervalForResource = 4
        configuration.waitsForConnectivity = false
        configuration.urlCache = nil
        let session = URLSession(configuration: configuration)
        defer { session.invalidateAndCancel() }
        for (address, expectedStatus) in targets {
            guard !Task.isCancelled, let url = URL(string: address) else { return false }
            var request = URLRequest(url: url)
            request.httpMethod = "GET"
            request.cachePolicy = .reloadIgnoringLocalAndRemoteCacheData
            guard let (_, response) = try? await session.data(for: request),
                  let http = response as? HTTPURLResponse else { continue }
            if http.statusCode == expectedStatus && http.url?.host == url.host { return true }
        }
        return false
    }

    /// Переключение туннеля вынесено из тела: там оно раздувало выражение.
    private func toggleVpn(gaming: Bool) async {
        switch vpn.state {
        case .connected, .connecting, .preparing:
            await vpn.disconnect()
        case .idle, .disconnecting, .failed:
            guard !isRefreshingSubscription, !NimboSubscriptionRepository.shared.isWorking else {
                notify("info", "Дождитесь завершения обновления подписки")
                return
            }
            await vpn.connect(gaming: gaming)
        }
    }

    /// Select a persistent Xray leastPing balancer. The Packet Tunnel owns its
    /// observations, so it can change the outbound while the app is closed.
    private func connectFastest(gaming: Bool) async {
        guard !isRefreshingSubscription, !NimboSubscriptionRepository.shared.isWorking,
              let profile = try? await NimboSubscriptionRepository.shared.readProfile(),
              let candidate = NimboStagingPayload.automaticServer(in: profile) else {
            notify("error", "Для Авто нужны хотя бы два совместимых сервера Xray")
            return
        }
        do {
            try await vpn.validateCore(data: NimboStagingPayload.make(for: candidate, in: profile))
        } catch {
            notify("error", NimboRedactor.redact(error.localizedDescription))
            return
        }
        // Re-tapping an already active Auto route is not a reason to tear down
        // the Network Extension and trigger an unnecessary server reselection.
        if profile.selectedServer?.id == NimboStagingPayload.automaticServerID &&
           (vpn.state == .connected || vpn.state == .connecting) {
            return
        }
        IosComposeControllerKt.NimboPushIosBurst(trigger: "activity")
        if vpn.state == .connected || vpn.state == .connecting {
            await vpn.disconnect()
            for _ in 0..<50 {
                if vpn.state != .connected && vpn.state != .connecting &&
                   vpn.state != .disconnecting { break }
                try? await Task.sleep(nanoseconds: 100_000_000)
            }
        }
        guard !Task.isCancelled, vpn.state != .connected,
              vpn.state != .connecting, vpn.state != .disconnecting else {
            notify("error", "Дождитесь завершения переключения VPN")
            return
        }
        do {
            let automatic = try NimboSubscriptionRepository.shared.select(
                serverID: NimboStagingPayload.automaticServerID
            )
            try await vpn.stageConfiguration(
                data: NimboSubscriptionRepository.shared.stagingData(for: automatic)
            )
            synchronizeComposeState()
            await vpn.connect(gaming: gaming)
            notify("info", "Авто выбрано · узлы будут переключаться в фоне")
        } catch {
            notify("error", NimboRedactor.redact(error.localizedDescription))
        }
    }

    /// Модуль файлом для системного окна обмена.
    ///
    /// Имя берётся из названия набора, но без символов, которые файловая система не
    /// примет: иначе выгрузка молча не состоится.
    private func exportModuleFile(name: String, text: String) -> URL? {
        let allowed = CharacterSet.alphanumerics.union(CharacterSet(charactersIn: " -_"))
        let safe = name.unicodeScalars.map { allowed.contains($0) ? Character($0) : "-" }
        let fileName = String(safe).trimmingCharacters(in: .whitespaces)
        let url = FileManager.default.temporaryDirectory
            .appendingPathComponent(fileName.isEmpty ? "module" : fileName)
            .appendingPathExtension("conf")
        do {
            try text.data(using: .utf8)?.write(to: url, options: .atomic)
            return url
        } catch {
            notify("error", "Не удалось подготовить файл модуля")
            return nil
        }
    }

    @MainActor
    private func measureGamingBaseline() {
        guard vpn.state == .idle, selectedTab == .gaming,
              let url = URL(string: "https://www.gstatic.com/generate_204") else { return }
        baselineTask?.cancel()
        IosComposeControllerKt.NimboGamingBaseline(milliseconds: 0)
        baselineTask = Task { @MainActor in
            let session = URLSession(configuration: .ephemeral)
            let start = ProcessInfo.processInfo.systemUptime
            let request = URLRequest(url: url, cachePolicy: .reloadIgnoringLocalCacheData, timeoutInterval: 3)
            let response = try? await session.data(for: request)
            session.invalidateAndCancel()
            guard !Task.isCancelled else { return }
            let ok = (response?.1 as? HTTPURLResponse)?.statusCode == 204
            let ms: Int32 = ok ? max(1, Int32((ProcessInfo.processInfo.systemUptime - start) * 1000)) : -1
            IosComposeControllerKt.NimboGamingBaseline(milliseconds: vpn.state == .idle ? ms : -2)
            do { try await Task.sleep(nanoseconds: 300_000_000_000) } catch { return }
            IosComposeControllerKt.NimboGamingBaseline(milliseconds: -2)
        }
    }

    // The sample follows the current system route. It is not game RTT or packet loss.
    @MainActor
    private func monitorGamingLatency() async {
        guard let endpoint = URL(string: "https://www.gstatic.com/generate_204") else { return }
        let session = URLSession(configuration: .ephemeral)
        defer { session.invalidateAndCancel() }
        var previousID: String?
        var nextActivity = Date.distantPast
        IosComposeControllerKt.NimboGamingSample(milliseconds: 0)
        while !Task.isCancelled {
            let server = NimboConfigurationStore.shared.activeServerID
            if previousID != server {
                IosComposeControllerKt.NimboGamingSample(milliseconds: 0)
                previousID = server
            }
            let start = ProcessInfo.processInfo.systemUptime
            var value: Int32 = -1
            do {
                let request = URLRequest(url: endpoint, cachePolicy: .reloadIgnoringLocalCacheData, timeoutInterval: 3)
                let (_, response) = try await session.data(for: request)
                if (response as? HTTPURLResponse)?.statusCode == 204 {
                    value = max(1, Int32((ProcessInfo.processInfo.systemUptime - start) * 1000))
                }
            } catch { if Task.isCancelled { return } }
            guard !Task.isCancelled, shouldPollMetrics, selectedTab == .gaming else { return }
            if server == NimboConfigurationStore.shared.activeServerID {
                IosComposeControllerKt.NimboGamingSample(milliseconds: value)
                if Date() >= nextActivity {
                    NimboLiveActivityBridge.recordLatency(Int(value))
                    nextActivity = Date().addingTimeInterval(16)
                }
            }
            let remaining = max(0.1, 4 - (ProcessInfo.processInfo.systemUptime - start))
            do { try await Task.sleep(nanoseconds: UInt64(remaining * 1_000_000_000)) }
            catch { return }
        }
    }

    private func selectServer(_ serverID: String, gaming: Bool) async {
        do {
            _ = try await vpn.selectServer(serverID, gaming: gaming)
            synchronizeComposeState()
        } catch {
            notify("error", NimboRedactor.redact(error.localizedDescription))
            await NimboDiagnostics.shared.record(
                .error,
                stage: .config,
                code: "IOS_SERVER_SELECTION_FAILED",
                message: NimboRedactor.redact(error.localizedDescription)
            )
        }
    }

    /// Настройки маршрутизации хранятся рядом с конфигурацией, поэтому после
    /// их изменения конфигурацию нужно передать в туннель заново. Действующее
    /// подключение при этом не рвём — новые правила вступят в силу при
    /// следующем.
    private func restageConfiguration() async {
        do {
            let snapshot = try await NimboSubscriptionRepository.shared.readPresentation()
            if let full = snapshot.full {
                try await vpn.stageConfiguration(data: full.sourceData)
                return
            }
            guard let profile = snapshot.profile, let selected = snapshot.selected else { return }
            try await vpn.stageConfiguration(
                data: NimboStagingPayload.make(for: selected, in: profile)
            )
        } catch {
            await NimboDiagnostics.shared.record(
                .warning,
                stage: .config,
                code: "IOS_ROUTING_RESTAGE_FAILED",
                message: NimboRedactor.redact(error.localizedDescription)
            )
            if let policyError = error as? NimboAdBlockingError {
                notify("error", policyError.localizedDescription)
            }
        }
    }

    /// Full configurations restore offline. Do not mutate a live tunnel's profile.
    private func restoreBackup(from url: URL) async {
        guard !isRefreshingSubscription else { return }
        guard vpn.state != .connected, vpn.state != .connecting,
              vpn.state != .preparing, vpn.state != .disconnecting else {
            notify("info", "Отключите VPN для восстановления резервной копии")
            return
        }
        isRefreshingSubscription = true
        var pingRestoredProfile = false
        IosComposeControllerKt.NimboUpdateIosSubscriptionRefreshing(refreshing: true)
        defer {
            isRefreshingSubscription = false
            IosComposeControllerKt.NimboUpdateIosSubscriptionRefreshing(refreshing: false)
            if pingRestoredProfile { Task { await measurePings() } }
        }
        do {
            try await retirePingsForSubscriptionChange()
            if let source = try NimboBackup.restore(from: url) {
                _ = try await NimboSubscriptionRepository.shared.importRemote(source)
            }
            synchronizeComposeState()
            pingRestoredProfile = (try await NimboSubscriptionRepository.shared.readPresentation()).full == nil
            notify("success", "Резервная копия восстановлена")
        } catch {
            notify("error", NimboRedactor.redact(error.localizedDescription))
            await NimboDiagnostics.shared.record(
                .warning,
                stage: .config,
                code: "IOS_BACKUP_RESTORE_FAILED",
                message: NimboRedactor.redact(error.localizedDescription)
            )
        }
    }

    /// Проверка обновлений.
    ///
    /// Поставить сборку сама iOS не даст — её подписывают снаружи. Всё
    /// остальное приложение делает само: узнаёт о версии, сообщает о ней и
    /// кладёт файл в «Файлы».
    ///
    /// Итог всегда виден подписью под кнопкой: молчание при отсутствии
    /// обновлений читалось как сломанная кнопка.
    private func checkForUpdate(manual: Bool = false) async {
        guard manual || NimboUpdateCenter.automaticCheckIsDue else { return }
        if manual {
            IosComposeControllerKt.NimboUpdateIosProgress(status: "Проверяю…", downloadStatus: "")
        }
        let result = await NimboUpdateChecker.check(
            currentVersion: NimboPlatformInfo.displayVersion,
            channel: NimboUpdateCenter.channel
        )
        NimboUpdateCenter.rememberCheck()

        switch result {
        case let .available(release):
            updateRelease = release
            updatePageUrl = release.pageUrl
            IosComposeControllerKt.NimboUpdateIosRelease(
                version: release.version,
                notes: String(release.notes.prefix(400))
            )
            let saved = release.assetName.flatMap(NimboUpdateCenter.downloadedFile(named:))
            IosComposeControllerKt.NimboUpdateIosProgress(
                status: "Установлена \(NimboPlatformInfo.displayVersion)",
                downloadStatus: saved == nil ? "" : "Уже скачано — открыть в «Файлах»"
            )
            updateFileUrl = nil
            await NimboUpdateCenter.announce(release)
            if manual { notify("info", "Доступна версия \(release.version)") }
        case .upToDate:
            updateRelease = nil
            updatePageUrl = nil
            IosComposeControllerKt.NimboUpdateIosRelease(version: "", notes: "")
            IosComposeControllerKt.NimboUpdateIosProgress(
                status: "Установлена последняя версия · канал \(NimboUpdateCenter.channel.title)",
                downloadStatus: ""
            )
        case .failed:
            IosComposeControllerKt.NimboUpdateIosProgress(
                status: "Не удалось связаться с GitHub",
                downloadStatus: ""
            )
        }
    }

    /// Загрузка файла сборки в папку приложения и окно обмена поверх неё.
    ///
    /// Установить `.ipa` приложение не может — этим занимается инструмент
    /// подписи, поэтому наша задача довести файл до «Файлов».
    private func downloadUpdate() async {
        showUpdateDownload = true
        guard !isDownloadingUpdate else { return }
        guard let release = updateRelease else {
            showUpdateDownload = false
            await checkForUpdate(manual: true)
            return
        }
        updateDownloadError = nil
        if let name = release.assetName, let saved = NimboUpdateCenter.downloadedFile(named: name) {
            updateFileUrl = saved
            return
        }
        updateFileUrl = nil
        isDownloadingUpdate = true
        defer { isDownloadingUpdate = false }
        IosComposeControllerKt.NimboUpdateIosProgress(
            status: "Доступна \(release.version)",
            downloadStatus: "Загружаю файл сборки…"
        )
        do {
            let url = try await NimboUpdateCenter.download(release)
            updateFileUrl = url
            IosComposeControllerKt.NimboUpdateIosProgress(
                status: "Доступна \(release.version)",
                downloadStatus: "Сохранено: \(url.lastPathComponent)"
            )
            notify("success", "Файл сборки сохранён в «Файлы» → Nimbo")
        } catch {
            updateDownloadError = NimboRedactor.redact(error.localizedDescription)
            IosComposeControllerKt.NimboUpdateIosProgress(
                status: "Доступна \(release.version)",
                downloadStatus: "Не удалось скачать: \(error.localizedDescription)"
            )
            notify("error", NimboRedactor.redact(error.localizedDescription))
        }
    }

    /// Сессия закрывается при отключении: ядро своей статистики наружу не
    /// отдаёт, поэтому итог берём из накопленных показаний интерфейса.
    private func finishSession() {
        guard let startedAt = sessionStartedAt else { return }
        sessionStartedAt = nil
        NimboSessionStore.append(
            NimboSession(
                startedAt: startedAt,
                endedAt: Date(),
                download: Int64(clamping: metrics.downloadTotal),
                upload: Int64(clamping: metrics.uploadTotal)
            )
        )
        publishSessions()
    }

    private func publishSessions() {
        let sessions = NimboSessionStore.all
        IosComposeControllerKt.NimboUpdateIosSessions(
            startedAt: sessions.map(\.startedAtLabel),
            durations: sessions.map(\.durationLabel),
            downloads: sessions.map { KotlinLong(longLong: $0.download) },
            uploads: sessions.map { KotlinLong(longLong: $0.upload) }
        )
    }

    /// Показания снимаются со счётчиков utun-интерфейса: пакеты идут мимо
    /// приложения, поэтому считать их самому нечем.
    @MainActor
    private func publishMetrics() async {
        guard !Task.isCancelled, shouldPollMetrics, !metricsRequestInFlight else { return }
        metricsRequestInFlight = true
        defer { metricsRequestInFlight = false }
        // Показания спрашиваем у расширения: оно знает свой интерфейс и свою
        // занятую память, а приложение — ни того, ни другого.
        let ticket = metricsGeneration
        let includeTelemetry = selectedTab == .stats
        let reported = await vpn.tunnelMetrics(includeTelemetry: includeTelemetry)
        // IPC может завершиться после сворачивания или смены VPN-сессии.
        guard !Task.isCancelled, shouldPollMetrics, metricsGeneration == ticket else { return }
        metrics.tick(reported: reported)
        if includeTelemetry && selectedTab == .stats {
            let telemetryJson = reported?.telemetry.flatMap { telemetry in
                (try? JSONSerialization.data(withJSONObject: telemetry.providerValue))
                    .flatMap { String(data: $0, encoding: .utf8) }
            }
            IosComposeControllerKt.NimboUpdateIosTrafficTelemetry(
                telemetryJson: telemetryJson,
                sessionAvailable: metrics.sessionAvailable,
                activeAdBlockingEnabled: reported?.activeAdBlockingEnabled.map { KotlinBoolean(bool: $0) }
            )
        }
        let durationLabel: String? = vpn.observedConnectedDate.map { connectedAt in
            let elapsed = max(0, Int(Date().timeIntervalSince(connectedAt)))
            return String(format: "%02d:%02d:%02d", elapsed / 3600, (elapsed / 60) % 60, elapsed % 60)
        }
        IosComposeControllerKt.NimboUpdateIosMetrics(
            uploadSpeed: Int64(clamping: metrics.uploadSpeed),
            downloadSpeed: Int64(clamping: metrics.downloadSpeed),
            uploadTotal: Int64(clamping: metrics.uploadTotal),
            downloadTotal: Int64(clamping: metrics.downloadTotal),
            uploadSamples: metrics.uploadSamples.map { KotlinLong(longLong: Int64(clamping: $0)) },
            downloadSamples: metrics.downloadSamples.map { KotlinLong(longLong: Int64(clamping: $0)) },
            memoryMb: Int32(metrics.memoryMb),
            memorySamples: metrics.memorySamples.map { KotlinInt(int: Int32($0)) },
            durationLabel: durationLabel
        )
    }

    /// Ссылки поддержки и сайта подписки открываются системным браузером.
    private func openExternalLink(_ value: String?) {
        guard let value, let url = URL(string: value),
              ["https", "http", "tg", "mailto"].contains(url.scheme?.lowercased() ?? "") else { return }
        UIApplication.shared.open(url)
    }

    private func synchronizeComposeState() {
        refreshComposeProfile(state: vpn.state)
    }

    // @Published emits in willSet: always bridge the received value, not vpn.state.
    private func synchronizeComposeState(state: VpnController.State) {
        let presentation = state.composePresentation
        IosComposeControllerKt.NimboUpdateIosConnectionState(
            vpnState: presentation.state,
            errorCode: presentation.code,
            errorMessage: presentation.message
        )
    }

    /// Profile reads/decoding belong to explicit profile refreshes. A tunnel
    /// transition must not synchronously reload Keychain or inspect native YAML.
    private func refreshComposeProfile(state: VpnController.State) {
        profilePresentationGeneration &+= 1
        let generation = profilePresentationGeneration
        profilePresentationTask?.cancel()
        profilePresentationTask = Task { @MainActor in
            do {
                let snapshot = try await NimboSubscriptionRepository.shared.readPresentation()
                guard !Task.isCancelled, profilePresentationGeneration == generation else { return }
                applyComposeProfile(snapshot, state: vpn.state)
                profilePresentationTask = nil
            } catch {
                guard !Task.isCancelled, profilePresentationGeneration == generation else { return }
                profilePresentationTask = nil
                await NimboDiagnostics.shared.record(.warning, stage: .config,
                    code: "IOS_PROFILE_PRESENTATION_FAILED", message: NimboRedactor.redact(error.localizedDescription))
            }
        }
    }

    private func applyComposeProfile(_ snapshot: NimboSubscriptionPresentationSnapshot, state: VpnController.State) {
        let presentation = state.composePresentation
        let full = snapshot.full
        if fullConfiguration != full {
            fullConfiguration = full
        }
        fullServerCount = snapshot.fullServerCount
        let profile = snapshot.profile
        let selected = snapshot.selected
        IosComposeControllerKt.NimboUpdateIosUiState(
            vpnState: presentation.state,
            errorCode: presentation.code,
            errorMessage: presentation.message,
            activeProfileName: snapshot.meta.title
                ?? profile?.title
                ?? "Подписка не добавлена",
            activeServerName: full.map { $0.groupSelections.sorted(by: { $0.key < $1.key }).first?.value ?? "Mihomo · Авто" } ?? selected?.name ?? "Выберите сервер",
            serverCount: Int32(full == nil ? (profile?.servers.count ?? 0) : fullServerCount),
            profileCount: Int32(profile == nil ? 0 : 1),
            deviceName: NimboPlatformInfo.device,
            systemName: NimboPlatformInfo.system,
            appVersion: NimboPlatformInfo.displayVersion,
            profileJson: snapshot.profileJSON,
            activeServerId: snapshot.activeServerID
        )

        let meta = snapshot.meta
        IosComposeControllerKt.NimboUpdateIosProfileMeta(
            title: meta.title,
            trafficLabel: meta.trafficLabel,
            expiryLabel: meta.expiryLabel,
            updatedLabel: profile == nil ? "" : meta.updatedLabel,
            announce: meta.announce ?? ""
        )
        IosComposeControllerKt.NimboUpdateIosSubscriptionDetails(
            usedTraffic: meta.usedTraffic,
            totalTraffic: meta.totalTraffic,
            supportUrl: meta.supportUrl,
            websiteUrl: meta.websiteUrl
        )
    }

    private func refreshSubscription(manual: Bool = true) async {
        guard !isRefreshingSubscription else { return }
        guard vpn.state != .connected, vpn.state != .connecting,
              vpn.state != .preparing, vpn.state != .disconnecting else {
            if manual { notify("info", "Отключите VPN для обновления подписки") }
            return
        }
        isRefreshingSubscription = true
        var refreshed = false
        IosComposeControllerKt.NimboUpdateIosSubscriptionRefreshing(refreshing: true)
        defer {
            isRefreshingSubscription = false
            IosComposeControllerKt.NimboUpdateIosSubscriptionRefreshing(refreshing: false)
            if refreshed && pingAfterRefresh { Task { await measurePings() } }
        }
        if manual { notify("info", "Обновление подписки…") }
        do {
            try await retirePingsForSubscriptionChange()
            let profile = try await NimboSubscriptionRepository.shared.refresh()
            refreshed = true
            // Обновление не требует прав VPN. Свежая конфигурация передаётся
            // расширению непосредственно перед подключением.
            synchronizeComposeState()
            if manual { notify("success", "Подписка обновлена: \(profile.servers.count) серверов") }
            IosComposeControllerKt.NimboPushIosBurst(trigger: "activity")
            await NimboDiagnostics.shared.record(
                .info,
                stage: .config,
                code: "IOS_SUBSCRIPTION_REFRESHED",
                message: "Подписка обновлена и показана в интерфейсе",
                metadata: ["servers": "\(profile.servers.count)"]
            )
        } catch {
            // Молчаливая неудача хуже ошибки: человек жмёт обновление и не
            // понимает, произошло ли что-нибудь.
            if manual { notify("error", NimboRedactor.redact(error.localizedDescription)) }
            await NimboDiagnostics.shared.record(
                .error,
                stage: .config,
                code: "IOS_SUBSCRIPTION_REFRESH_FAILED",
                message: NimboRedactor.redact(error.localizedDescription)
            )
        }
    }

    /// No native call or task.value wait on MainActor. A stuck probe keeps real
    /// ownership and produces a bounded busy error instead of a UI deadlock.
    private func retirePingsForSubscriptionChange() async throws {
        benchmarkTask?.cancel()
        let previous = pingTask ?? retiringPingTask
        pingRunID = nil
        pingTargetID = nil
        pingTask = nil
        retiringPingTask = previous
        previous?.cancel()
        IosComposeControllerKt.NimboUpdateIosPings(serverIds: [], values: [], inProgress: false)
        await NimboDiagnostics.shared.record(.info, stage: .config,
            code: "IOS_SUBSCRIPTION_PING_RETIRE", message: "Останавливаем диагностику перед изменением профиля")
        guard await NimboDiagnosticProbe.waitUntilIdle(timeout: 3) else {
            throw NimboSubscriptionRepositoryError.diagnosticStillRunning
        }
    }

    private func openSystemSettings() {
        guard let url = URL(string: UIApplication.openSettingsURLString) else { return }
        UIApplication.shared.open(url)
    }
}

private extension VpnController.State {
    var composePresentation: (state: String, code: String?, message: String?) {
        switch self {
        case .idle: ("idle", nil, nil)
        case .preparing: ("preparing", nil, nil)
        case .connecting: ("connecting", nil, nil)
        case .connected: ("connected", nil, nil)
        case .disconnecting: ("disconnecting", nil, nil)
        case let .failed(code, message): ("failed", code, message)
        }
    }
}

extension Notification.Name {
    static let nimboToggleVpn = Notification.Name("com.nimbo.action.toggle-vpn")
    static let nimboAddProfile = Notification.Name("com.nimbo.action.add-profile")
    static let nimboRefreshProfile = Notification.Name("com.nimbo.action.refresh-profile")
    static let nimboProfileSettings = Notification.Name("com.nimbo.action.profile-settings")
    static let nimboSaveAppRule = Notification.Name("com.nimbo.action.save-app-rule")
    static let nimboDiagnostics = Notification.Name("com.nimbo.action.diagnostics")
    static let nimboNetworkCheck = Notification.Name("com.nimbo.action.network-check")
    static let nimboAbout = Notification.Name("com.nimbo.action.about")
    static let nimboSystemSettings = Notification.Name("com.nimbo.action.system-settings")
    static let nimboOpenCoreSettings = Notification.Name("com.nimbo.action.open-core-settings")
    static let nimboSelectServer = Notification.Name("com.nimbo.action.select-server")
    static let nimboConnectFastest = Notification.Name("com.nimbo.action.connect-fastest")
    static let nimboCopyText = Notification.Name("com.nimbo.action.copy-text")
    static let nimboExportModule = Notification.Name("com.nimbo.action.export-module")
    static let nimboPingAll = Notification.Name("com.nimbo.action.ping-all")
    static let nimboImportSubscription = Notification.Name("com.nimbo.action.import-subscription")
    static let nimboImportClipboard = Notification.Name("com.nimbo.action.import-clipboard")
    static let nimboImportFile = Notification.Name("com.nimbo.action.import-file")
    static let nimboScanQr = Notification.Name("com.nimbo.action.scan-qr")
    static let nimboOpenUrl = Notification.Name("com.nimbo.action.open-url")
    static let nimboRouting = Notification.Name("com.nimbo.action.routing")
    static let nimboOpenScreen = Notification.Name("com.nimbo.action.open-screen")
    static let nimboOpenUpdate = Notification.Name("com.nimbo.action.open-update")
    static let nimboCheckUpdate = Notification.Name("com.nimbo.action.check-update")
    static let nimboDownloadUpdate = Notification.Name("com.nimbo.action.download-update")
    static let nimboExportBackup = Notification.Name("com.nimbo.action.export-backup")
    static let nimboImportBackup = Notification.Name("com.nimbo.action.import-backup")
    static let nimboOpenSync = Notification.Name("com.nimbo.action.open-sync")
}
