import SwiftUI
import UIKit

/// RootView forwards selection to Compose once; this view owns presentation only.
struct NimboTabBar: View {
    @Binding var selection: NimboTab
    // Retained bridge parameter; legacy decoration does not change universal chrome.
    let elementStyle: String
    @Environment(\.accessibilityReduceTransparency) private var reduceTransparency
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @Environment(\.colorSchemeContrast) private var contrast
    @Environment(\.dynamicTypeSize) private var dynamicTypeSize
    @Environment(\.verticalSizeClass) private var verticalSizeClass
    @AppStorage("com.nimbo.appearance.haptics") private var haptics = true
    @AppStorage("com.nimbo.appearance.refraction") private var refraction = true
    @AppStorage("com.nimbo.appearance.navIconMotion") private var navIconMotion = true
    @AppStorage("com.nimbo.appearance.textScale") private var textScale = 1.0
    @AppStorage("com.nimbo.appearance.accentHex") private var accentHex = "E8E8E8"

    private var expanded: Bool { dynamicTypeSize >= .xxxLarge || textScale > 1.15 }

    private var customAccent: UInt32? {
        let hex = accentHex.replacingOccurrences(of: "#", with: "").uppercased()
        guard hex != "E8E8E8", hex.count == 6 else { return nil }
        return UInt32(hex, radix: 16)
    }

    private var selectedFill: Color {
        guard let hex = customAccent else { return NimboNative.accent }
        return Color(red: Double((hex >> 16) & 255) / 255,
                     green: Double((hex >> 8) & 255) / 255, blue: Double(hex & 255) / 255)
    }

    private var selectedInk: Color {
        guard let hex = customAccent else { return NimboNative.onAccent }
        let channels = [Double((hex >> 16) & 255), Double((hex >> 8) & 255), Double(hex & 255)].map { value in
            let c = value / 255
            return c <= 0.04045 ? c / 12.92 : pow((c + 0.055) / 1.055, 2.4)
        }
        let luminance = channels[0] * 0.2126 + channels[1] * 0.7152 + channels[2] * 0.0722
        return luminance > 0.179 ? .black : .white
    }

    var body: some View {
        Group {
            if dynamicTypeSize.isAccessibilitySize || verticalSizeClass == .compact {
                // One row in short landscape as well as at accessibility sizes.
                Menu {
                    ForEach(NimboTab.navigationTabs) { tab in
                        Button { select(tab) } label: {
                            Label(tab.title, systemImage: selection == tab ? "checkmark" : tab.symbol)
                        }
                    }
                } label: {
                    HStack {
                        Text(selection.title).nimboFont(17, weight: .semibold)
                            .fixedSize(horizontal: false, vertical: true)
                        Spacer(minLength: 8)
                        Image(systemName: "chevron.up.chevron.down").accessibilityHidden(true)
                    }
                    .padding(12)
                    .frame(maxWidth: .infinity, minHeight: 48)
                    .foregroundStyle(NimboNative.ink)
                }
                .accessibilityLabel("Разделы приложения")
                .accessibilityValue(Text(selection.title))
            } else if expanded {
                LazyVGrid(columns: [GridItem(.flexible()), GridItem(.flexible())], spacing: 4) {
                    tabs
                }
            } else {
                HStack(alignment: .top, spacing: 2) { tabs }
            }
        }
        .padding(6)
        .background { barBackground }
        .frame(maxWidth: 680)
        .padding(.horizontal, 16)
        .padding(.top, 8)
        .padding(.bottom, 6)
    }

    private var tabs: some View {
        ForEach(NimboTab.navigationTabs) { tab in
            Button {
                select(tab)
            } label: {
                VStack(spacing: 5) {
                    Image(systemName: tab.symbol).nimboFont(20, relativeTo: .title3)
                        .accessibilityHidden(true)
                    Text(tab.title).nimboFont(11, relativeTo: .caption2, weight: .semibold)
                        .multilineTextAlignment(.center)
                        .fixedSize(horizontal: false, vertical: true)
                }
                .padding(.horizontal, 3)
                .padding(.vertical, 9)
                .frame(maxWidth: .infinity, minHeight: 54)
                .foregroundStyle(selection == tab ? selectedInk : NimboNative.secondary)
                .background(selection == tab ? selectedFill : .clear,
                            in: RoundedRectangle(cornerRadius: 18))
                .contentShape(Rectangle())
            }
            .buttonStyle(.plain)
            .accessibilityLabel(Text(tab.title))
            .accessibilityAddTraits(selection == tab ? [.isSelected] : [])
            .accessibilityIdentifier("nimbo.tab.\(tab.rawValue)")
        }
    }

    private func select(_ tab: NimboTab) {
        guard tab != selection else { return }
        withAnimation(reduceMotion || !navIconMotion ? nil : .easeOut(duration: 0.18)) {
            selection = tab
        }
        if haptics { UIImpactFeedbackGenerator(style: .soft).impactOccurred() }
    }

    @ViewBuilder private var barBackground: some View {
        let shape = RoundedRectangle(cornerRadius: 24)
        if reduceTransparency || contrast == .increased || !refraction {
            shape.fill(NimboNative.panel)
                .overlay(shape.strokeBorder(NimboNative.border, lineWidth: 1))
        } else if #available(iOS 26.0, *) {
            shape.fill(.clear).glassEffect(.regular, in: shape)
        } else {
            shape.fill(.regularMaterial)
                .overlay(shape.strokeBorder(NimboNative.border, lineWidth: 1))
        }
    }
}
