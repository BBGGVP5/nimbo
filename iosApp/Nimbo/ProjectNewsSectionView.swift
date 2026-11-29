import SwiftUI

/// «Новости проекта» в About: загрузка, список, пустое состояние и ошибка.
struct ProjectNewsSectionView: View {
    @StateObject private var store = ProjectNewsStore()

    var body: some View {
        NimboSection(title: "НОВОСТИ ПРОЕКТА") {
            switch store.state {
            case .loading:
                loadingRows
            case .failed:
                HStack(spacing: 12) {
                    Text("Не удалось загрузить новости")
                        .nimboFont(14, relativeTo: .subheadline)
                        .foregroundStyle(NimboNative.secondary)
                    Spacer(minLength: 8)
                    Button("Повторить") { store.retry() }
                        .nimboFont(14, relativeTo: .subheadline, weight: .semibold)
                        .foregroundStyle(NimboNative.ink)
                }
            case .empty:
                Text("Пока нет новостей")
                    .nimboFont(14, relativeTo: .subheadline)
                    .foregroundStyle(NimboNative.secondary)
            case .loaded(let feed):
                if feed.origin == .fallback {
                    Text("Показаны сохранённые новости — сеть недоступна")
                        .nimboFont(12, relativeTo: .caption)
                        .foregroundStyle(NimboNative.secondary)
                }
                ForEach(feed.items) { item in
                    Link(destination: item.url) {
                        ProjectNewsRowView(item: item)
                    }
                    .buttonStyle(.plain)
                    .accessibilityHint("Открыть релиз на GitHub")
                }
            }
        }
        .task { await store.loadIfNeeded() }
    }

    private var loadingRows: some View {
        VStack(alignment: .leading, spacing: 10) {
            ForEach(0 ..< 3, id: \.self) { index in
                RoundedRectangle(cornerRadius: 6)
                    .fill(NimboNative.raised)
                    .frame(height: 14)
                    .frame(maxWidth: index == 2 ? 190 : .infinity, alignment: .leading)
            }
        }
        .accessibilityElement(children: .ignore)
        .accessibilityLabel("Загружаем новости…")
    }
}

private struct ProjectNewsRowView: View {
    let item: ProjectNewsEntry

    var body: some View {
        VStack(alignment: .leading, spacing: 5) {
            HStack(alignment: .firstTextBaseline, spacing: 8) {
                Text(item.title)
                    .nimboFont(15, relativeTo: .body, weight: .semibold)
                    .foregroundStyle(NimboNative.ink)
                    .lineLimit(1)
                Spacer(minLength: 8)
                Text(item.version)
                    .nimboFont(12, relativeTo: .caption)
                    .foregroundStyle(NimboNative.secondary)
            }
            if !item.summary.isEmpty {
                Text(item.summary)
                    .nimboFont(13, relativeTo: .caption)
                    .foregroundStyle(NimboNative.secondary)
                    .lineLimit(3)
                    .fixedSize(horizontal: false, vertical: true)
            }
            HStack(spacing: 8) {
                if item.prerelease {
                    Text("БЕТА")
                        .nimboFont(10, relativeTo: .caption2, weight: .semibold)
                        .foregroundStyle(NimboNative.accent)
                        .padding(.horizontal, 6)
                        .padding(.vertical, 2)
                        .background(Capsule().fill(NimboNative.accent.opacity(0.12)))
                }
                Text(String(item.publishedAt.prefix(10)))
                    .nimboFont(11, relativeTo: .caption2)
                    .foregroundStyle(NimboNative.secondary)
            }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .contentShape(Rectangle())
    }
}
