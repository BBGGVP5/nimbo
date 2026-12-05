import NetworkExtension
import NimboShared
import SwiftUI
import UIKit

extension Notification.Name {
    /// Kotlin сообщает, что серверы, пинги или состояние VPN поменялись (см. IosComposeController.kt).
    static let nimboHomeMapChanged = Notification.Name("com.nimbo.home-map.changed")
}

/// Снимок для карты: то же, что видит Compose-главная, без собственного источника данных.
struct NimboHomeMapSnapshot: Decodable, Equatable {
    struct Server: Decodable, Equatable, Identifiable {
        let id: String
        let name: String
        let description: String
        let ping: Int?
    }

    var vpnState: String
    var activeServerId: String?
    var activeServerName: String
    var pingInProgress: Bool
    var connectionDuration: String?
    var downloadSpeed: Int64?
    var uploadSpeed: Int64?
    var downloadTotal: Int64?
    var uploadTotal: Int64?
    var memoryMb: Int?
    var adBlockingEnabled: Bool?
    var routingDns: String?
    var servers: [Server]

    static let empty = NimboHomeMapSnapshot(vpnState: "idle", activeServerId: nil,
                                            activeServerName: "", pingInProgress: false,
                                            connectionDuration: nil, downloadSpeed: nil, uploadSpeed: nil,
                                            downloadTotal: nil, uploadTotal: nil, memoryMb: nil,
                                            adBlockingEnabled: nil, routingDns: nil, servers: [])

    static func current() -> NimboHomeMapSnapshot {
        let json = IosComposeControllerKt.NimboIosHomeMapJson()
        guard let data = json.data(using: .utf8),
              let decoded = try? JSONDecoder().decode(NimboHomeMapSnapshot.self, from: data) else { return .empty }
        return decoded
    }

    var activeServer: Server? { servers.first { $0.id == activeServerId } }
}

/// Флаг страны на карте: все серверы этой страны в одной точке.
private struct NimboMapMarker: Identifiable, Equatable {
    let code: String
    let point: NimboGeoPoint
    let serverIDs: [String]
    /// Сервер, который выберется по нажатию на флаг: самый быстрый из замеренных.
    let preferredServerID: String
    let isActive: Bool
    var id: String { code }
}

private enum NimboRoutePhase: Equatable {
    case idle, connecting, connected, disconnecting
}

/// Плавный переход по кадровым часам: никаких таймеров, только время кадра.
private struct NimboTween<Value: Equatable>: Equatable {
    var from: Value
    var to: Value
    var start: Date
    var duration: Double

    func fraction(at date: Date) -> Double {
        guard duration > 0 else { return 1 }
        return nimboSmoothstep(date.timeIntervalSince(start) / duration)
    }
}

private func nimboSmoothstep(_ value: Double) -> Double {
    let t = min(max(value, 0), 1)
    return t * t * (3 - 2 * t)
}

private func nimboClamp01(_ value: Double) -> Double { min(max(value, 0), 1) }

/// Главный экран в виде карты: точки суши, флаги серверов, маршрут «вы здесь» → страна выхода.
struct NimboMapHomeView: View {
    @EnvironmentObject private var vpn: VpnController
    @Environment(\.colorScheme) private var colorScheme
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @Environment(\.scenePhase) private var scenePhase
    @AppStorage("com.nimbo.appearance.accentHex") private var accentHex = "E8E8E8"
    @AppStorage("com.nimbo.appearance.homeMapGlobe") private var isGlobe = false
    @AppStorage("com.nimbo.appearance.seasonalTheme") private var seasonalTheme = "default"
    @State private var snapshot = NimboHomeMapSnapshot.empty

    /// Страна выхода по cloudflare trace; nil — не знаем, используем страну сервера.
    @State private var exitCountry: String?

    /// Окно, выбранное пальцем; nil — авто-окно по маршруту.
    @State private var userViewport: NimboMapViewport?
    @State private var gestureBase: NimboMapViewport?
    @State private var pinchScale: Double?
    @State private var dragOffset: CGSize?
    @State private var viewportTween: NimboTween<NimboMapViewport>?
    @State private var settledViewport: NimboMapViewport?

    /// Углы вращения 3D-глобуса и анти-дребезг переключения Карта ↔ 3D-шар.
    @State private var globeLon: Double = 32
    @State private var globeLat: Double = 34
    @State private var globeDragBase: (lon: Double, lat: Double)?
    @State private var globeTween: NimboTween<NimboGeoPoint>?
    @State private var lastModeSwitchAt = Date.distantPast

    /// Конец дуги перетекает к новой точке, а не перерисовывается с нуля.
    @State private var endTween: NimboTween<NimboGeoPoint>?
    @State private var settledEnd: NimboGeoPoint?

    @State private var lastPhase: NimboRoutePhase?
    @State private var drawInStart = Date.distantPast
    @State private var retractStart: Date?

    var bottomInset: CGFloat = 0
    var onOpenProfiles: () -> Void = {}

    var body: some View {
        VStack(alignment: .leading, spacing: 12) {
            header
            mapCard.layoutPriority(1)
            serverCard
            liveTelemetryRow
            if case let .failed(_, message) = vpn.state {
                Text(NimboRedactor.redact(message))
                    .nimboFont(13, relativeTo: .footnote)
                    .foregroundStyle(NimboNative.error)
                    .lineLimit(3)
                    .frame(maxWidth: .infinity, alignment: .leading)
            }
            connectButton
        }
        .padding(.horizontal, 16)
        .padding(.top, 6)
        .padding(.bottom, bottomInset + 8)
        .frame(maxWidth: 680)
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .foregroundStyle(NimboNative.ink)
        .background {
            ZStack {
                NimboNative.canvas.ignoresSafeArea()
                if seasonalTheme == "new_year" {
                    NimboSwiftSnowOverlay(dark: colorScheme == .dark, reduceMotion: reduceMotion)
                        .ignoresSafeArea()
                        .allowsHitTesting(false)
                }
            }
        }
        .onAppear {
            reload()
            lastPhase = routePhase
            settledEnd = routeTarget
            centerGlobeOnRoute(animated: false)
        }
        // Стабильный издатель без операторов, как у остальных уведомлений в RootView.
        .onReceive(NotificationCenter.default.publisher(for: .nimboHomeMapChanged)) { _ in
            if Thread.isMainThread { reload() } else { DispatchQueue.main.async { reload() } }
        }
        // onChange сравнивает значения при пересчёте вида; это не подписка на издатель VPN.
        .onChange(of: routePhase) { handlePhaseChange($0) }
        .onChange(of: routeTarget) { handleTargetChange($0) }
        .task(id: exitProbeKey) { await probeExitCountry(key: exitProbeKey) }
    }

    private func reload() {
        let next = NimboHomeMapSnapshot.current()
        if next != snapshot { snapshot = next }
    }

    // MARK: - Модель маршрута

    private var routePhase: NimboRoutePhase {
        switch vpn.state {
        case .connected: .connected
        case .preparing, .connecting: .connecting
        case .disconnecting: .disconnecting
        case .idle, .failed: .idle
        }
    }

    private var here: NimboGeoPoint { NimboWorldMap.shared?.here() ?? NimboWorldMap.fallbackHere }

    private var markers: [NimboMapMarker] {
        guard let map = NimboWorldMap.shared else { return [] }
        var order: [String] = []
        var grouped: [String: [NimboHomeMapSnapshot.Server]] = [:]
        for server in snapshot.servers {
            guard let code = NimboServerCountry.code(name: server.name, description: server.description),
                  map.countries[code] != nil else { continue }
            if grouped[code] == nil { order.append(code) }
            grouped[code, default: []].append(server)
        }
        return order.compactMap { code in
            guard let servers = grouped[code], let point = map.countries[code], let first = servers.first else { return nil }
            let fastest = servers.filter { ($0.ping ?? -1) > 0 }.min { ($0.ping ?? 0) < ($1.ping ?? 0) }
            return NimboMapMarker(code: code, point: point, serverIDs: servers.map(\.id),
                                  preferredServerID: (fastest ?? first).id,
                                  isActive: servers.contains { $0.id == snapshot.activeServerId })
        }
    }

    private var serverCode: String? {
        snapshot.activeServer.flatMap { NimboServerCountry.code(name: $0.name, description: $0.description) }
    }

    /// Страна выхода известна только в подключённой сессии.
    private var exitCode: String? { routePhase == .connected ? exitCountry : nil }

    /// Конец дуги: реальная страна выхода, иначе страна выбранного сервера.
    private var routeTarget: NimboGeoPoint? {
        let countries = NimboWorldMap.shared?.countries ?? [:]
        if let exitCode, let point = countries[exitCode] { return point }
        if let serverCode, let point = countries[serverCode] { return point }
        return nil
    }

    private var exitProbeKey: String {
        guard routePhase == .connected else { return "off" }
        let connectedAt = vpn.manager?.connection.connectedDate?.timeIntervalSince1970 ?? 0
        return "\(snapshot.activeServerId ?? "auto")|\(Int(connectedAt))"
    }

    private func probeExitCountry(key: String) async {
        guard key != "off" else {
            if exitCountry != nil { exitCountry = nil }
            return
        }
        exitCountry = nil
        // Даём туннелю устояться после подключения или смены сервера.
        try? await Task.sleep(nanoseconds: 1_200_000_000)
        guard !Task.isCancelled else { return }
        let code = await NimboExitCountryProbe.country(sessionKey: key)
        guard !Task.isCancelled, let code else { return }
        if exitCountry != code { exitCountry = code }
    }

    private func handlePhaseChange(_ phase: NimboRoutePhase) {
        let now = Date()
        let previous = lastPhase ?? phase
        if (previous == .connected || previous == .connecting) && (phase == .idle || phase == .disconnecting) {
            if retractStart == nil || previous != .disconnecting { retractStart = now }
        }
        if phase == .connecting || (phase == .connected && previous != .connecting) {
            drawInStart = now
            retractStart = nil
        }
        if phase == .connected { retractStart = nil }
        // При подключении окно само подлетает к маршруту.
        if phase != previous { userViewport = nil }
        lastPhase = phase
    }

    private func handleTargetChange(_ target: NimboGeoPoint?) {
        let now = Date()
        let current = endTween.map { $0.from.interpolated(to: $0.to, fraction: $0.fraction(at: now)) } ?? settledEnd
        if let current, let target, current != target, !reduceMotion {
            endTween = NimboTween(from: current, to: target, start: now, duration: 0.8)
        } else {
            endTween = nil
            if current == nil && target != nil { drawInStart = now }
        }
        settledEnd = target
        userViewport = nil
    }

    private func displayedEnd(at date: Date) -> NimboGeoPoint? {
        guard let target = routeTarget else { return nil }
        guard let tween = endTween, tween.to == target else { return target }
        return tween.from.interpolated(to: tween.to, fraction: tween.fraction(at: date))
    }

    // MARK: - Окно карты

    private func autoViewport(size: CGSize) -> NimboMapViewport {
        let aspect = Double(size.width / max(size.height, 1))
        var points = [here]
        if let target = routeTarget { points.append(target) }
        return NimboMapViewport.fitting(points, aspect: aspect, minLonSpan: 25)
    }

    private func displayedViewport(base: NimboMapViewport, at date: Date) -> NimboMapViewport {
        guard let tween = viewportTween, tween.to == base else { return base }
        return tween.from.interpolated(to: tween.to, fraction: tween.fraction(at: date))
    }

    private func handleViewportChange(_ base: NimboMapViewport) {
        let now = Date()
        let current = viewportTween.map { $0.from.interpolated(to: $0.to, fraction: $0.fraction(at: now)) } ?? settledViewport
        if gestureBase == nil, !reduceMotion, let current, current != base {
            viewportTween = NimboTween(from: current, to: base, start: now, duration: 0.75)
        } else {
            viewportTween = nil
        }
        settledViewport = base
    }

    private func isAnimatingTransition(at date: Date) -> Bool {
        if let tween = viewportTween, date.timeIntervalSince(tween.start) < tween.duration { return true }
        if let tween = endTween, date.timeIntervalSince(tween.start) < tween.duration { return true }
        if let tween = globeTween, date.timeIntervalSince(tween.start) < tween.duration { return true }
        if let retractStart, date.timeIntervalSince(retractStart) < 1.4 { return true }
        return false
    }

    private func displayedGlobeAngles(at date: Date) -> (lon: Double, lat: Double) {
        guard let tween = globeTween else { return (globeLon, globeLat) }
        let p = tween.from.interpolated(to: tween.to, fraction: tween.fraction(at: date))
        return (p.lon, p.lat)
    }

    private func centerGlobeOnRoute(animated: Bool) {
        let target: NimboGeoPoint
        if let end = routeTarget {
            target = NimboGeoPoint(lat: (here.lat + end.lat) / 2, lon: (here.lon + end.lon) / 2)
        } else {
            target = here
        }
        let clampedLat = min(max(target.lat, -65), 65)
        let goal = NimboGeoPoint(lat: clampedLat, lon: target.lon)
        if animated && !reduceMotion {
            let now = Date()
            let cur = displayedGlobeAngles(at: now)
            globeTween = NimboTween(from: NimboGeoPoint(lat: cur.lat, lon: cur.lon), to: goal, start: now, duration: 0.55)
        } else {
            globeTween = nil
        }
        globeLon = goal.lon
        globeLat = goal.lat
    }

    private func switchGlobeMode(_ nextGlobe: Bool, focus: NimboGeoPoint? = nil, enforceCooldown: Bool = true) {
        let now = Date()
        if enforceCooldown && now.timeIntervalSince(lastModeSwitchAt) < 0.45 { return }
        guard isGlobe != nextGlobe else { return }
        lastModeSwitchAt = now
        gestureBase = nil
        pinchScale = nil
        dragOffset = nil
        globeDragBase = nil
        if nextGlobe {
            if let anchor = focus ?? userViewport?.center ?? settledViewport?.center {
                globeLon = anchor.lon
                globeLat = min(max(anchor.lat, -65), 65)
                globeTween = nil
            } else {
                centerGlobeOnRoute(animated: false)
            }
        } else {
            if let anchor = focus {
                userViewport = .centered(anchor, lonSpan: 95, latSpan: 58)
            } else {
                let angles = displayedGlobeAngles(at: now)
                userViewport = .centered(NimboGeoPoint(lat: angles.lat, lon: angles.lon), lonSpan: 115, latSpan: 68)
            }
        }
        if reduceMotion {
            isGlobe = nextGlobe
        } else {
            withAnimation(.spring(response: 0.34, dampingFraction: 0.84)) {
                isGlobe = nextGlobe
            }
        }
    }

    private func zoomMapByButton(zoomIn: Bool, base: NimboMapViewport) {
        if isGlobe {
            if zoomIn { switchGlobeMode(false, enforceCooldown: false) }
            return
        }
        let current = displayedViewport(base: base, at: Date())
        if !zoomIn && (current.lonSpan >= 285 || current.latSpan >= 112) {
            switchGlobeMode(true, focus: current.center, enforceCooldown: false)
            return
        }
        userViewport = current.zoomed(by: zoomIn ? 1.65 : 0.60)
    }

    // MARK: - Карта и 3D-шар

    private var mapCard: some View {
        GeometryReader { geometry in
            let size = geometry.size
            let base = userViewport ?? autoViewport(size: size)
            let pins = markers
            let phase = routePhase
            let needsFullRefresh = phase != .idle || isAnimatingTransition(at: Date()) || globeDragBase != nil || gestureBase != nil
            TimelineView(.animation(minimumInterval: needsFullRefresh ? nil : (1.0 / 30.0),
                                    paused: reduceMotion || scenePhase != .active)) { timeline in
                let now = timeline.date
                if isGlobe {
                    let angles = displayedGlobeAngles(at: now)
                    Canvas { context, canvasSize in
                        NimboGlobePainter(
                            globeLand: NimboWorldMap.shared?.globeLand ?? [],
                            markers: pins,
                            here: here,
                            end: displayedEnd(at: now),
                            rotLon: angles.lon,
                            rotLat: angles.lat,
                            phase: phase,
                            now: now,
                            motion: !reduceMotion,
                            drawInStart: drawInStart,
                            retractStart: retractStart,
                            dark: colorScheme == .dark,
                            accent: accent,
                            onAccent: accentInk,
                            panel: NimboNative.panel,
                            border: NimboNative.border,
                            ink: NimboNative.ink,
                            secondary: NimboNative.secondary
                        ).draw(in: &context, size: canvasSize)
                    }
                    .transition(.opacity.combined(with: .scale(scale: 0.92)))
                } else {
                    let viewport = displayedViewport(base: base, at: now)
                    let scene = NimboMapScene(markers: pins, here: here, end: displayedEnd(at: now),
                                              viewport: viewport, size: size)
                    ZStack {
                        NimboMapDots(land: NimboWorldMap.shared?.land ?? [], step: NimboWorldMap.shared?.step ?? 1,
                                     viewport: viewport, size: size, route: scene.routePolyline,
                                     color: colorScheme == .dark ? Color.white.opacity(0.18) : Color.black.opacity(0.14),
                                     routeColor: accent.opacity(phase == .connected ? 0.6 : 0.32),
                                     vignette: NimboNative.panel)
                            .equatable()
                        Canvas { context, _ in
                            NimboMapPainter(scene: scene, phase: phase, now: now, motion: !reduceMotion,
                                            drawInStart: drawInStart, retractStart: retractStart,
                                            accent: accent, onAccent: accentInk, panel: NimboNative.panel,
                                            border: NimboNative.border, ink: NimboNative.ink,
                                            secondary: NimboNative.secondary)
                                .draw(in: &context)
                        }
                    }
                    .transition(.opacity.combined(with: .scale(scale: 1.04)))
                }
            }
            .frame(width: size.width, height: size.height)
            .contentShape(Rectangle())
            .gesture(SimultaneousGesture(pinchGesture(size: size, base: base), dragGesture(size: size, base: base)))
            .simultaneousGesture(
                SpatialTapGesture(count: 2).onEnded { _ in
                    if isGlobe {
                        centerGlobeOnRoute(animated: true)
                    } else {
                        userViewport = nil
                    }
                }
                .exclusively(before: SpatialTapGesture().onEnded { value in
                    if isGlobe {
                        handleGlobeTap(at: value.location, size: size, pins: pins)
                    } else {
                        handleTap(at: value.location, size: size, base: base, pins: pins)
                    }
                })
            )
            .onAppear { settledViewport = base }
            .onChange(of: base) { handleViewportChange($0) }
            .overlay(alignment: .topTrailing) {
                Button {
                    switchGlobeMode(!isGlobe, focus: isGlobe ? nil : base.center, enforceCooldown: false)
                } label: {
                    HStack(spacing: 5) {
                        Image(systemName: isGlobe ? "map" : "globe")
                            .font(.system(size: 12, weight: .semibold))
                        Text(isGlobe ? "Карта" : "3D-шар")
                            .nimboFont(12, relativeTo: .caption, weight: .semibold)
                    }
                    .padding(.horizontal, 10)
                    .padding(.vertical, 7)
                    .background(NimboNative.panel.opacity(0.92), in: Capsule())
                    .overlay(Capsule().strokeBorder(NimboNative.border, lineWidth: 1))
                }
                .buttonStyle(.plain)
                .padding(10)
                .accessibilityLabel(isGlobe ? "Переключить на плоскую карту" : "Переключить на 3D-шар")
            }
            .overlay(alignment: .bottomTrailing) {
                VStack(spacing: 6) {
                    mapControlButton(systemImage: "plus", label: isGlobe ? "Раскрыть плоскую карту" : "Приблизить карту") {
                        zoomMapByButton(zoomIn: true, base: base)
                    }
                    mapControlButton(systemImage: "minus", label: isGlobe ? "Режим 3D-шара" : "Отдалить карту") {
                        zoomMapByButton(zoomIn: false, base: base)
                    }
                    if userViewport != nil || isGlobe {
                        mapControlButton(systemImage: "scope", label: "Вернуть к маршруту") {
                            if isGlobe {
                                centerGlobeOnRoute(animated: true)
                            } else {
                                userViewport = nil
                            }
                        }
                    }
                }
                .padding(10)
            }
        }
        .frame(minHeight: 280, maxHeight: .infinity)
        .background(NimboNative.panel, in: RoundedRectangle(cornerRadius: 24, style: .continuous))
        .clipShape(RoundedRectangle(cornerRadius: 24, style: .continuous))
        .overlay(RoundedRectangle(cornerRadius: 24, style: .continuous).strokeBorder(NimboNative.border, lineWidth: 1))
        .accessibilityElement(children: .contain)
        .accessibilityLabel(Text(mapAccessibilityLabel))
        .accessibilityActions {
            ForEach(markers) { marker in
                Button(markerLabel(marker)) {
                    NotificationCenter.default.post(name: .nimboSelectServer, object: marker.preferredServerID)
                }
            }
        }
    }

    private func mapControlButton(systemImage: String, label: String, action: @escaping () -> Void) -> some View {
        Button(action: action) {
            Image(systemName: systemImage)
                .font(.system(size: 14, weight: .semibold))
                .frame(width: 34, height: 34)
                .background(NimboNative.panel.opacity(0.92), in: Circle())
                .overlay(Circle().strokeBorder(NimboNative.border, lineWidth: 1))
        }
        .buttonStyle(.plain)
        .accessibilityLabel(label)
    }

    private func pinchGesture(size: CGSize, base: NimboMapViewport) -> some Gesture {
        MagnificationGesture()
            .onChanged { value in
                if isGlobe {
                    if value > 1.24 {
                        switchGlobeMode(false, enforceCooldown: true)
                    }
                    return
                }
                if gestureBase == nil { gestureBase = displayedViewport(base: base, at: Date()) }
                pinchScale = Double(value)
                if let start = gestureBase {
                    let preview = start.zoomed(by: Double(value))
                    if value < 0.84 && (preview.lonSpan >= 300 || preview.latSpan >= 116) {
                        switchGlobeMode(true, focus: preview.center, enforceCooldown: true)
                        return
                    }
                }
                applyGesture(size: size)
            }
            .onEnded { value in
                if isGlobe { return }
                if let start = gestureBase { gestureBase = start.zoomed(by: Double(value)) }
                pinchScale = nil
                finishGestureIfIdle(size: size)
            }
    }

    private func dragGesture(size: CGSize, base: NimboMapViewport) -> some Gesture {
        DragGesture(minimumDistance: 5)
            .onChanged { value in
                if isGlobe {
                    globeTween = nil
                    if globeDragBase == nil { globeDragBase = (globeLon, globeLat) }
                    if let start = globeDragBase {
                        let scale = max(min(size.width, size.height), 120)
                        let dLon = -Double(value.translation.width / scale) * 145.0
                        let dLat = Double(value.translation.height / scale) * 120.0
                        globeLon = (start.lon + dLon).truncatingRemainder(dividingBy: 360)
                        globeLat = min(max(start.lat + dLat, -75), 75)
                    }
                    return
                }
                if gestureBase == nil { gestureBase = displayedViewport(base: base, at: Date()) }
                dragOffset = value.translation
                applyGesture(size: size)
            }
            .onEnded { value in
                if isGlobe {
                    globeDragBase = nil
                    return
                }
                if let start = gestureBase {
                    // Сдвиг делался поверх зума: переводим его в масштаб исходного окна.
                    let scale = pinchScale ?? 1
                    gestureBase = start.panned(by: CGSize(width: value.translation.width / scale,
                                                          height: value.translation.height / scale), in: size)
                }
                dragOffset = nil
                finishGestureIfIdle(size: size)
            }
    }

    private func handleGlobeTap(at location: CGPoint, size: CGSize, pins: [NimboMapMarker]) {
        let angles = displayedGlobeAngles(at: Date())
        let center = CGPoint(x: size.width / 2, y: size.height / 2)
        let radius = min(size.width, size.height) * 0.43
        let lonR = angles.lon * .pi / 180.0
        let latR = angles.lat * .pi / 180.0
        let cosLon = cos(lonR), sinLon = sin(lonR)
        let cosLat = cos(latR), sinLat = sin(latR)
        var best: (NimboMapMarker, CGFloat)?
        for marker in pins {
            guard let proj = NimboGlobeMath.project(
                NimboGlobeMath.unitVec(marker.point),
                cosLon: cosLon, sinLon: sinLon, cosLat: cosLat, sinLat: sinLat,
                center: center, radius: radius
            ), proj.depth > 0.05 else { continue }
            let dist = NimboMapScene.distance(proj.point, location)
            if dist <= 28, (best == nil || dist < best!.1) {
                best = (marker, dist)
            }
        }
        guard let picked = best?.0 else { return }
        if !picked.isActive {
            NotificationCenter.default.post(name: .nimboSelectServer, object: picked.preferredServerID)
        } else {
            switchGlobeMode(false, focus: picked.point, enforceCooldown: false)
        }
    }

    private func applyGesture(size: CGSize) {
        guard let start = gestureBase else { return }
        userViewport = start.zoomed(by: pinchScale ?? 1).panned(by: dragOffset ?? .zero, in: size)
    }

    private func finishGestureIfIdle(size: CGSize) {
        if pinchScale == nil && dragOffset == nil {
            if let start = gestureBase { userViewport = start }
            gestureBase = nil
        } else {
            applyGesture(size: size)
        }
    }

    private func handleTap(at location: CGPoint, size: CGSize, base: NimboMapViewport, pins: [NimboMapMarker]) {
        let viewport = displayedViewport(base: base, at: Date())
        let scene = NimboMapScene(markers: pins, here: here, end: displayedEnd(at: Date()), viewport: viewport, size: size)
        guard let cluster = scene.cluster(at: location) else { return }
        if cluster.edgeDirection != nil {
            // Стрелка у края: перелёт к дальнему серверу с тем же масштабом.
            userViewport = .centered(cluster.main.point, lonSpan: viewport.lonSpan, latSpan: viewport.latSpan)
        } else if cluster.members.count > 1 {
            // Кластер: приблизить, чтобы флаги разошлись.
            userViewport = viewport.zoomed(by: 2.4, around: viewport.unproject(cluster.center, in: size))
        } else if !cluster.isActive {
            NotificationCenter.default.post(name: .nimboSelectServer, object: cluster.main.preferredServerID)
        }
    }

    private var mapAccessibilityLabel: String {
        let destination = exitCode.flatMap { NimboServerCountry.displayName(for: $0) }
            ?? serverCode.flatMap { NimboServerCountry.displayName(for: $0) }
        guard let destination else { return "Карта серверов" }
        return routePhase == .connected ? "Карта: трафик идёт в \(destination)" : "Карта: маршрут до \(destination)"
    }

    private func markerLabel(_ marker: NimboMapMarker) -> String {
        let name = NimboServerCountry.displayName(for: marker.code) ?? marker.code
        return marker.serverIDs.count > 1 ? "\(name), серверов: \(marker.serverIDs.count)" : name
    }

    // MARK: - Шапка, карточка, кнопка

    private var header: some View {
        HStack(alignment: .center, spacing: 10) {
            Text("nimbo").nimboFont(26, relativeTo: .title, weight: .bold)
            Spacer(minLength: 8)
            statusPill
        }
    }

    private var statusPill: some View {
        let (text, color): (String, Color) = switch vpn.state {
        case .connected: ("Подключено", NimboNative.success)
        case .preparing, .connecting: ("Подключение…", accent)
        case .disconnecting: ("Отключение…", NimboNative.secondary)
        case .failed: ("Не удалось подключиться", NimboNative.error)
        case .idle: ("Не подключено", NimboNative.secondary)
        }
        return HStack(spacing: 6) {
            Circle().fill(color).frame(width: 7, height: 7)
            Text(text).nimboFont(12, relativeTo: .caption, weight: .semibold)
        }
        .padding(.horizontal, 10)
        .padding(.vertical, 6)
        .background(NimboNative.panel, in: Capsule())
        .overlay(Capsule().strokeBorder(NimboNative.border, lineWidth: 1))
        .accessibilityElement(children: .combine)
    }

    private var serverCard: some View {
        let server = snapshot.activeServer
        let code = serverCode
        let serverName = cleanName(server?.name ?? snapshot.activeServerName)
        let title: String
        let subtitle: String
        if snapshot.servers.isEmpty {
            title = "Нет серверов"
            subtitle = "Добавьте подписку, чтобы выбрать сервер"
        } else if server == nil {
            title = snapshot.activeServerId == "nimbo:auto" ? "Автовыбор" : "Сервер не выбран"
            subtitle = snapshot.activeServerId == "nimbo:auto" ? "Самый быстрый из проверенных" : "Нажмите, чтобы выбрать"
        } else {
            title = NimboServerCountry.displayName(for: code) ?? serverName
            subtitle = serverName
        }
        // «Выход: …», когда реальная страна не совпадает с флагом сервера (обходы, автовыбор).
        let exitLine: String? = exitCode.flatMap { exit in
            guard exit != code else { return nil }
            return "Выход: \(NimboServerCountry.displayName(for: exit) ?? exit)"
        }
        return Button {
            if snapshot.servers.isEmpty {
                NotificationCenter.default.post(name: .nimboAddProfile, object: nil)
            } else {
                onOpenProfiles()
            }
        } label: {
            HStack(spacing: 12) {
                Text(server == nil ? NimboServerCountry.flag(for: exitCode) : NimboServerCountry.flag(for: code))
                    .font(.system(size: 26))
                    .frame(width: 44, height: 44)
                    .background(NimboNative.raised, in: Circle())
                    .accessibilityHidden(true)
                VStack(alignment: .leading, spacing: 2) {
                    Text(title).nimboFont(16, weight: .semibold).lineLimit(1)
                    Text(subtitle).nimboFont(13, relativeTo: .footnote)
                        .foregroundStyle(NimboNative.secondary).lineLimit(1)
                    if let exitLine {
                        Text(exitLine).nimboFont(12, relativeTo: .caption, weight: .semibold)
                            .foregroundStyle(accent).lineLimit(1)
                    }
                }
                Spacer(minLength: 8)
                if server != nil {
                    Text(pingLabel(server?.ping))
                        .nimboFont(13, relativeTo: .footnote, weight: .semibold)
                        .monospacedDigit()
                        .foregroundStyle(pingColor(server?.ping))
                }
                Image(systemName: snapshot.servers.isEmpty ? "plus" : "chevron.right")
                    .font(.system(size: 13, weight: .semibold))
                    .foregroundStyle(NimboNative.secondary)
                    .accessibilityHidden(true)
            }
            .padding(12)
            .frame(maxWidth: .infinity, alignment: .leading)
            .background(NimboNative.panel, in: RoundedRectangle(cornerRadius: 18, style: .continuous))
            .overlay(RoundedRectangle(cornerRadius: 18, style: .continuous).strokeBorder(NimboNative.border, lineWidth: 1))
            .contentShape(RoundedRectangle(cornerRadius: 18, style: .continuous))
        }
        .buttonStyle(.plain)
        .accessibilityHint(Text(snapshot.servers.isEmpty ? "Добавить подписку" : "Открыть список серверов"))
    }

    private func cleanName(_ name: String) -> String {
        var scalars = Substring(name).unicodeScalars.drop { scalar in
            (0x1F1E6...0x1F1FF).contains(scalar.value) || scalar.properties.isWhitespace
        }
        if scalars.isEmpty { scalars = Substring(name).unicodeScalars[...] }
        return String(scalars)
    }

    private func pingLabel(_ ping: Int?) -> String {
        guard let ping else { return snapshot.pingInProgress ? "…" : "— мс" }
        return ping < 0 ? "нет ответа" : "\(ping) мс"
    }

    private func pingColor(_ ping: Int?) -> Color {
        guard let ping else { return NimboNative.secondary }
        if ping < 0 { return NimboNative.error }
        return ping <= 150 ? NimboNative.success : NimboNative.ink
    }

    private var liveTelemetryRow: some View {
        let connected = routePhase == .connected
        let duration = (snapshot.connectionDuration?.isEmpty == false ? snapshot.connectionDuration : nil) ?? "00:00:00"
        let down = formatMapRate(connected ? (snapshot.downloadSpeed ?? 0) : 0)
        let up = formatMapRate(connected ? (snapshot.uploadSpeed ?? 0) : 0)
        let dnsTitle: String = switch (snapshot.routingDns ?? "cloudflare").lowercased() {
        case "google": "Google DNS"
        case "adguard": "AdGuard"
        case "system": "Системный"
        default: "Cloudflare"
        }
        let protectionSummary = (snapshot.adBlockingEnabled == true) ? "\(dnsTitle) · AdBlock" : dnsTitle

        return HStack(spacing: 8) {
            VStack(alignment: .leading, spacing: 3) {
                HStack(spacing: 5) {
                    Circle()
                        .fill(connected ? NimboNative.success : NimboNative.secondary.opacity(0.6))
                        .frame(width: 6, height: 6)
                    Text("ВРЕМЯ СЕССИИ")
                        .nimboFont(10, relativeTo: .caption2, weight: .semibold)
                        .foregroundStyle(NimboNative.secondary)
                        .lineLimit(1)
                }
                Text(duration)
                    .nimboFont(17, relativeTo: .headline, weight: .bold)
                    .monospacedDigit()
                    .foregroundStyle(connected ? NimboNative.ink : NimboNative.secondary)
                    .lineLimit(1)
            }
            .padding(.horizontal, 12)
            .padding(.vertical, 9)
            .frame(maxWidth: .infinity, alignment: .leading)
            .background(NimboNative.panel, in: RoundedRectangle(cornerRadius: 16, style: .continuous))
            .overlay(RoundedRectangle(cornerRadius: 16, style: .continuous).strokeBorder(NimboNative.border, lineWidth: 1))

            VStack(alignment: .leading, spacing: 3) {
                Text(connected ? "СКОРОСТЬ" : "СЕТЬ И ЗАЩИТА")
                    .nimboFont(10, relativeTo: .caption2, weight: .semibold)
                    .foregroundStyle(NimboNative.secondary)
                    .lineLimit(1)
                if connected {
                    Text("↓ \(down) · ↑ \(up)")
                        .nimboFont(13, relativeTo: .footnote, weight: .semibold)
                        .monospacedDigit()
                        .foregroundStyle(NimboNative.ink)
                        .lineLimit(1)
                } else {
                    Text(protectionSummary)
                        .nimboFont(13, relativeTo: .footnote, weight: .semibold)
                        .foregroundStyle(NimboNative.ink)
                        .lineLimit(1)
                }
            }
            .padding(.horizontal, 12)
            .padding(.vertical, 9)
            .frame(maxWidth: .infinity, alignment: .leading)
            .background(NimboNative.panel, in: RoundedRectangle(cornerRadius: 16, style: .continuous))
            .overlay(RoundedRectangle(cornerRadius: 16, style: .continuous).strokeBorder(NimboNative.border, lineWidth: 1))
        }
    }

    private func formatMapRate(_ bytesPerSecond: Int64) -> String {
        if bytesPerSecond <= 0 { return "0 Б/с" }
        let units = ["Б/с", "КБ/с", "МБ/с", "ГБ/с"]
        var value = Double(bytesPerSecond)
        var idx = 0
        while value >= 1024 && idx < units.count - 1 {
            value /= 1024
            idx += 1
        }
        if value >= 100 || idx == 0 {
            return "\(Int(value)) \(units[idx])"
        }
        return String(format: "%.1f %@", value, units[idx])
    }

    private var connectButton: some View {
        let active = vpn.state == .connected || vpn.state == .connecting || vpn.state == .preparing
        return Button {
            NotificationCenter.default.post(name: .nimboToggleVpn, object: nil)
        } label: {
            Label(vpn.state == .disconnecting ? "Отключение…" : (active ? "Отключить" : "Подключить"),
                  systemImage: "power")
        }
        .buttonStyle(NimboActionStyle(prominent: !active))
        .overlay(alignment: .top) {
            if seasonalTheme == "new_year" {
                NimboSwiftSnowCap(dark: colorScheme == .dark, cornerRadius: 14)
            }
        }
        .disabled(vpn.state == .disconnecting || (!active && snapshot.servers.isEmpty))
    }

    /// Выбранный акцент оформления; светлое значение по умолчанию на светлой теме — тёмное, как в Compose.
    private var accentRGB: (Double, Double, Double)? {
        let hex = accentHex.trimmingCharacters(in: CharacterSet(charactersIn: "# ")).uppercased()
        if hex == "E8E8E8" && colorScheme == .light { return (0x20 / 255.0, 0x20 / 255.0, 0x20 / 255.0) }
        guard hex.count == 6, let value = UInt32(hex, radix: 16) else { return nil }
        return (Double((value >> 16) & 255) / 255, Double((value >> 8) & 255) / 255, Double(value & 255) / 255)
    }

    private var accent: Color {
        guard let rgb = accentRGB else { return NimboNative.accent }
        return Color(red: rgb.0, green: rgb.1, blue: rgb.2)
    }

    /// Цвет текста поверх акцента (значок «+N»).
    private var accentInk: Color {
        guard let rgb = accentRGB else { return NimboNative.onAccent }
        let luminance = 0.299 * rgb.0 + 0.587 * rgb.1 + 0.114 * rgb.2
        return luminance > 0.6 ? .black : .white
    }
}

// MARK: - Раскладка кадра

/// Флаги, собранные в экранных координатах: перекрывающиеся — в один кружок с «+N».
private struct NimboMapCluster {
    var center: CGPoint
    var radius: CGFloat
    var members: [NimboMapMarker]
    var isActive: Bool
    /// Для сервера за краем окна — направление стрелки; nil — флаг на карте.
    var edgeDirection: CGVector?
    var main: NimboMapMarker { members[0] }
}

/// Всё, что нужно для одного кадра: проекция, дуга, кластеры, место подписи «Вы здесь».
private struct NimboMapScene {
    static let hereLabelSize = CGSize(width: 74, height: 22)

    let size: CGSize
    let viewport: NimboMapViewport
    let here: CGPoint
    let end: CGPoint?
    let control: CGPoint?
    let clusters: [NimboMapCluster]
    let hereLabel: CGRect

    init(markers: [NimboMapMarker], here hereGeo: NimboGeoPoint, end endGeo: NimboGeoPoint?,
         viewport: NimboMapViewport, size: CGSize) {
        self.size = size
        self.viewport = viewport
        let here = viewport.project(hereGeo, in: size)
        let end = endGeo.map { viewport.project($0, in: size) }
        self.here = here
        self.end = end
        self.control = end.flatMap { Self.control(from: here, to: $0) }

        let bounds = CGRect(origin: .zero, size: size)
        let inner = bounds.insetBy(dx: 22, dy: 22)
        let middle = CGPoint(x: size.width / 2, y: size.height / 2)
        let ordered = markers.sorted { lhs, rhs in
            if lhs.isActive != rhs.isActive { return lhs.isActive }
            return lhs.serverIDs.count > rhs.serverIDs.count
        }
        var clusters: [NimboMapCluster] = []
        for marker in ordered {
            var point = viewport.project(marker.point, in: size)
            var direction: CGVector?
            if !bounds.insetBy(dx: -6, dy: -6).contains(point) {
                let dx = point.x - middle.x
                let dy = point.y - middle.y
                let length = max((dx * dx + dy * dy).squareRoot(), 0.001)
                direction = CGVector(dx: dx / length, dy: dy / length)
                point = Self.clampRay(from: middle, toward: point, into: inner)
            }
            let radius: CGFloat = marker.isActive ? 21 : (direction == nil ? 16 : 13)
            if !marker.isActive,
               let index = clusters.firstIndex(where: { cluster in
                   (cluster.edgeDirection == nil) == (direction == nil) &&
                       Self.distance(cluster.center, point) < cluster.radius + radius - 2
               }) {
                clusters[index].members.append(marker)
            } else {
                clusters.append(NimboMapCluster(center: point, radius: radius, members: [marker],
                                                isActive: marker.isActive, edgeDirection: direction))
            }
        }
        self.clusters = clusters
        self.hereLabel = Self.placeHereLabel(here: here, clusters: clusters, end: end, bounds: bounds)
    }

    /// Изгиб вверх, пропорциональный длине маршрута; слишком короткий маршрут не рисуется.
    static func control(from: CGPoint, to: CGPoint) -> CGPoint? {
        let dx = to.x - from.x
        let dy = to.y - from.y
        let distance = (dx * dx + dy * dy).squareRoot()
        guard distance > 10 else { return nil }
        var normal = CGPoint(x: -dy / distance, y: dx / distance)
        if normal.y > 0 { normal = CGPoint(x: -normal.x, y: -normal.y) }
        let lift = min(distance * 0.3, 140)
        return CGPoint(x: (from.x + to.x) / 2 + normal.x * lift, y: (from.y + to.y) / 2 + normal.y * lift)
    }

    static func point(on t: Double, from p0: CGPoint, control p1: CGPoint, to p2: CGPoint) -> CGPoint {
        let u = 1 - t
        return CGPoint(x: u * u * p0.x + 2 * u * t * p1.x + t * t * p2.x,
                       y: u * u * p0.y + 2 * u * t * p1.y + t * t * p2.y)
    }

    var arc: Path? {
        guard let end, let control else { return nil }
        var path = Path()
        path.move(to: here)
        path.addQuadCurve(to: end, control: control)
        return path
    }

    /// Ломаная вдоль дуги — для подсветки «дорожки» точек суши.
    var routePolyline: [CGPoint] {
        guard let end, let control else { return [] }
        return (0...20).map { Self.point(on: Double($0) / 20, from: here, control: control, to: end) }
    }

    func cluster(at location: CGPoint) -> NimboMapCluster? {
        clusters
            .map { ($0, Self.distance($0.center, location)) }
            .filter { $0.1 <= $0.0.radius + 10 }
            .min { $0.1 < $1.1 }?.0
    }

    static func distance(_ a: CGPoint, _ b: CGPoint) -> CGFloat {
        let dx = a.x - b.x
        let dy = a.y - b.y
        return (dx * dx + dy * dy).squareRoot()
    }

    /// Точка на краю внутренней рамки по лучу от центра к цели.
    static func clampRay(from origin: CGPoint, toward target: CGPoint, into rect: CGRect) -> CGPoint {
        let dx = target.x - origin.x
        let dy = target.y - origin.y
        var scale = CGFloat.greatestFiniteMagnitude
        if dx > 0 { scale = min(scale, (rect.maxX - origin.x) / dx) }
        if dx < 0 { scale = min(scale, (rect.minX - origin.x) / dx) }
        if dy > 0 { scale = min(scale, (rect.maxY - origin.y) / dy) }
        if dy < 0 { scale = min(scale, (rect.minY - origin.y) / dy) }
        guard scale.isFinite else { return origin }
        return CGPoint(x: origin.x + dx * scale, y: origin.y + dy * scale)
    }

    /// Подпись «Вы здесь» уходит в ту сторону, где нет флагов и конца дуги.
    static func placeHereLabel(here: CGPoint, clusters: [NimboMapCluster], end: CGPoint?, bounds: CGRect) -> CGRect {
        let size = hereLabelSize
        let gap: CGFloat = 14
        let candidates = [
            CGRect(x: here.x + gap, y: here.y - size.height / 2, width: size.width, height: size.height),
            CGRect(x: here.x - gap - size.width, y: here.y - size.height / 2, width: size.width, height: size.height),
            CGRect(x: here.x - size.width / 2, y: here.y - gap - size.height, width: size.width, height: size.height),
            CGRect(x: here.x - size.width / 2, y: here.y + gap, width: size.width, height: size.height)
        ]
        let obstacles = clusters.map { CGRect(x: $0.center.x - $0.radius, y: $0.center.y - $0.radius,
                                              width: $0.radius * 2, height: $0.radius * 2) }
            + (end.map { [CGRect(x: $0.x - 24, y: $0.y - 24, width: 48, height: 48)] } ?? [])
        let safe = bounds.insetBy(dx: 4, dy: 4)
        return candidates.first { rect in safe.contains(rect) && !obstacles.contains { $0.intersects(rect) } }
            ?? candidates.first { safe.contains($0) }
            ?? candidates[0]
    }
}

// MARK: - Рисование

/// Рисует маршрут, флаги и «Вы здесь» для одного кадра. Время — только из TimelineView.
private struct NimboMapPainter {
    let scene: NimboMapScene
    let phase: NimboRoutePhase
    let now: Date
    let motion: Bool
    let drawInStart: Date
    let retractStart: Date?
    let accent: Color
    let onAccent: Color
    let panel: Color
    let border: Color
    let ink: Color
    let secondary: Color

    private var time: Double { now.timeIntervalSinceReferenceDate }

    func draw(in context: inout GraphicsContext) {
        drawRoute(in: &context)
        for cluster in scene.clusters where !cluster.isActive { drawCluster(cluster, in: &context) }
        for cluster in scene.clusters where cluster.isActive { drawCluster(cluster, in: &context) }
        drawHere(in: &context)
    }

    private func elapsed(since date: Date) -> Double { now.timeIntervalSince(date) }

    private func drawRoute(in context: inout GraphicsContext) {
        guard let arc = scene.arc, let end = scene.end, let control = scene.control else { return }
        let round = StrokeStyle(lineWidth: 2.4, lineCap: .round)

        switch phase {
        case .idle, .disconnecting:
            if motion, let retractStart, elapsed(since: retractStart) < 0.8 {
                // Отключение: дуга втягивается обратно к вам и гаснет.
                let p = nimboSmoothstep(elapsed(since: retractStart) / 0.8)
                let keep = 1 - p
                if keep > 0.01 {
                    let part = arc.trimmedPath(from: 0, to: keep)
                    context.stroke(part, with: .color(accent.opacity(0.16 * keep)), style: StrokeStyle(lineWidth: 9, lineCap: .round))
                    context.stroke(part, with: .color(accent.opacity(0.9 * keep)), style: round)
                    let head = NimboMapScene.point(on: keep, from: scene.here, control: control, to: end)
                    fillDot(at: head, radius: 3.5, color: accent.opacity(keep), in: &context)
                }
            } else {
                // Не подключено: тонкая пунктирная подсказка, после втягивания — плавное появление.
                let fadeIn = motion ? retractStart.map { nimboClamp01((elapsed(since: $0) - 0.8) / 0.5) } ?? 1 : 1
                context.stroke(arc, with: .color(secondary.opacity(0.5 * fadeIn)),
                               style: StrokeStyle(lineWidth: 1.6, lineCap: .round, dash: [3, 5]))
            }

        case .connecting:
            let p = motion ? nimboSmoothstep(elapsed(since: drawInStart) / 1.0) : 1
            context.stroke(arc, with: .color(accent.opacity(0.25)),
                           style: StrokeStyle(lineWidth: 1.6, lineCap: .round, dash: [4, 5]))
            let drawn = arc.trimmedPath(from: 0, to: p)
            context.stroke(drawn, with: .color(accent.opacity(0.14)), style: StrokeStyle(lineWidth: 8, lineCap: .round))
            context.stroke(drawn, with: .color(accent.opacity(0.8)), style: round)
            if motion {
                // Пока дуга дорисовывается, комета ведёт её конец; потом бегает по кругу.
                let head = p < 1 ? p : (time / 1.1).truncatingRemainder(dividingBy: 1)
                drawComet(arc: arc, head: head, control: control, end: end, in: &context)
                let pulse = (time / 1.2).truncatingRemainder(dividingBy: 1)
                strokeRing(at: end, radius: 20 + 14 * pulse, color: accent.opacity(0.5 * (1 - pulse)), in: &context)
            }

        case .connected:
            let p = motion ? nimboSmoothstep(elapsed(since: drawInStart) / 1.0) : 1
            let drawn = arc.trimmedPath(from: 0, to: p)
            context.stroke(drawn, with: .color(accent.opacity(0.18)), style: StrokeStyle(lineWidth: 10, lineCap: .round))
            context.stroke(drawn, with: .color(accent.opacity(0.92)), style: round)
            guard motion else { return }
            // Непрерывный поток частиц от вас к стране выхода.
            let count = 14
            for index in 0..<count {
                let q = (time / 2.6 + Double(index) / Double(count)).truncatingRemainder(dividingBy: 1)
                guard q <= p else { continue }
                let point = NimboMapScene.point(on: q, from: scene.here, control: control, to: end)
                let strength = sin(Double.pi * q)
                fillDot(at: point, radius: 5 + 3 * strength, color: accent.opacity(0.12 * strength), in: &context)
                fillDot(at: point, radius: 1.6 + 1.2 * strength, color: accent.opacity(0.35 + 0.6 * strength), in: &context)
            }
            // Мягкие расходящиеся кольца вокруг страны выхода.
            for ring in 0..<3 {
                let r = (time / 2.8 + Double(ring) / 3).truncatingRemainder(dividingBy: 1)
                strokeRing(at: end, radius: 16 + 34 * r, color: accent.opacity(0.42 * (1 - r)), in: &context)
            }
        }
    }

    private func drawComet(arc: Path, head: Double, control: CGPoint, end: CGPoint, in context: inout GraphicsContext) {
        let tail = 0.22
        let pieces = 8
        for index in 0..<pieces {
            let start = head - tail + tail * Double(index) / Double(pieces)
            let stop = start + tail / Double(pieces) + 0.005
            guard stop > 0, start < 1 else { continue }
            let alpha = 0.15 + 0.85 * Double(index + 1) / Double(pieces)
            context.stroke(arc.trimmedPath(from: max(start, 0), to: min(stop, 1)),
                           with: .color(accent.opacity(alpha)), style: StrokeStyle(lineWidth: 3.4, lineCap: .round))
        }
        let point = NimboMapScene.point(on: head, from: scene.here, control: control, to: end)
        fillDot(at: point, radius: 7, color: accent.opacity(0.25), in: &context)
        fillDot(at: point, radius: 3.6, color: accent, in: &context)
    }

    private func drawCluster(_ cluster: NimboMapCluster, in context: inout GraphicsContext) {
        let center = cluster.center
        let radius = cluster.radius
        let circle = Path(ellipseIn: CGRect(x: center.x - radius, y: center.y - radius, width: radius * 2, height: radius * 2))
        var shadow = context
        shadow.addFilter(.shadow(color: .black.opacity(0.25), radius: 4, y: 2))
        shadow.fill(circle, with: .color(panel))
        context.stroke(circle, with: .color(cluster.isActive ? accent : border), lineWidth: cluster.isActive ? 2.4 : 1)

        let flag = context.resolve(Text(NimboServerCountry.flag(for: cluster.main.code))
            .font(.system(size: cluster.isActive ? 22 : (cluster.edgeDirection == nil ? 17 : 13))))
        context.draw(flag, at: center, anchor: .center)

        if let direction = cluster.edgeDirection {
            // Стрелка-указатель наружу: сервер дальше края окна.
            let tip = CGPoint(x: center.x + direction.dx * (radius + 8), y: center.y + direction.dy * (radius + 8))
            let baseCenter = CGPoint(x: center.x + direction.dx * (radius + 2), y: center.y + direction.dy * (radius + 2))
            let perpendicular = CGVector(dx: -direction.dy * 4.5, dy: direction.dx * 4.5)
            var arrow = Path()
            arrow.move(to: tip)
            arrow.addLine(to: CGPoint(x: baseCenter.x + perpendicular.dx, y: baseCenter.y + perpendicular.dy))
            arrow.addLine(to: CGPoint(x: baseCenter.x - perpendicular.dx, y: baseCenter.y - perpendicular.dy))
            arrow.closeSubpath()
            context.fill(arrow, with: .color(ink.opacity(0.7)))
        }

        if cluster.members.count > 1 {
            let badge = context.resolve(Text("+\(cluster.members.count - 1)")
                .font(.system(size: 10, weight: .bold)).foregroundColor(onAccent))
            let textSize = badge.measure(in: CGSize(width: 60, height: 20))
            let badgeCenter = CGPoint(x: center.x + radius * 0.75, y: center.y - radius * 0.75)
            let rect = CGRect(x: badgeCenter.x - max(textSize.width / 2 + 5, 9), y: badgeCenter.y - 8,
                              width: max(textSize.width + 10, 18), height: 16)
            context.fill(Path(roundedRect: rect, cornerRadius: 8), with: .color(accent))
            context.draw(badge, at: badgeCenter, anchor: .center)
        }
    }

    private func drawHere(in context: inout GraphicsContext) {
        let here = scene.here
        // «Дыхание» точки, пока не подключены.
        let breath = motion && phase == .idle ? (sin(time * 2.2) + 1) / 2 : 0.5
        fillDot(at: here, radius: 10 + 4 * breath, color: accent.opacity(0.14 + 0.12 * breath), in: &context)
        fillDot(at: here, radius: 6.5, color: panel, in: &context)
        fillDot(at: here, radius: 4.5, color: accent, in: &context)

        let rect = scene.hereLabel
        let capsule = Path(roundedRect: rect, cornerRadius: rect.height / 2)
        context.fill(capsule, with: .color(panel.opacity(0.94)))
        context.stroke(capsule, with: .color(border), lineWidth: 1)
        let label = context.resolve(Text("Вы здесь").font(.system(size: 11, weight: .semibold)).foregroundColor(ink))
        context.draw(label, at: CGPoint(x: rect.midX, y: rect.midY), anchor: .center)
    }

    private func fillDot(at point: CGPoint, radius: CGFloat, color: Color, in context: inout GraphicsContext) {
        context.fill(Path(ellipseIn: CGRect(x: point.x - radius, y: point.y - radius, width: radius * 2, height: radius * 2)),
                     with: .color(color))
    }

    private func strokeRing(at point: CGPoint, radius: CGFloat, color: Color, in context: inout GraphicsContext) {
        context.stroke(Path(ellipseIn: CGRect(x: point.x - radius, y: point.y - radius, width: radius * 2, height: radius * 2)),
                       with: .color(color), lineWidth: 1.8)
    }
}

/// Точки суши с подсветкой «дорожки» вдоль маршрута и виньеткой к краям.
/// Отдельный Equatable-вид: перерисовывается только при смене окна, маршрута или темы,
/// а не на каждом кадре частиц.
private struct NimboMapDots: View, Equatable {
    let land: [NimboGeoPoint]
    let step: Double
    let viewport: NimboMapViewport
    let size: CGSize
    let route: [CGPoint]
    let color: Color
    let routeColor: Color
    let vignette: Color

    static func == (lhs: NimboMapDots, rhs: NimboMapDots) -> Bool {
        lhs.land.count == rhs.land.count && lhs.step == rhs.step && lhs.viewport == rhs.viewport &&
            lhs.size == rhs.size && lhs.route == rhs.route && lhs.color == rhs.color &&
            lhs.routeColor == rhs.routeColor && lhs.vignette == rhs.vignette
    }

    var body: some View {
        Canvas { context, canvasSize in
            guard viewport.lonSpan > 0, viewport.latSpan > 0 else { return }
            let cell = canvasSize.width / viewport.lonSpan * step
            let radius = min(max(cell * 0.3, 0.6), 3.4)
            let corridor: CGFloat = max(cell * 1.6, 9)
            let routeBox = route.isEmpty ? CGRect.null : route.reduce(CGRect.null) {
                $0.union(CGRect(x: $1.x, y: $1.y, width: 0, height: 0))
            }.insetBy(dx: -corridor, dy: -corridor)
            var plain = Path()
            var lit = Path()
            for point in land where viewport.contains(point, margin: step) {
                let center = viewport.project(point, in: canvasSize)
                let rect = CGRect(x: center.x - radius, y: center.y - radius, width: radius * 2, height: radius * 2)
                if !routeBox.isNull, routeBox.contains(center), nearRoute(center, within: corridor) {
                    lit.addEllipse(in: rect)
                } else {
                    plain.addEllipse(in: rect)
                }
            }
            context.fill(plain, with: .color(color))
            context.fill(lit, with: .color(routeColor))

            let bounds = CGRect(origin: .zero, size: canvasSize)
            context.fill(Path(bounds), with: .radialGradient(
                Gradient(stops: [.init(color: vignette.opacity(0), location: 0.55),
                                 .init(color: vignette.opacity(0.8), location: 1)]),
                center: CGPoint(x: bounds.midX, y: bounds.midY), startRadius: 0,
                endRadius: max(bounds.width, bounds.height) * 0.72))
        }
        .accessibilityHidden(true)
    }

    private func nearRoute(_ point: CGPoint, within limit: CGFloat) -> Bool {
        guard route.count > 1 else { return false }
        for index in 1..<route.count where distanceToSegment(point, route[index - 1], route[index]) <= limit {
            return true
        }
        return false
    }

    private func distanceToSegment(_ p: CGPoint, _ a: CGPoint, _ b: CGPoint) -> CGFloat {
        let abx = b.x - a.x
        let aby = b.y - a.y
        let lengthSquared = abx * abx + aby * aby
        guard lengthSquared > 0 else { return NimboMapScene.distance(p, a) }
        let t = min(max(((p.x - a.x) * abx + (p.y - a.y) * aby) / lengthSquared, 0), 1)
        return NimboMapScene.distance(p, CGPoint(x: a.x + abx * t, y: a.y + aby * t))
    }
}

// MARK: - 3D-глобус

/// Ортографический 3D-глобус Nimbo с предвычисленными векторами суши, дугой большого круга и флагами.
private struct NimboGlobePainter {
    let globeLand: [NimboGlobeVec]
    let markers: [NimboMapMarker]
    let here: NimboGeoPoint
    let end: NimboGeoPoint?
    let rotLon: Double
    let rotLat: Double
    let phase: NimboRoutePhase
    let now: Date
    let motion: Bool
    let drawInStart: Date
    let retractStart: Date?
    let dark: Bool
    let accent: Color
    let onAccent: Color
    let panel: Color
    let border: Color
    let ink: Color
    let secondary: Color

    private var time: Double { now.timeIntervalSinceReferenceDate }
    private func elapsed(since date: Date) -> Double { now.timeIntervalSince(date) }

    func draw(in context: inout GraphicsContext, size: CGSize) {
        let center = CGPoint(x: size.width / 2, y: size.height / 2)
        let radius = min(size.width, size.height) * 0.43
        guard radius > 24 else { return }

        let lonR = rotLon * .pi / 180.0
        let latR = rotLat * .pi / 180.0
        let cosLon = cos(lonR)
        let sinLon = sin(lonR)
        let cosLat = cos(latR)
        let sinLat = sin(latR)

        // 1. Атмосферное свечение и тело сферы
        let sphereRect = CGRect(x: center.x - radius, y: center.y - radius, width: radius * 2, height: radius * 2)
        let haloRect = sphereRect.insetBy(dx: -radius * 0.16, dy: -radius * 0.16)
        context.fill(
            Path(ellipseIn: haloRect),
            with: .radialGradient(
                Gradient(stops: [
                    .init(color: accent.opacity(dark ? 0.12 : 0.08), location: 0.72),
                    .init(color: accent.opacity(0), location: 1.0)
                ]),
                center: center,
                startRadius: radius * 0.72,
                endRadius: radius * 1.16
            )
        )
        let spherePath = Path(ellipseIn: sphereRect)
        let highlightCenter = CGPoint(x: center.x - radius * 0.28, y: center.y - radius * 0.28)
        context.fill(
            spherePath,
            with: .radialGradient(
                Gradient(stops: [
                    .init(color: dark ? Color.white.opacity(0.065) : Color.black.opacity(0.03), location: 0.0),
                    .init(color: panel.opacity(0.95), location: 0.75),
                    .init(color: dark ? Color.black.opacity(0.45) : Color.black.opacity(0.08), location: 1.0)
                ]),
                center: highlightCenter,
                startRadius: radius * 0.06,
                endRadius: radius * 1.15
            )
        )
        context.stroke(spherePath, with: .color(border.opacity(0.9)), lineWidth: 1.1)

        // 2. Тонкая широтная сетка (параллели -60°, -30°, 0°, +30°, +60°)
        let gridColor = dark ? Color.white.opacity(0.055) : Color.black.opacity(0.055)
        for latDeg in [-60.0, -30.0, 0.0, 30.0, 60.0] {
            var line = Path()
            var penDown = false
            for step in 0...72 {
                let lonDeg = -180.0 + Double(step) * 5.0
                let v = NimboGlobeMath.unitVec(NimboGeoPoint(lat: latDeg, lon: lonDeg))
                if let p = NimboGlobeMath.project(v, cosLon: cosLon, sinLon: sinLon, cosLat: cosLat, sinLat: sinLat, center: center, radius: radius), p.depth > 0 {
                    if !penDown {
                        line.move(to: p.point)
                        penDown = true
                    } else {
                        line.addLine(to: p.point)
                    }
                } else {
                    penDown = false
                }
            }
            context.stroke(line, with: .color(gridColor), lineWidth: 0.7)
        }

        // 3. Точечные материки с глубинным затенением (3 бакета прозрачности без лишних вызовов draw)
        var nearDots = Path()
        var midDots = Path()
        var farDots = Path()
        let baseDotR = max(1.15, min(radius * 0.0115, 2.2))
        for vec in globeLand {
            guard let proj = NimboGlobeMath.project(vec, cosLon: cosLon, sinLon: sinLon, cosLat: cosLat, sinLat: sinLat, center: center, radius: radius),
                  proj.depth > 0.03 else { continue }
            let r = baseDotR * CGFloat(0.65 + 0.45 * proj.depth)
            let rect = CGRect(x: proj.point.x - r, y: proj.point.y - r, width: r * 2, height: r * 2)
            if proj.depth > 0.65 {
                nearDots.addEllipse(in: rect)
            } else if proj.depth > 0.30 {
                midDots.addEllipse(in: rect)
            } else {
                farDots.addEllipse(in: rect)
            }
        }
        let dotBase = dark ? Color.white : Color.black
        context.fill(farDots, with: .color(dotBase.opacity(dark ? 0.10 : 0.08)))
        context.fill(midDots, with: .color(dotBase.opacity(dark ? 0.22 : 0.16)))
        context.fill(nearDots, with: .color(dotBase.opacity(dark ? 0.36 : 0.26)))

        // 4. 3D-дуга маршрута от «Вы здесь» к стране выхода
        if let end {
            drawGlobeRoute(from: here, to: end, cosLon: cosLon, sinLon: sinLon, cosLat: cosLat, sinLat: sinLat, center: center, radius: radius, in: &context)
        }

        // 5. Кластеры флагов на видимом полушарии
        let ordered = markers.sorted { lhs, rhs in
            if lhs.isActive != rhs.isActive { return lhs.isActive }
            return lhs.serverIDs.count > rhs.serverIDs.count
        }
        var clusters: [NimboMapCluster] = []
        for marker in ordered {
            guard let proj = NimboGlobeMath.project(
                NimboGlobeMath.unitVec(marker.point),
                cosLon: cosLon, sinLon: sinLon, cosLat: cosLat, sinLat: sinLat,
                center: center, radius: radius
            ), proj.depth > 0.08 else { continue }
            let r: CGFloat = marker.isActive ? 19 : 14
            if !marker.isActive,
               let idx = clusters.firstIndex(where: { NimboMapScene.distance($0.center, proj.point) < $0.radius + r - 1 }) {
                clusters[idx].members.append(marker)
            } else {
                clusters.append(NimboMapCluster(center: proj.point, radius: r, members: [marker], isActive: marker.isActive, edgeDirection: nil))
            }
        }
        for cluster in clusters where !cluster.isActive { drawGlobeCluster(cluster, in: &context) }
        for cluster in clusters where cluster.isActive { drawGlobeCluster(cluster, in: &context) }

        // 6. Точка «Вы здесь» на видимом полушарии
        if let hereProj = NimboGlobeMath.project(
            NimboGlobeMath.unitVec(here),
            cosLon: cosLon, sinLon: sinLon, cosLat: cosLat, sinLat: sinLat,
            center: center, radius: radius
        ), hereProj.depth > 0.05 {
            let breath = motion && phase == .idle ? (sin(time * 2.2) + 1) / 2 : 0.5
            fillDot(at: hereProj.point, radius: 9 + 3.5 * breath, color: accent.opacity(0.16 + 0.12 * breath), in: &context)
            fillDot(at: hereProj.point, radius: 5.5, color: panel, in: &context)
            fillDot(at: hereProj.point, radius: 3.8, color: accent, in: &context)
        }
    }

    private func drawGlobeRoute(
        from startGeo: NimboGeoPoint,
        to endGeo: NimboGeoPoint,
        cosLon: Double, sinLon: Double, cosLat: Double, sinLat: Double,
        center: CGPoint, radius: CGFloat,
        in context: inout GraphicsContext
    ) {
        let arcVecs = NimboGlobeMath.greatCircleArc(from: startGeo, to: endGeo, steps: 28, lift: 0.18)
        let projected: [CGPoint?] = arcVecs.map { vec in
            let len = (vec.x * vec.x + vec.y * vec.y + vec.z * vec.z).squareRoot()
            let unit = NimboGlobeVec(x: vec.x / len, y: vec.y / len, z: vec.z / len)
            guard let p = NimboGlobeMath.project(unit, cosLon: cosLon, sinLon: sinLon, cosLat: cosLat, sinLat: sinLat,
                                                 center: center, radius: radius, altitude: len),
                  p.depth > -0.10 else { return nil }
            return p.point
        }
        var fullPath = Path()
        var started = false
        for pt in projected {
            if let pt {
                if !started {
                    fullPath.move(to: pt)
                    started = true
                } else {
                    fullPath.addLine(to: pt)
                }
            } else {
                started = false
            }
        }
        guard !fullPath.isEmpty else { return }

        let round = StrokeStyle(lineWidth: 2.3, lineCap: .round)
        switch phase {
        case .idle, .disconnecting:
            if motion, let retractStart, elapsed(since: retractStart) < 0.8 {
                let keep = 1 - nimboSmoothstep(elapsed(since: retractStart) / 0.8)
                if keep > 0.01 {
                    let part = fullPath.trimmedPath(from: 0, to: keep)
                    context.stroke(part, with: .color(accent.opacity(0.18 * keep)), style: StrokeStyle(lineWidth: 8, lineCap: .round))
                    context.stroke(part, with: .color(accent.opacity(0.9 * keep)), style: round)
                }
            } else {
                let fadeIn = motion ? retractStart.map { nimboClamp01((elapsed(since: $0) - 0.8) / 0.5) } ?? 1 : 1
                context.stroke(fullPath, with: .color(secondary.opacity(0.55 * fadeIn)),
                               style: StrokeStyle(lineWidth: 1.5, lineCap: .round, dash: [3, 5]))
            }
        case .connecting:
            let p = motion ? nimboSmoothstep(elapsed(since: drawInStart) / 1.0) : 1
            context.stroke(fullPath, with: .color(accent.opacity(0.24)),
                           style: StrokeStyle(lineWidth: 1.5, lineCap: .round, dash: [4, 5]))
            let drawn = fullPath.trimmedPath(from: 0, to: p)
            context.stroke(drawn, with: .color(accent.opacity(0.16)), style: StrokeStyle(lineWidth: 8, lineCap: .round))
            context.stroke(drawn, with: .color(accent.opacity(0.85)), style: round)
        case .connected:
            let p = motion ? nimboSmoothstep(elapsed(since: drawInStart) / 1.0) : 1
            let drawn = fullPath.trimmedPath(from: 0, to: p)
            context.stroke(drawn, with: .color(accent.opacity(0.20)), style: StrokeStyle(lineWidth: 9, lineCap: .round))
            context.stroke(drawn, with: .color(accent.opacity(0.92)), style: round)
            guard motion else { return }
            let count = 10
            let maxIdx = projected.count - 1
            for index in 0..<count {
                let q = (time / 2.6 + Double(index) / Double(count)).truncatingRemainder(dividingBy: 1)
                guard q <= p else { continue }
                let idx = min(max(Int(q * Double(maxIdx)), 0), maxIdx)
                if let pt = projected[idx] {
                    let strength = sin(Double.pi * q)
                    fillDot(at: pt, radius: 4.5 + 2.5 * strength, color: accent.opacity(0.14 * strength), in: &context)
                    fillDot(at: pt, radius: 1.8 + 1.0 * strength, color: accent.opacity(0.45 + 0.5 * strength), in: &context)
                }
            }
            if let endPt = projected.last ?? nil {
                for ring in 0..<2 {
                    let r = (time / 2.8 + Double(ring) / 2.0).truncatingRemainder(dividingBy: 1)
                    let rr = 14 + 26 * r
                    context.stroke(
                        Path(ellipseIn: CGRect(x: endPt.x - rr, y: endPt.y - rr, width: rr * 2, height: rr * 2)),
                        with: .color(accent.opacity(0.42 * (1 - r))),
                        lineWidth: 1.6
                    )
                }
            }
        }
    }

    private func drawGlobeCluster(_ cluster: NimboMapCluster, in context: inout GraphicsContext) {
        let center = cluster.center
        let radius = cluster.radius
        let circle = Path(ellipseIn: CGRect(x: center.x - radius, y: center.y - radius, width: radius * 2, height: radius * 2))
        var shadow = context
        shadow.addFilter(.shadow(color: .black.opacity(0.26), radius: 4, y: 2))
        shadow.fill(circle, with: .color(panel))
        context.stroke(circle, with: .color(cluster.isActive ? accent : border), lineWidth: cluster.isActive ? 2.2 : 1)

        let flag = context.resolve(Text(NimboServerCountry.flag(for: cluster.main.code))
            .font(.system(size: cluster.isActive ? 19 : 15)))
        context.draw(flag, at: center, anchor: .center)

        if cluster.members.count > 1 {
            let badge = context.resolve(Text("+\(cluster.members.count - 1)")
                .font(.system(size: 9.5, weight: .bold)).foregroundColor(onAccent))
            let textSize = badge.measure(in: CGSize(width: 54, height: 18))
            let badgeCenter = CGPoint(x: center.x + radius * 0.75, y: center.y - radius * 0.75)
            let rect = CGRect(x: badgeCenter.x - max(textSize.width / 2 + 4, 8), y: badgeCenter.y - 7.5,
                              width: max(textSize.width + 8, 16), height: 15)
            context.fill(Path(roundedRect: rect, cornerRadius: 7.5), with: .color(accent))
            context.draw(badge, at: badgeCenter, anchor: .center)
        }
    }

    private func fillDot(at point: CGPoint, radius: CGFloat, color: Color, in context: inout GraphicsContext) {
        context.fill(Path(ellipseIn: CGRect(x: point.x - radius, y: point.y - radius, width: radius * 2, height: radius * 2)),
                     with: .color(color))
    }
}

/// Brisk festive snowfall backdrop for the native SwiftUI Map/Globe Home screen.
private struct NimboSwiftSnowOverlay: View {
    let dark: Bool
    let reduceMotion: Bool

    private func noise(_ i: Int, _ salt: Int) -> Double {
        let raw = sin(Double(i + 1) * 12.9898 + Double(salt) * 78.233) * 43758.5453
        return raw - floor(raw)
    }

    var body: some View {
        TimelineView(.animation(minimumInterval: nil, paused: reduceMotion)) { timeline in
            let t = reduceMotion ? 0.0 : timeline.date.timeIntervalSinceReferenceDate
            Canvas { context, size in
                guard size.width > 0, size.height > 0 else { return }
                let snowColor = dark ? Color(red: 0.97, green: 0.98, blue: 1.0) : Color(red: 0.35, green: 0.48, blue: 0.65)
                for idx in 0..<72 {
                    let depth = noise(idx, 39)
                    let speed = 0.055 + depth * 0.095
                    let yNorm = (noise(idx, 44) + t * speed).truncatingRemainder(dividingBy: 1.0)
                    let sway = sin(t * (0.95 + depth * 0.55) + noise(idx, 43) * .pi * 2) * size.width * (0.014 + depth * 0.014)
                    let x = noise(idx, 42) * size.width + sway
                    let y = yNorm * size.height
                    let r = 1.0 + depth * 2.1
                    let alpha = (dark ? 0.24 : 0.16) + 0.36 * depth
                    let rect = CGRect(x: x - r, y: y - r, width: r * 2, height: r * 2)
                    context.fill(Path(ellipseIn: rect), with: .color(snowColor.opacity(alpha)))
                }
            }
        }
    }
}

/// Interactive localized brushable snow cap along the top rim of native SwiftUI controls:
/// sweeping across the rim gradually clears only the snow along the finger path with sparks.
private struct NimboSwiftSnowCap: View {
    private static let segs = 28
    private static let cols = segs + 1

    private struct FlakeParticle {
        var x: Double
        var y: Double
        var vx: Double
        var vy: Double
        var born: TimeInterval
        var life: Double
        var radius: Double
    }

    let dark: Bool
    let cornerRadius: CGFloat

    @State private var buckets: [Double] = Array(repeating: 1.0, count: cols)
    @State private var brushedAt: [TimeInterval] = Array(repeating: -100.0, count: cols)
    @State private var particles: [FlakeParticle] = []
    @State private var lastBrushX: CGFloat?
    @State private var lastAnyBrush: TimeInterval = -100.0
    @State private var particleSeed: Int = 0

    private func noise(_ i: Int, _ salt: Int) -> Double {
        let raw = sin(Double(i + 1) * 12.9898 + Double(salt) * 78.233) * 43758.5453
        return raw - floor(raw)
    }

    private func effectiveBucket(_ index: Int, now: TimeInterval) -> Double {
        let base = buckets[index]
        if base >= 1.0 { return 1.0 }
        let idle = now - brushedAt[index]
        if idle <= 2.4 { return base }
        return min(1.0, base + (idle - 2.4) * 0.056)
    }

    private func brush(from fromX: CGFloat, to toX: CGFloat, width: CGFloat, dirX: Double) {
        guard width > 46 else { return }
        let inset = min(max(cornerRadius * 0.55, 5), 14)
        let x0 = inset
        let x1 = width - inset
        let span = max(x1 - x0, 1)
        let segMin = Double(min(fromX, toX))
        let segMax = Double(max(fromX, toX))
        let radius = 24.0
        let distMoved = abs(Double(toX - fromX))
        let strength = distMoved < 1.0 ? 0.74 : min(max(distMoved / 16.0, 0.32), 0.92)
        let now = Date().timeIntervalSinceReferenceDate
        var cleared = 0.0
        for i in 0..<Self.cols {
            let vx = Double(x0) + Double(span) * (Double(i) / Double(Self.segs))
            let dist = vx < segMin ? (segMin - vx) : (vx > segMax ? (vx - segMax) : 0.0)
            let cur = effectiveBucket(i, now: now)
            if dist < radius && cur > 0.001 {
                let falloff = pow(1.0 - dist / radius, 1.45)
                let drop = min(cur, cur * falloff * strength)
                buckets[i] = max(0.0, cur - drop)
                brushedAt[i] = now
                cleared += drop
            }
        }
        if cleared > 0.04 {
            lastAnyBrush = now
            let spawnCount = min(5, max(2, Int(2.0 + cleared * 2.5)))
            let clampedX = Double(min(max(toX, x0), x1))
            particles.removeAll { now - $0.born >= $0.life }
            for k in 0..<spawnCount {
                particleSeed &+= 1
                let n1 = noise(particleSeed + k * 7, 17)
                let n2 = noise(particleSeed + k * 11, 23)
                let n3 = noise(particleSeed + k * 13, 31)
                let ang = (n1 - 0.5) * 2.2 - .pi / 2
                let spd = 24.0 + n2 * 40.0
                particles.append(FlakeParticle(
                    x: clampedX + (n3 - 0.5) * 10.0,
                    y: 2.0,
                    vx: cos(ang) * spd + dirX * 4.0,
                    vy: sin(ang) * spd * 0.65 - 10.0,
                    born: now,
                    life: 0.45 + n2 * 0.30,
                    radius: 1.4 + n3 * 1.7
                ))
            }
            if particles.count > 24 {
                particles.removeFirst(particles.count - 24)
            }
        }
    }

    var body: some View {
        GeometryReader { geo in
            let nowRef = Date().timeIntervalSinceReferenceDate
            let needsAnimation = (nowRef - lastAnyBrush) < 22.0
            TimelineView(.animation(minimumInterval: nil, paused: !needsAnimation)) { timeline in
                let now = timeline.date.timeIntervalSinceReferenceDate
                Canvas { context, size in
                    guard size.width > 46 else { return }
                    let inset = min(max(cornerRadius * 0.55, 5), 14)
                    let x0 = inset
                    let x1 = size.width - inset
                    guard x1 > x0 + 16 else { return }
                    let fill = dark ? Color(red: 0.97, green: 0.98, blue: 1.0).opacity(0.88)
                                    : Color(red: 0.87, green: 0.93, blue: 0.99).opacity(0.90)
                    let eff = (0..<Self.cols).map { effectiveBucket($0, now: now) }
                    let smooth = (0..<Self.cols).map { i -> Double in
                        let l = eff[max(0, i - 1)]
                        let m = eff[i]
                        let r = eff[min(Self.segs, i + 1)]
                        return min(max(l * 0.2 + m * 0.6 + r * 0.2, 0.0), 1.0)
                    }
                    let span = x1 - x0
                    var idx = 0
                    while idx < Self.cols {
                        if smooth[idx] <= 0.025 {
                            idx += 1
                            continue
                        }
                        let runStart = max(0, idx - 1)
                        while idx < Self.cols && smooth[idx] > 0.025 {
                            idx += 1
                        }
                        let runEnd = min(Self.segs, idx)
                        if runEnd > runStart {
                            var peak = 0.0
                            var path = Path()
                            for i in runStart...runEnd {
                                let a = ((i == runStart || i == runEnd) && smooth[i] <= 0.025) ? 0.0 : smooth[i]
                                if a > peak { peak = a }
                                let frac = Double(i) / Double(Self.segs)
                                let x = x0 + span * frac
                                let taper = pow(max(0, sin(frac * .pi)), 0.42)
                                let mound = 0.56 + 0.44 * abs(sin(frac * .pi * 3.0))
                                let topY = 0.5 - (5.2 * a * taper * mound)
                                if i == runStart { path.move(to: CGPoint(x: x, y: topY)) }
                                else { path.addLine(to: CGPoint(x: x, y: topY)) }
                            }
                            for i in stride(from: runEnd, through: runStart, by: -1) {
                                let a = ((i == runStart || i == runEnd) && smooth[i] <= 0.025) ? 0.0 : smooth[i]
                                let frac = Double(i) / Double(Self.segs)
                                let x = x0 + span * frac
                                let taper = pow(max(0, sin(frac * .pi)), 0.42)
                                let drip = 0.42 + 0.58 * abs(cos(frac * .pi * 5.0))
                                let botY = 0.8 + (2.4 * a * taper * drip)
                                path.addLine(to: CGPoint(x: x, y: botY))
                            }
                            path.closeSubpath()
                            context.fill(path, with: .color(fill.opacity(sqrt(peak))))
                        }
                    }

                    for pt in particles {
                        let age = now - pt.born
                        guard age >= 0, age < pt.life else { continue }
                        let frac = age / pt.life
                        let fade = pow(1.0 - frac, 1.4)
                        let px = pt.x + pt.vx * age
                        let py = pt.y + pt.vy * age + 120.0 * age * age
                        let pr = pt.radius * (1.0 - frac * 0.45)
                        let rect = CGRect(x: px - pr, y: py - pr, width: pr * 2, height: pr * 2)
                        context.fill(Path(ellipseIn: rect), with: .color(fill.opacity(fade)))
                    }
                }
                .contentShape(Rectangle())
                .simultaneousGesture(
                    DragGesture(minimumDistance: 0)
                        .onChanged { value in
                            let prev = lastBrushX ?? value.location.x
                            let dx = min(max(Double(value.location.x - prev), -24.0), 24.0)
                            brush(from: prev, to: value.location.x, width: geo.size.width, dirX: dx)
                            lastBrushX = value.location.x
                        }
                        .onEnded { _ in
                            lastBrushX = nil
                        }
                )
            }
        }
        .frame(height: 18)
    }
}
