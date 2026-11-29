import SwiftUI

enum NimboTab: String, CaseIterable, Identifiable {
    case home
    case profiles
    case stats
    case routing
    case settings

    static let navigationTabs: [NimboTab] = [.home, .profiles, .routing, .settings]

    var id: String { rawValue }

    var title: LocalizedStringKey {
        switch self {
        case .home: "Главная"
        case .profiles: "Профили"
        case .stats: "Статистика"
        case .routing: "Маршруты"
        case .settings: "Настройки"
        }
    }

    var systemImage: String {
        switch self {
        case .home: "house"
        case .profiles: "square.stack.3d.up"
        case .stats: "chart.bar.fill"
        case .routing: "arrow.triangle.branch"
        case .settings: "slider.horizontal.3"
        }
    }

    /// Имя SF Symbol для системной панели.
    var symbol: String { systemImage }

}
