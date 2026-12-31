import SwiftUI

struct NimboWarpSheet: View {
    let onSaved: () -> Void
    @Environment(\.dismiss) private var dismiss
    @State private var transport = NimboWarp.Transport.awg
    @State private var consent = false
    @State private var replacement = false
    @State private var previous: NimboFullConfiguration?
    @State private var ready = false
    @State private var busy = false
    @State private var message: String?

    var body: some View {
        NavigationStack {
            Form {
                Section {
                    Picker("Транспорт", selection: $transport) {
                        ForEach(NimboWarp.Transport.allCases, id: \.self) { item in
                            Text("\(item.rawValue) · \(item.ports.count)").tag(item)
                        }
                    }.pickerStyle(.segmented)
                    Label("UDP  " + transport.ports.map { String($0) }.joined(separator: "  /  "),
                          systemImage: "network")
                } header: {
                    Text("Транспорт")
                } footer: {
                    Text("После создания выберите порт в группе WARP. Для подключения используйте ядро Auto или Mihomo.")
                }
                if previous != nil {
                    Section {
                        Toggle("Заменить текущий профиль Mihomo", isOn: $replacement)
                    } footer: {
                        Text("На этом устройстве можно хранить один полный профиль Mihomo. Если он вам нужен, сначала сохраните резервную копию.")
                    }
                }
                Section {
                    Link("Условия Cloudflare", destination: URL(string: "https://www.cloudflare.com/application/terms/")!)
                    Toggle("Я принимаю условия WARP", isOn: $consent)
                } footer: {
                    Text("Cloudflare получит публичные ключи и случайный идентификатор устройства. Приватный ключ сохранится в связке ключей iOS.")
                }
                if let message {
                    Text(message).foregroundStyle(.red)
                }
                Button {
                    guard !busy, ready, consent, previous == nil || replacement else { return }
                    busy = true
                    Task { await create() }
                } label: {
                    HStack {
                        if busy { ProgressView() }
                        Text(busy ? "Создаём профиль…" : "Создать профиль WARP")
                    }.frame(maxWidth: .infinity, minHeight: 44)
                }.disabled(!ready || !consent || (previous != nil && !replacement))
            }
            .disabled(busy)
            .navigationTitle("Cloudflare WARP")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) {
                    Button("Закрыть") { dismiss() }.disabled(busy)
                }
            }
            .interactiveDismissDisabled(busy)
            .task {
                do {
                    previous = try NimboConfigurationStore.shared.loadFullConfiguration()
                    ready = true
                } catch {
                    message = "Не удалось прочитать текущий профиль. Повторите после разблокировки устройства."
                }
            }
        }
    }

    @MainActor private func create() async {
        defer { busy = false; consent = false }
        message = nil
        do {
            let profile = try await NimboWarp.create(transport, accepted: consent)
            try Task.checkCancellation()
            try await NimboSubscriptionRepository.shared.importWarp(profile, replacing: previous)
            onSaved()
            dismiss()
        } catch let failure as NimboWarp.Failure {
            message = failure.localizedDescription
        } catch let failure as NimboFullConfigurationError {
            message = failure.localizedDescription
        } catch {
            message = "Не удалось создать профиль WARP. Проверьте подключение и повторите позже."
        }
    }
}
