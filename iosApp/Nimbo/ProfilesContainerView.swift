import SwiftUI
import UIKit

private enum ServerQuickFilter: String, CaseIterable, Identifiable {
    case all = "Все"
    case favorites = "Избранные"
    case adblock = "Без рекламы"
    case bypass = "Обход"

    var id: String { rawValue }
}

private enum ServerSortMode: String, CaseIterable, Identifiable {
    case original = "По порядку"
    case name = "По имени"

    var id: String { rawValue }
}

private struct ServerCategoryGroup: Identifiable {
    let key: String
    let title: String
    let servers: [NimboSubscriptionServer]
    var id: String { key }
}

struct ProfilesContainerView: View {
    var bottomInset: CGFloat = 0
    var openServerList = false
    @EnvironmentObject private var vpn: VpnController
    @Environment(\.dismiss) private var dismiss
    @Environment(\.dynamicTypeSize) private var dynamicTypeSize
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @AppStorage("com.nimbo.appearance.textScale") private var textScale = 1.0
    @AppStorage("com.nimbo.appearance.groupServersByCategory") private var groupServersByCategory = false
    @State private var importText = ""
    @State private var showWarp = false
    @State private var fullConfiguration = try? NimboConfigurationStore.shared.loadFullConfiguration()
    @State private var activeProfile = try? NimboSubscriptionRepository.shared.loadProfile()
    @State private var isImporting = false
    @State private var selectingServerID: String?
    @State private var isRemoving = false
    @State private var meta = NimboSubscriptionMetaStore.current
    @State private var resultMessage: String?
    @State private var resultIsError = false
    @State private var serversExpanded = false
    @State private var showInfo = false
    @State private var confirmRemoval = false
    @AppStorage("com.nimbo.servers.favoriteIds") private var favoriteIdsRaw = ""
    @AppStorage("com.nimbo.servers.recentIds") private var recentIdsRaw = ""
    @State private var searchQuery = ""
    @State private var quickFilter: ServerQuickFilter = .all
    @State private var sortMode: ServerSortMode = .original
    @State private var collapsedCategories: Set<String> = []
    @State private var inspectedServer: NimboSubscriptionServer?

    private var isWorking: Bool { isImporting || selectingServerID != nil || isRemoving || vpn.switchingServerID != nil }

    private func displayTitle(_ profile: NimboSubscriptionProfile) -> String {
        let title = meta.title?.trimmingCharacters(in: .whitespacesAndNewlines) ?? ""
        return title.isEmpty ? profile.title : title
    }

    private var toolsLayout: AnyLayout {
        dynamicTypeSize >= .xxxLarge || textScale > 1.15
            ? AnyLayout(VStackLayout(alignment: .leading, spacing: 10))
            : AnyLayout(HStackLayout(alignment: .top, spacing: 10))
    }

    var body: some View {
        NavigationStack {
            NimboPage {
                if let fullConfiguration {
                    NimboMihomoProfileCard(full: fullConfiguration).environmentObject(vpn)
                    Button(role: .destructive) { confirmRemoval = true } label: {
                        Label("Удалить конфигурацию", systemImage: "trash")
                    }.buttonStyle(NimboActionStyle()).disabled(isWorking)
                } else if let activeProfile {
                    activeConfigurationCard(activeProfile)
                } else {
                    NimboNotice(title: "Добавьте первую подписку", detail: "Серверы появятся после импорта ссылки или конфигурации.", symbol: "square.stack.3d.up").nimboCard()
                }
                if let resultMessage {
                    NimboNotice(title: resultIsError ? "Требует внимания" : "Состояние профиля",
                                detail: resultMessage,
                                symbol: resultIsError ? "exclamationmark.circle" : "checkmark.circle",
                                tint: resultIsError ? NimboNative.error : NimboNative.secondary,
                                busy: isWorking).nimboCard()
                }
                Button { showWarp = true } label: {
                    Label("Создать профиль WARP", systemImage: "cloud")
                }.buttonStyle(NimboActionStyle()).disabled(isWorking)
                importCard
                if bottomInset > 0 { Color.clear.frame(height: bottomInset).accessibilityHidden(true) }
            }
            .nimboSheetStyle()
            .onChange(of: openServerList) { expand in
                if expand { serversExpanded = true }
            }
            .onAppear {
                if openServerList { serversExpanded = true }
            }
            .interactiveDismissDisabled(isWorking)
            .sheet(isPresented: $showWarp) {
                NimboWarpSheet {
                    fullConfiguration = try? NimboConfigurationStore.shared.loadFullConfiguration()
                    resultIsError = false
                    resultMessage = "Профиль WARP добавлен."
                }
            }
            .navigationTitle("Серверы")
            .toolbar {
                ToolbarItem(placement: .confirmationAction) {
                    Button("Готово") { dismiss() }.frame(minWidth: 44, minHeight: 44).disabled(isWorking)
                }
            }
            .sheet(isPresented: $showInfo) {
                NimboProfileInfoView(title: activeProfile.map(displayTitle) ?? "Подписка")
            }
            .sheet(item: $inspectedServer) { server in
                NimboServerInspectorSheet(
                    server: server,
                    isFavorite: favoriteIDs.contains(server.id),
                    onToggleFavorite: { toggleFavorite(server.id) },
                    onPing: { NotificationCenter.default.post(name: .nimboPingServer, object: server.id) }
                )
            }
            .confirmationDialog("Удалить конфигурацию?", isPresented: $confirmRemoval, titleVisibility: .visible) {
                Button("Удалить конфигурацию", role: .destructive) { Task { await removeConfiguration() } }
                Button("Отмена", role: .cancel) {}
            }
        }
    }

    private func activeConfigurationCard(_ profile: NimboSubscriptionProfile) -> some View {
        VStack(alignment: .leading, spacing: 12) {
            Button { serversExpanded.toggle() } label: {
                HStack(alignment: .top, spacing: 10) {
                    Image(systemName: "square.stack.3d.up").accessibilityHidden(true)
                    VStack(alignment: .leading, spacing: 5) {
                        Text(displayTitle(profile)).nimboFont(17, weight: .semibold)
                            .fixedSize(horizontal: false, vertical: true)
                        Text("Серверов: \(profile.servers.count)").nimboFont(13, relativeTo: .caption)
                            .foregroundStyle(NimboNative.secondary)
                    }
                    Spacer(minLength: 0)
                    Image(systemName: serversExpanded ? "chevron.up" : "chevron.down").accessibilityHidden(true)
                }.frame(maxWidth: .infinity, minHeight: 44, alignment: .leading)
            }
            .buttonStyle(.plain)
            .accessibilityValue(serversExpanded ? "Список развёрнут" : "Список свёрнут")
            .accessibilityHint("Показать или скрыть серверы")
            if let announcement = meta.announce, !announcement.isEmpty {
                Text(announcement).nimboFont(14, relativeTo: .subheadline)
                    .foregroundStyle(NimboNative.secondary)
                    .fixedSize(horizontal: false, vertical: true)
                    .textSelection(.enabled)
            }
            toolsLayout {
                Button { showInfo = true } label: {
                    Label("Информация", systemImage: "info.circle")
                }.buttonStyle(NimboActionStyle()).accessibilityLabel("Информация о подписке")
                Button { Task { await refreshProfile() } } label: {
                    Label("Обновить", systemImage: "arrow.clockwise")
                }
                .buttonStyle(NimboActionStyle())
                .disabled(isWorking || vpn.state == .connected || vpn.state == .connecting || vpn.state == .preparing || vpn.state == .disconnecting)
            }
            Button(role: .destructive) { confirmRemoval = true } label: {
                Label("Удалить конфигурацию", systemImage: "trash")
                    .foregroundStyle(NimboNative.error)
            }.buttonStyle(NimboActionStyle()).disabled(isWorking)
            if serversExpanded {
                serverToolbar(profile)
                serverList(profile)
                    .transition(.opacity)
            }
        }
        .animation(reduceMotion ? nil : .easeInOut(duration: 0.22), value: serversExpanded)
        .nimboCard()
    }

    private func serverList(_ profile: NimboSubscriptionProfile) -> some View {
        let sections = groupedSections(for: profile)
        return LazyVStack(alignment: .leading, spacing: 8) {
            if sections.isEmpty {
                let items = filteredServers(for: profile)
                ForEach(items) { server in
                    serverRow(server, isSelected: server.id == profile.selectedServer?.id)
                }
            } else {
                ForEach(sections) { section in
                    categoryHeader(section.title, count: section.servers.count, categoryKey: section.key)
                    if !collapsedCategories.contains(section.key) || !searchQuery.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty {
                        ForEach(section.servers) { server in
                            serverRow(server, isSelected: server.id == profile.selectedServer?.id)
                        }
                    }
                }
            }
        }
    }

    private func serverRow(_ server: NimboSubscriptionServer, isSelected: Bool) -> some View {
        let fav = favoriteIDs.contains(server.id)
        return Button { Task { await select(server) } } label: {
            serverRowLabel(server, isSelected: isSelected)
        }
        .buttonStyle(.plain)
        .disabled(isWorking)
        .accessibilityAddTraits(isSelected ? .isSelected : [])
        .accessibilityIdentifier("nimbo.profile.server.\(server.id)")
        .contextMenu {
            Button("Пинг сервера", systemImage: "gauge.with.dots.needle.67percent") {
                NotificationCenter.default.post(name: .nimboPingServer, object: server.id)
            }
            Button(fav ? "Убрать из избранного" : "В избранное", systemImage: fav ? "star.fill" : "star") {
                toggleFavorite(server.id)
            }
            Button("Инспектор сервера", systemImage: "info.circle") {
                inspectedServer = server
            }
        }
        .accessibilityAction(named: "Пинг сервера") {
            NotificationCenter.default.post(name: .nimboPingServer, object: server.id)
        }
    }

    private func serverRowLabel(_ server: NimboSubscriptionServer, isSelected: Bool) -> some View {
        let isFav = favoriteIDs.contains(server.id)
        let badge = serverCategoryBadge(server)
        return HStack(alignment: .top, spacing: 12) {
            if selectingServerID == server.id {
                ProgressView().tint(NimboNative.accent).accessibilityHidden(true)
            } else {
                Image(systemName: isSelected ? "checkmark.circle.fill" : "circle")
                    .foregroundStyle(isSelected ? NimboNative.ink : NimboNative.secondary)
                    .accessibilityHidden(true)
            }
            VStack(alignment: .leading, spacing: 4) {
                HStack(spacing: 6) {
                    Text(server.name).nimboFont(16, weight: .semibold)
                        .fixedSize(horizontal: false, vertical: true)
                    if isFav {
                        Image(systemName: "star.fill")
                            .font(.caption2)
                            .foregroundStyle(NimboNative.accent)
                            .accessibilityHidden(true)
                    }
                }
                HStack(spacing: 6) {
                    Text(server.connectionLabel.isEmpty ? server.protocol.uppercased() : server.connectionLabel)
                        .nimboFont(12, relativeTo: .caption).foregroundStyle(NimboNative.secondary)
                    if let badge {
                        Text(badge)
                            .font(.caption2.weight(.semibold))
                            .padding(.horizontal, 6)
                            .padding(.vertical, 2)
                            .nimboMaterial(NimboNative.accent.opacity(0.16), in: Capsule())
                            .foregroundStyle(NimboNative.accent)
                    }
                }
            }
            Spacer(minLength: 0)
        }
        .padding(12)
        .frame(maxWidth: .infinity, minHeight: 48, alignment: .leading)
        .nimboMaterial(isSelected ? NimboNative.raised : Color.clear, in: RoundedRectangle(cornerRadius: 12), interactive: true, tinted: isSelected)
        .overlay(RoundedRectangle(cornerRadius: 12).strokeBorder(NimboNative.accent, lineWidth: isSelected ? 2 : 0))
        .contentShape(RoundedRectangle(cornerRadius: 12))
    }

    private func categoryHeader(_ title: String, count: Int, categoryKey: String) -> some View {
        let isCollapsed = collapsedCategories.contains(categoryKey)
        return Button {
            if isCollapsed {
                collapsedCategories.remove(categoryKey)
            } else {
                collapsedCategories.insert(categoryKey)
            }
        } label: {
            HStack(spacing: 8) {
                Text("\(title) · \(count)")
                    .nimboFont(12, relativeTo: .caption, weight: .semibold)
                    .foregroundStyle(NimboNative.secondary)
                Spacer(minLength: 0)
                Image(systemName: isCollapsed ? "chevron.right" : "chevron.down")
                    .font(.caption2)
                    .foregroundStyle(NimboNative.secondary)
            }
            .padding(.horizontal, 6)
            .padding(.vertical, 6)
        }
        .buttonStyle(.plain)
    }

    private func serverToolbar(_ profile: NimboSubscriptionProfile) -> some View {
        VStack(alignment: .leading, spacing: 8) {
            HStack(spacing: 8) {
                Image(systemName: "magnifyingglass")
                    .foregroundStyle(NimboNative.secondary)
                TextField("Поиск серверов…", text: $searchQuery)
                    .nimboFont(14)
                    .textInputAutocapitalization(.never)
                    .autocorrectionDisabled()
                if !searchQuery.isEmpty {
                    Button { searchQuery = "" } label: {
                        Image(systemName: "xmark.circle.fill")
                            .foregroundStyle(NimboNative.secondary)
                    }
                    .buttonStyle(.plain)
                }
            }
            .padding(10)
            .nimboMaterial(NimboNative.raised, in: RoundedRectangle(cornerRadius: 12))

            ScrollView(.horizontal, showsIndicators: false) {
                HStack(spacing: 6) {
                    ForEach(ServerQuickFilter.allCases) { filter in
                        Button { quickFilter = filter } label: {
                            Text(filter.rawValue)
                                .nimboFont(12, relativeTo: .caption, weight: .semibold)
                                .padding(.horizontal, 10)
                                .padding(.vertical, 6)
                                .nimboMaterial(quickFilter == filter ? NimboNative.accent.opacity(0.22) : NimboNative.raised, in: Capsule(), interactive: true, tinted: quickFilter == filter)
                                .foregroundStyle(quickFilter == filter ? NimboNative.accent : NimboNative.secondary)
                        }
                        .buttonStyle(.plain)
                    }
                    ForEach(ServerSortMode.allCases) { mode in
                        Button { sortMode = mode } label: {
                            Text(mode.rawValue)
                                .nimboFont(12, relativeTo: .caption, weight: .semibold)
                                .padding(.horizontal, 10)
                                .padding(.vertical, 6)
                                .nimboMaterial(sortMode == mode ? NimboNative.ink.opacity(0.14) : NimboNative.raised, in: Capsule(), interactive: true, tinted: sortMode == mode)
                                .foregroundStyle(sortMode == mode ? NimboNative.ink : NimboNative.secondary)
                        }
                        .buttonStyle(.plain)
                    }
                }
            }

            healthSummaryBar(profile)
            recentStrip(profile)
        }
    }

    private func healthSummaryBar(_ profile: NimboSubscriptionProfile) -> some View {
        let items = filteredServers(for: profile)
        return HStack(spacing: 8) {
            Text("Серверов: \(items.count)/\(profile.servers.count)")
                .nimboFont(12, relativeTo: .caption, weight: .medium)
                .foregroundStyle(NimboNative.secondary)
            Spacer(minLength: 0)
            Button {
                NotificationCenter.default.post(name: Notification.Name("com.nimbo.action.ping-all"), object: nil)
            } label: {
                Text("Пинг всех")
                    .nimboFont(12, relativeTo: .caption, weight: .semibold)
                    .padding(.horizontal, 8)
                    .padding(.vertical, 5)
                    .nimboMaterial(NimboNative.raised, in: Capsule())
            }
            .buttonStyle(.plain)
            Button {
                NotificationCenter.default.post(name: Notification.Name("com.nimbo.action.connect-fastest"), object: nil)
            } label: {
                Text("Быстрейший")
                    .nimboFont(12, relativeTo: .caption, weight: .semibold)
                    .padding(.horizontal, 8)
                    .padding(.vertical, 5)
                    .nimboMaterial(NimboNative.accent.opacity(0.18), in: Capsule())
                    .foregroundStyle(NimboNative.accent)
            }
            .buttonStyle(.plain)
        }
        .padding(.horizontal, 10)
        .padding(.vertical, 8)
        .nimboMaterial(NimboNative.raised, in: RoundedRectangle(cornerRadius: 10))
    }

    @ViewBuilder
    private func recentStrip(_ profile: NimboSubscriptionProfile) -> some View {
        let recents = recentIDs.compactMap { id in profile.servers.first { $0.id == id } }
        if !recents.isEmpty {
            ScrollView(.horizontal, showsIndicators: false) {
                HStack(spacing: 6) {
                    Text("Недавние:")
                        .nimboFont(11, relativeTo: .caption2, weight: .semibold)
                        .foregroundStyle(NimboNative.secondary)
                    ForEach(recents) { srv in
                        Button { Task { await select(srv) } } label: {
                            Text(srv.name)
                                .nimboFont(11, relativeTo: .caption2, weight: .medium)
                                .padding(.horizontal, 8)
                                .padding(.vertical, 4)
                                .nimboMaterial(NimboNative.raised, in: Capsule())
                        }
                        .buttonStyle(.plain)
                        .disabled(isWorking)
                    }
                }
            }
        }
    }

    private var favoriteIDs: Set<String> {
        Set(favoriteIdsRaw.split(separator: "\n").map(String.init))
    }

    private var recentIDs: [String] {
        recentIdsRaw.split(separator: "\n").map(String.init)
    }

    private func toggleFavorite(_ id: String) {
        var next = favoriteIDs
        if next.contains(id) {
            next.remove(id)
        } else {
            next.insert(id)
        }
        favoriteIdsRaw = next.sorted().joined(separator: "\n")
    }

    private func recordRecent(_ id: String) {
        let updated = [id] + recentIDs.filter { $0 != id }
        recentIdsRaw = updated.prefix(3).joined(separator: "\n")
    }

    private func isAdBlock(_ server: NimboSubscriptionServer) -> Bool {
        let lower = server.name.lowercased()
        return ["adblock", "ad-block", "ad_block", "ad block", "адблок", "без рекламы", "no ads", "noads"]
            .contains { lower.contains($0) }
    }

    private func isBypass(_ server: NimboSubscriptionServer) -> Bool {
        let lower = server.name.lowercased()
        return ["обход", "bypass", "whitelist", "white list", "белый список", "lte"]
            .contains { lower.contains($0) }
    }

    private func serverCategoryBadge(_ server: NimboSubscriptionServer) -> String? {
        if isAdBlock(server) { return "AdBlock" }
        if isBypass(server) { return "LTE" }
        return nil
    }

    private func matchesQuery(_ server: NimboSubscriptionServer, _ needle: String) -> Bool {
        if needle.isEmpty { return true }
        if server.name.localizedCaseInsensitiveContains(needle)
            || server.connectionLabel.localizedCaseInsensitiveContains(needle)
            || server.host.localizedCaseInsensitiveContains(needle) {
            return true
        }
        let lower = needle.lowercased()
        if lower.contains("adblock") || lower.contains("адблок") || lower.contains("без рекламы") || lower.contains("реклам") {
            return isAdBlock(server)
        }
        if lower.contains("bypass") || lower.contains("обход") || lower.contains("lte") {
            return isBypass(server)
        }
        return false
    }

    private func filteredServers(for profile: NimboSubscriptionProfile) -> [NimboSubscriptionServer] {
        let needle = searchQuery.trimmingCharacters(in: .whitespacesAndNewlines)
        let favs = favoriteIDs
        let filtered = profile.servers.filter { srv in
            let filterOk: Bool
            switch quickFilter {
            case .all: filterOk = true
            case .favorites: filterOk = favs.contains(srv.id)
            case .adblock: filterOk = isAdBlock(srv)
            case .bypass: filterOk = isBypass(srv)
            }
            return filterOk && matchesQuery(srv, needle)
        }
        let sorted: [NimboSubscriptionServer]
        switch sortMode {
        case .original:
            sorted = filtered
        case .name:
            sorted = filtered.sorted { $0.name.localizedCaseInsensitiveCompare($1.name) == .orderedAscending }
        }
        let favList = sorted.filter { favs.contains($0.id) }
        let restList = sorted.filter { !favs.contains($0.id) }
        return favList + restList
    }

    private func groupedSections(for profile: NimboSubscriptionProfile) -> [ServerCategoryGroup] {
        let items = filteredServers(for: profile)
        guard groupServersByCategory && quickFilter == .all && items.count > 1 else { return [] }
        let favs = favoriteIDs
        var favoritesGroup: [NimboSubscriptionServer] = []
        var adblockGroup: [NimboSubscriptionServer] = []
        var bypassGroup: [NimboSubscriptionServer] = []
        var regularGroup: [NimboSubscriptionServer] = []
        for srv in items {
            if favs.contains(srv.id) {
                favoritesGroup.append(srv)
            } else if isAdBlock(srv) {
                adblockGroup.append(srv)
            } else if isBypass(srv) {
                bypassGroup.append(srv)
            } else {
                regularGroup.append(srv)
            }
        }
        var result: [ServerCategoryGroup] = []
        if !favoritesGroup.isEmpty { result.append(ServerCategoryGroup(key: "favorites", title: "Избранные", servers: favoritesGroup)) }
        if !adblockGroup.isEmpty { result.append(ServerCategoryGroup(key: "adblock", title: "Без рекламы", servers: adblockGroup)) }
        if !bypassGroup.isEmpty { result.append(ServerCategoryGroup(key: "bypass", title: "Обход LTE", servers: bypassGroup)) }
        if !regularGroup.isEmpty { result.append(ServerCategoryGroup(key: "regular", title: "Все серверы", servers: regularGroup)) }
        return result.count >= 2 ? result : []
    }

    private var importCard: some View {
        NimboSection(title: "ДОБАВИТЬ ПОДПИСКУ") {
            Text("Вставьте ссылку подписки, share-ссылку, Xray JSON или конфигурацию AWG/WireGuard.")
                .nimboFont(14, relativeTo: .subheadline).foregroundStyle(NimboNative.secondary)
            TextField("Ссылка или конфигурация", text: $importText, axis: .vertical)
                .nimboFont(16).monospaced()
                .textInputAutocapitalization(.never).autocorrectionDisabled()
                .lineLimit(2...8)
                .disabled(isWorking)
                .padding(10)
                .nimboMaterial(NimboNative.raised, in: RoundedRectangle(cornerRadius: 14))
                .accessibilityLabel("Ссылка подписки или конфигурация")
            Button { Task { await importConfiguration() } } label: {
                HStack {
                    if isImporting { ProgressView().tint(NimboNative.onAccent) }
                    Text(isImporting ? "Импортируем…" : "Импортировать")
                }
            }
            .buttonStyle(NimboActionStyle(prominent: true))
            .disabled(isWorking || importText.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty)
        }
    }

    private func importConfiguration() async {
        guard !isWorking else { return }
        let source = importText
        guard !source.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty else { return }
        isImporting = true
        resultMessage = nil
        defer { isImporting = false }

        do {
            let profile = try await NimboSubscriptionImporter.importProfile(source)
            activeProfile = profile
            fullConfiguration = try NimboConfigurationStore.shared.loadFullConfiguration()
            meta = NimboSubscriptionMetaStore.current
            importText = ""
            resultIsError = false
            resultMessage = "Добавлено серверов: \(profile.servers.count). При первом подключении iOS запросит разрешение VPN."
        } catch {
            resultIsError = true
            resultMessage = NimboRedactor.redact(error.localizedDescription)
            await NimboDiagnostics.shared.record(
                .error,
                stage: .config,
                code: "IOS_PROFILE_IMPORT_FAILED",
                message: NimboRedactor.redact(error.localizedDescription)
            )
        }
    }

    private func refreshProfile() async {
        guard !isWorking else { return }
        guard vpn.state != .connected, vpn.state != .connecting,
              vpn.state != .preparing, vpn.state != .disconnecting else {
            resultIsError = false
            resultMessage = "Отключите VPN для обновления подписки."
            return
        }
        isImporting = true
        resultIsError = false
        resultMessage = "Обновление подписки…"
        defer { isImporting = false }
        do {
            let profile = try await NimboSubscriptionRepository.shared.refresh()
            activeProfile = profile
            fullConfiguration = try NimboConfigurationStore.shared.loadFullConfiguration()
            meta = NimboSubscriptionMetaStore.current
            resultIsError = false
            resultMessage = "Подписка обновлена: \(profile.servers.count) серверов."
        } catch {
            resultIsError = true
            resultMessage = NimboRedactor.redact(error.localizedDescription)
        }
    }

    @MainActor
    private func select(_ server: NimboSubscriptionServer) async {
        guard !isWorking else { return }
        selectingServerID = server.id
        resultMessage = nil
        defer { selectingServerID = nil }
        do {
            let selection = try await vpn.selectServer(server.id)
            recordRecent(server.id)
            activeProfile = try NimboSubscriptionRepository.shared.loadProfile()
            resultIsError = false
            resultMessage = selection.reconnecting
                ? "Переключаемся на «\(selection.server.name)»…"
                : "Выбран сервер «\(selection.server.name)»."
        } catch {
            // Staging can fail after persistence; do not display stale selection or fake success.
            activeProfile = try? NimboSubscriptionRepository.shared.loadProfile()
            resultIsError = true
            resultMessage = NimboRedactor.redact(error.localizedDescription)
        }
    }

    @MainActor
    private func removeConfiguration() async {
        guard !isWorking else { return }
        isRemoving = true
        defer { isRemoving = false }
        do {
            try await vpn.clearConfiguration()
            try NimboConfigurationStore.shared.removeAll()
            NimboSubscriptionMetaStore.clear()
            meta = .empty
            activeProfile = nil
            fullConfiguration = nil
            resultMessage = nil
        } catch {
            resultIsError = true
            resultMessage = NimboRedactor.redact(error.localizedDescription)
        }
    }

}

private struct NimboServerInspectorSheet: View {
    let server: NimboSubscriptionServer
    let isFavorite: Bool
    let onToggleFavorite: () -> Void
    let onPing: () -> Void
    @Environment(\.dismiss) private var dismiss
    @State private var copied = false

    var body: some View {
        NavigationStack {
            NimboPage {
                VStack(alignment: .leading, spacing: 10) {
                    Text(server.name).nimboFont(18, weight: .semibold)
                    Text("\(server.protocol.uppercased()) · \(server.host):\(server.port)")
                        .nimboFont(13, relativeTo: .caption)
                        .foregroundStyle(NimboNative.secondary)
                    if !server.transport.isEmpty || !server.security.isEmpty {
                        Text("Транспорт: \(server.transport.ifEmpty("tcp")) · Безопасность: \(server.security.ifEmpty("none"))")
                            .nimboFont(13, relativeTo: .caption)
                            .foregroundStyle(NimboNative.secondary)
                    }
                    HStack(spacing: 10) {
                        Button {
                            onPing()
                        } label: {
                            Label("Пинг сервера", systemImage: "gauge.with.dots.needle.67percent")
                        }
                        .buttonStyle(NimboActionStyle())
                        Button {
                            onToggleFavorite()
                        } label: {
                            Label(isFavorite ? "В избранном" : "В избранное", systemImage: isFavorite ? "star.fill" : "star")
                        }
                        .buttonStyle(NimboActionStyle())
                    }
                    Button {
                        UIPasteboard.general.string = server.rawConfiguration
                        copied = true
                    } label: {
                        Label(copied ? "Конфигурация скопирована" : "Скопировать конфиг", systemImage: "doc.on.doc")
                    }
                    .buttonStyle(NimboActionStyle(prominent: true))
                }
                .nimboCard()
            }
            .nimboSheetStyle()
            .navigationTitle("Инспектор сервера")
            .toolbar {
                ToolbarItem(placement: .confirmationAction) {
                    Button("Закрыть") { dismiss() }
                }
            }
        }
    }
}

private extension String {
    func ifEmpty(_ fallback: String) -> String {
        isEmpty ? fallback : self
    }
}
