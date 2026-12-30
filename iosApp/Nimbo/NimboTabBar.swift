import SwiftUI
import UIKit

/// RootView forwards selection to Compose once; this view owns presentation only.
struct NimboTabBar: View {
    @AppStorage("com.nimbo.appearance.navigation") private var menu = ""
    @Binding var selection: NimboTab
    @Environment(\.accessibilityReduceTransparency) private var reduceTransparency
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @Environment(\.colorSchemeContrast) private var contrast
    @Environment(\.dynamicTypeSize) private var dynamicTypeSize
    @Environment(\.verticalSizeClass) private var verticalSizeClass
    @AppStorage("com.nimbo.appearance.haptics") private var haptics = true
    @AppStorage("com.nimbo.appearance.navIconMotion") private var navIconMotion = true
    @AppStorage("com.nimbo.appearance.textScale") private var textScale = 1.0
    @AppStorage("com.nimbo.appearance.accentHex") private var accentHex = "E8E8E8"
    @AppStorage("com.nimbo.appearance.seasonalTheme") private var seasonalTheme = "default"
    @Environment(\.colorScheme) private var colorScheme
    @Namespace private var tabGlassNamespace

    private var expanded: Bool { dynamicTypeSize >= .xxxLarge || textScale > 1.15 }
    private var barShape: RoundedRectangle { RoundedRectangle(cornerRadius: expanded ? 28 : 34, style: .continuous) }
    private var opaqueChrome: Bool { reduceTransparency || contrast == .increased }

    private var customAccent: UInt32? {
        let hex = accentHex.replacingOccurrences(of: "#", with: "").uppercased()
        guard hex != "E8E8E8", hex.count == 6 else { return nil }
        return UInt32(hex, radix: 16)
    }

    /// New Year chrome uses the same gold as the Compose role pack.
    private var seasonalAccent: UInt32? {
        guard seasonalTheme == "new_year" else { return nil }
        return colorScheme == .dark ? 0xF4CE7A : 0x7A5200
    }

    private var activeAccent: UInt32? { customAccent ?? seasonalAccent }

    private var selectedFill: Color {
        guard let hex = activeAccent else {
            if opaqueChrome { return NimboNative.ink.opacity(0.12) }
            return colorScheme == .dark ? Color.white.opacity(0.16) : Color.black.opacity(0.08)
        }
        return Color(red: Double((hex >> 16) & 255) / 255,
                     green: Double((hex >> 8) & 255) / 255, blue: Double(hex & 255) / 255)
    }

    private var selectedInk: Color {
        guard let hex = activeAccent else { return NimboNative.ink }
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
                    ForEach(NimboTab.arranged(NimboTab.navigationTabs, menu)) { tab in
                        Button { select(tab) } label: {
                            Label(tab.title, systemImage: selection.navigationTab == tab ? "checkmark" : tab.symbol)
                        }
                    }
                } label: {
                    HStack {
                        Text(selection.navigationTab.title).nimboFont(17, weight: .semibold)
                            .fixedSize(horizontal: false, vertical: true)
                        Spacer(minLength: 8)
                        Image(systemName: "chevron.up.chevron.down").accessibilityHidden(true)
                    }
                    .padding(12)
                    .frame(maxWidth: .infinity, minHeight: 48)
                    .foregroundStyle(NimboNative.ink)
                }
                .accessibilityLabel("Разделы приложения")
                .accessibilityValue(Text(selection.navigationTab.title))
            } else if expanded {
                LazyVGrid(columns: [GridItem(.flexible()), GridItem(.flexible())], spacing: 4) {
                    tabs
                }
            } else {
                NimboLabelLayout { tabs }
            }
        }
        .padding(5)
        .modifier(NimboTabBarGlassModifier(shape: barShape, opaque: opaqueChrome, colorScheme: colorScheme))
        .frame(maxWidth: 680)
        .padding(.horizontal, 10)
        .padding(.top, 8)
        .padding(.bottom, 6)
    }

    private var tabs: some View {
        ForEach(NimboTab.arranged(NimboTab.navigationTabs, menu)) { tab in
            let isSelected = selection.navigationTab == tab
            Button {
                select(tab)
            } label: {
                VStack(spacing: 4) {
                    Image(systemName: tab.symbol)
                        .font(.system(size: 20, weight: isSelected ? .semibold : .regular))
                        .frame(width: 24, height: 24)
                        .accessibilityHidden(true)
                    Text(tab.title).nimboFont(11, relativeTo: .caption2, weight: .semibold)
                        .lineLimit(1)
                        .minimumScaleFactor(0.72)
                        .frame(minHeight: 16)
                }
                .padding(.horizontal, 5)
                .padding(.vertical, 6)
                .frame(maxWidth: .infinity, minHeight: 54)
                .foregroundStyle(isSelected ? selectedInk : NimboNative.secondary)
                .background {
                    if isSelected {
                        RoundedRectangle(cornerRadius: 24, style: .continuous)
                            .fill(selectedFill)
                            .overlay {
                                if activeAccent == nil && !opaqueChrome {
                                    RoundedRectangle(cornerRadius: 24, style: .continuous)
                                        .strokeBorder(
                                            Color.white.opacity(colorScheme == .dark ? 0.22 : 0.65),
                                            lineWidth: 0.75
                                        )
                                }
                            }
                            .matchedGeometryEffect(id: "nimbo.tab.selection", in: tabGlassNamespace)
                    }
                }
                .contentShape(Rectangle())
            }
            .buttonStyle(.plain)
            .accessibilityLabel(Text(tab.title))
            .accessibilityAddTraits(isSelected ? [.isSelected] : [])
            .accessibilityIdentifier("nimbo.tab.\(tab.rawValue)")
        }
    }

    private func select(_ tab: NimboTab) {
        guard tab != selection else { return }
        withAnimation(reduceMotion || !navIconMotion ? nil : .spring(response: 0.22, dampingFraction: 0.92)) {
            selection = tab
        }
        if haptics { UIImpactFeedbackGenerator(style: .soft).impactOccurred() }
    }
}

/// Size for the actual localized label and keep an equal amount of spare space around each one.
private struct NimboLabelLayout: Layout {
    private func widths(_ width: CGFloat, _ views: Subviews) -> [CGFloat] {
        let count = CGFloat(max(1, views.count))
        let usable = max(0, width - (count - 1) * 2)
        let natural = views.map { $0.sizeThatFits(.unspecified).width }
        let total = natural.reduce(0, +)
        let ratio = min(1, usable / max(1, total))
        let extra = (usable - ratio * total) / count
        return natural.map { $0 * ratio + extra }
    }

    func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) -> CGSize {
        let width = proposal.width ?? 340
        let cells = widths(width, subviews)
        let height = zip(subviews, cells).map { view, w in
            view.sizeThatFits(ProposedViewSize(width: w, height: nil)).height
        }.max() ?? 54
        return CGSize(width: width, height: height)
    }

    func placeSubviews(in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) {
        var x = bounds.minX
        for (view, width) in zip(subviews, widths(bounds.width, subviews)) {
            view.place(at: CGPoint(x: x, y: bounds.midY), anchor: .leading,
                proposal: ProposedViewSize(width: width, height: bounds.height))
            x += width + 2
        }
    }
}

private struct NimboTabBarGlassModifier<S: InsettableShape>: ViewModifier {
    let shape: S
    let opaque: Bool
    let colorScheme: ColorScheme

    @ViewBuilder func body(content: Content) -> some View {
        if opaque {
            content
                .background(NimboNative.panel, in: shape)
                .overlay(shape.strokeBorder(NimboNative.border, lineWidth: 1))
        } else if #available(iOS 26.0, *) {
            GlassEffectContainer(spacing: 4) {
                content
                    .glassEffect(.regular.interactive(), in: shape)
            }
        } else {
            content
                .background {
                    shape.fill(.ultraThinMaterial)
                        .overlay {
                            shape.fill(
                                LinearGradient(
                                    colors: [
                                        Color.white.opacity(colorScheme == .dark ? 0.14 : 0.45),
                                        .clear
                                    ],
                                    startPoint: .top,
                                    endPoint: .bottom
                                )
                            )
                        }
                        .overlay(
                            shape.strokeBorder(
                                Color.white.opacity(colorScheme == .dark ? 0.18 : 0.55),
                                lineWidth: 0.75
                            )
                        )
                        .overlay(shape.strokeBorder(NimboNative.border.opacity(0.45), lineWidth: 0.5))
                }
                .shadow(
                    color: .black.opacity(colorScheme == .dark ? 0.35 : 0.10),
                    radius: 14,
                    y: 6
                )
        }
    }
}

/// Wide iPad navigation exposes the existing Compose pages without changing iPhone tabs.
struct NimboWideSidebar: View {
    @Binding var selection: NimboTab
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @AppStorage("com.nimbo.appearance.haptics") private var haptics = true

    @AppStorage("com.nimbo.appearance.navigation") private var menu = ""
    private let primaryTabs: [NimboTab] = [.home, .profiles, .gaming, .stats]
    private let toolTabs: [NimboTab] = [.routing, .modules, .routingProfiles, .notifications]
    private let appTabs: [NimboTab] = [.settings]

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 22) {
                NimboBrand().padding(.horizontal, 12)
                let visible = NimboTab.arranged(primaryTabs + toolTabs, menu)
                let tools = visible.filter { toolTabs.contains($0) && !menu.split(separator: ",").contains(Substring("+" + $0.rawValue)) }
                sidebarSection("ОСНОВНОЕ", tabs: visible.filter { !tools.contains($0) })
                if !tools.isEmpty { sidebarSection("ИНСТРУМЕНТЫ", tabs: tools) }
                sidebarSection("ПРИЛОЖЕНИЕ", tabs: appTabs)
            }
            .padding(16)
            .frame(maxWidth: .infinity, alignment: .leading)
        }
        .frame(width: 248)
        .background(NimboNative.panel)
        .overlay(alignment: .trailing) { NimboNative.border.frame(width: 1) }
    }

    private func sidebarSection(_ heading: LocalizedStringKey, tabs: [NimboTab]) -> some View {
        VStack(alignment: .leading, spacing: 4) {
            Text(heading).nimboFont(10, relativeTo: .caption2, weight: .semibold)
                .foregroundStyle(NimboNative.secondary)
                .padding(.horizontal, 12)
                .padding(.bottom, 4)
            ForEach(tabs) { tab in
                Button {
                    guard selection != tab else { return }
                    withAnimation(reduceMotion ? nil : .easeOut(duration: 0.18)) {
                        selection = tab
                    }
                    if haptics { UIImpactFeedbackGenerator(style: .soft).impactOccurred() }
                } label: {
                    sidebarLabel(tab, selected: selection == tab)
                }
                .buttonStyle(.plain)
                .accessibilityLabel(Text(tab.title))
                .accessibilityAddTraits(selection == tab ? [.isSelected] : [])
                .accessibilityIdentifier("nimbo.sidebar.\(tab.rawValue)")
            }
        }
    }

    private func sidebarLabel(_ tab: NimboTab, selected: Bool) -> some View {
        let weight: Font.Weight = selected ? .semibold : .regular
        let ink: Color = selected ? NimboNative.ink : NimboNative.secondary
        return HStack(spacing: 12) {
            Image(systemName: tab.symbol)
                .frame(width: 20)
                .accessibilityHidden(true)
            Text(tab.title).nimboFont(14, relativeTo: .body, weight: weight)
            Spacer(minLength: 0)
        }
        .padding(.horizontal, 12)
        .frame(minHeight: 48)
        .frame(maxWidth: .infinity, alignment: .leading)
        .foregroundStyle(ink)
        .background {
            if selected {
                RoundedRectangle(cornerRadius: 14).fill(NimboNative.raised)
            }
        }
        .contentShape(Rectangle())
    }
}
