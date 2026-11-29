import SwiftUI

struct NimboProfileInfoView: View {
    let title: String
    @Environment(\.dismiss) private var dismiss
    private var meta: NimboSubscriptionMeta { NimboSubscriptionMetaStore.current }

    var body: some View {
        NavigationStack {
            NimboPage {
                NimboNotice(title: meta.title ?? title, detail: "Информация о подписке", symbol: "info.circle")
                if meta.updatedAt == 0 {
                    NimboNotice(title: "Сведения пока недоступны", detail: "Обновите подписку, чтобы получить лимиты и описание от провайдера.").nimboCard()
                } else {
                    NimboSection(title: "ТРАФИК И СРОК") {
                        Text("Использовано: \(ByteCountFormatter.string(fromByteCount: meta.usedTraffic, countStyle: .binary))")
                        Text(meta.totalTraffic > 0
                             ? "Лимит: \(ByteCountFormatter.string(fromByteCount: meta.totalTraffic, countStyle: .binary))"
                             : "Лимит не указан")
                        if meta.expireAt > 0 {
                            Text("Действует до: \(Date(timeIntervalSince1970: meta.expireAt).formatted(date: .abbreviated, time: .omitted))")
                        } else {
                            Text("Срок не указан")
                        }
                    }
                }
                if let description = meta.announce, !description.isEmpty {
                    NimboSection(title: "ОПИСАНИЕ ПРОВАЙДЕРА") {
                        Text(description).fixedSize(horizontal: false, vertical: true).textSelection(.enabled)
                    }
                }
                if let url = externalURL(meta.websiteUrl) {
                    Link(destination: url) { Label("Сайт провайдера", systemImage: "arrow.up.right") }
                        .buttonStyle(NimboActionStyle())
                }
                if let url = externalURL(meta.supportUrl) {
                    Link(destination: url) { Label("Поддержка", systemImage: "bubble.left") }
                        .buttonStyle(NimboActionStyle())
                }
            }
            .nimboSheetStyle()
            .navigationTitle("О подписке")
            .toolbar {
                ToolbarItem(placement: .confirmationAction) {
                    Button("Готово") { dismiss() }.frame(minWidth: 44, minHeight: 44)
                }
            }
        }
    }

    private func externalURL(_ value: String?) -> URL? {
        guard let value, let url = URL(string: value),
              ["https", "http", "tg", "mailto"].contains(url.scheme?.lowercased() ?? "") else { return nil }
        return url
    }
}
