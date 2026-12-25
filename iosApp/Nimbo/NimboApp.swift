import SwiftUI
import UIKit

@main
struct NimboApp: App {
    @UIApplicationDelegateAdaptor(NimboAppDelegate.self) private var appDelegate

    var body: some Scene {
        WindowGroup { NimboLaunchView() }
    }
}

@MainActor
final class NimboAppDelegate: NSObject, UIApplicationDelegate {
    func application(_ application: UIApplication,
                     configurationForConnecting session: UISceneSession,
                     options: UIScene.ConnectionOptions) -> UISceneConfiguration {
        let configuration = UISceneConfiguration(name: nil, sessionRole: session.role)
        configuration.delegateClass = NimboQuickActionSceneDelegate.self
        return configuration
    }
}

@MainActor
final class NimboQuickActionSceneDelegate: NSObject, UIWindowSceneDelegate {
    func scene(_ scene: UIScene, willConnectTo session: UISceneSession,
               options connectionOptions: UIScene.ConnectionOptions) {
        if let item = connectionOptions.shortcutItem {
            _ = NimboQuickAction.shared.handle(item)
        }
    }

    func windowScene(_ windowScene: UIWindowScene, performActionFor shortcutItem: UIApplicationShortcutItem,
                     completionHandler: @escaping (Bool) -> Void) {
        completionHandler(NimboQuickAction.shared.handle(shortcutItem))
    }
}

@MainActor
final class NimboQuickAction: ObservableObject {
    static let shared = NimboQuickAction()
    @Published private(set) var hasPendingServerPicker = false

    func handle(_ item: UIApplicationShortcutItem) -> Bool {
        guard item.type == "com.nimbo.choose-server" else { return false }
        hasPendingServerPicker = true
        return true
    }

    func takeServerPicker() -> Bool {
        guard hasPendingServerPicker else { return false }
        hasPendingServerPicker = false
        return true
    }
}
