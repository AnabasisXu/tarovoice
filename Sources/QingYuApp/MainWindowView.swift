import SwiftUI
import QingYuCore

struct MainWindowView: View {
    @ObservedObject var viewModel: AppViewModel

    var body: some View {
        HStack(spacing: 0) {
            sidebar
                .frame(width: 224)
                .background(QingYuTheme.sidebar)

            Divider().overlay(QingYuTheme.border)

            ZStack(alignment: .bottom) {
                Group {
                    switch viewModel.selectedSection {
                    case .sandbox:
                        SandboxView(viewModel: viewModel)
                    case .lexicon:
                        LexiconView(viewModel: viewModel)
                    case .associations:
                        AssociationsView(viewModel: viewModel)
                    case .modes:
                        ModesView(viewModel: viewModel)
                    case .engines:
                        EnginesView(viewModel: viewModel)
                    case .history:
                        HistoryView(viewModel: viewModel)
                    case .permissions:
                        PermissionsView(viewModel: viewModel)
                    }
                }
                .frame(maxWidth: .infinity, maxHeight: .infinity)
                .background(QingYuTheme.canvas)

                if let banner = viewModel.statusBanner {
                    HStack(spacing: 10) {
                        Image(systemName: "info.circle.fill")
                            .foregroundStyle(QingYuTheme.accent)
                        Text(banner)
                            .font(.system(size: 12.5, weight: .medium))
                            .foregroundStyle(QingYuTheme.ink)
                        if viewModel.selectedSection == .lexicon, viewModel.latestLexiconUndo != nil {
                            Button("撤销") {
                                viewModel.undoLexiconAction()
                            }
                            .font(.system(size: 12, weight: .semibold))
                            .foregroundStyle(QingYuTheme.accent)
                            .padding(.horizontal, 8)
                            .padding(.vertical, 3)
                            .background(Capsule().fill(QingYuTheme.accentSoft))
                            .buttonStyle(.plain)
                        }
                    }
                    .padding(.horizontal, 14)
                    .padding(.vertical, 9)
                    .background(Capsule().fill(QingYuTheme.surface))
                    .overlay(Capsule().strokeBorder(QingYuTheme.accentBorder, lineWidth: 1))
                    .shadow(color: Color.black.opacity(0.16), radius: 12, y: 4)
                    .padding(.bottom, 18)
                    .transition(.move(edge: .bottom).combined(with: .opacity))
                }
            }
            .animation(.easeOut(duration: 0.2), value: viewModel.statusBanner)
        }
        .frame(minWidth: 1040, minHeight: 680)
        .sheet(isPresented: $viewModel.showOnboarding) {
            OnboardingView(viewModel: viewModel)
        }
    }

    private var sidebar: some View {
        VStack(alignment: .leading, spacing: 0) {
            // Brand header (TaroBird sibling branding)
            HStack(spacing: 10) {
                QingYuLogoMark(size: 34)
                VStack(alignment: .leading, spacing: 1) {
                    Text("清语输入法")
                        .font(.system(size: 15, weight: .semibold))
                        .foregroundStyle(QingYuTheme.ink)
                    Text("TaroBird 系列 · 语音输入")
                        .font(.system(size: 10.5, weight: .medium))
                        .foregroundStyle(QingYuTheme.inkTertiary)
                }
                Spacer()
            }
            .padding(.horizontal, 16)
            .padding(.top, 18)
            .padding(.bottom, 16)

            // Navigation items
            VStack(spacing: 3) {
                ForEach(NavSection.allCases) { section in
                    let isSelected = viewModel.selectedSection == section
                    Button {
                        viewModel.selectedSection = section
                    } label: {
                        HStack(spacing: 10) {
                            Image(systemName: section.symbolName)
                                .font(.system(size: 13.5, weight: isSelected ? .semibold : .regular))
                                .foregroundStyle(isSelected ? QingYuTheme.accent : QingYuTheme.inkSecondary)
                                .frame(width: 18)
                            Text(section.title)
                                .font(.system(size: 13, weight: isSelected ? .semibold : .regular))
                                .foregroundStyle(isSelected ? QingYuTheme.ink : QingYuTheme.inkSecondary)
                            Spacer()
                            if let count = badgeCount(for: section) {
                                Text("\(count)")
                                    .font(.system(size: 10.5, weight: .medium))
                                    .monospacedDigit()
                                    .foregroundStyle(QingYuTheme.inkTertiary)
                                    .padding(.horizontal, 6)
                                    .padding(.vertical, 1.5)
                                    .background(Capsule().fill(QingYuTheme.surface.opacity(0.9)))
                            }
                        }
                        .padding(.horizontal, 11)
                        .padding(.vertical, 8)
                        .background(
                            RoundedRectangle(cornerRadius: 9, style: .continuous)
                                .fill(isSelected ? QingYuTheme.surface : Color.clear)
                        )
                        .overlay(
                            RoundedRectangle(cornerRadius: 9, style: .continuous)
                                .strokeBorder(isSelected ? QingYuTheme.border : Color.clear, lineWidth: 1)
                        )
                    }
                    .buttonStyle(.plain)
                }
            }
            .padding(.horizontal, 10)

            Spacer()

            // Floating HUD toggle & live engine status
            VStack(alignment: .leading, spacing: 8) {
                Button {
                    viewModel.showOnboarding = true
                } label: {
                    HStack {
                        Image(systemName: "sparkles")
                        Text("快速上手向导")
                        Spacer()
                    }
                    .font(.system(size: 12, weight: .medium))
                    .foregroundStyle(QingYuTheme.inkSecondary)
                    .padding(.horizontal, 10)
                    .padding(.vertical, 6.5)
                    .background(
                        RoundedRectangle(cornerRadius: 8, style: .continuous)
                            .fill(QingYuTheme.surface.opacity(0.7))
                    )
                    .overlay(
                        RoundedRectangle(cornerRadius: 8, style: .continuous)
                            .strokeBorder(QingYuTheme.border, lineWidth: 1)
                    )
                }
                .buttonStyle(.plain)

                Button {
                    viewModel.showFloatingPanel(!viewModel.isFloatingPanelVisible)
                } label: {
                    HStack {
                        Image(systemName: viewModel.isFloatingPanelVisible ? "macwindow.badge.plus" : "rectangle.on.rectangle")
                        Text(viewModel.isFloatingPanelVisible ? "隐藏桌面浮窗" : "呼出桌面浮窗")
                        Spacer()
                    }
                    .font(.system(size: 12, weight: .medium))
                    .foregroundStyle(QingYuTheme.accent)
                    .padding(.horizontal, 10)
                    .padding(.vertical, 7)
                    .background(
                        RoundedRectangle(cornerRadius: 8, style: .continuous)
                            .fill(QingYuTheme.surface)
                    )
                    .overlay(
                        RoundedRectangle(cornerRadius: 8, style: .continuous)
                            .strokeBorder(QingYuTheme.border, lineWidth: 1)
                    )
                }
                .buttonStyle(.plain)

                // Compact TaroBird palette quick-switcher
                HStack(spacing: 6) {
                    Text("配色")
                        .font(.system(size: 11, weight: .medium))
                        .foregroundStyle(QingYuTheme.inkTertiary)
                    Spacer()
                    ForEach(AppPalette.allCases) { p in
                        let sw = QingYuTheme.swatchPair(for: p)
                        let active = viewModel.settings.palette == p
                        Button {
                            viewModel.settings.palette = p
                            viewModel.persistSettings()
                        } label: {
                            ZStack {
                                Circle().fill(sw.rail).frame(width: 18, height: 18)
                                Circle().fill(sw.accent).frame(width: 10, height: 10)
                            }
                            .overlay(
                                Circle().strokeBorder(active ? QingYuTheme.ink : QingYuTheme.borderStrong, lineWidth: active ? 1.8 : 0.8)
                            )
                        }
                        .buttonStyle(.plain)
                        .help("切换 TaroBird 配色：\(p.title)")
                        .accessibilityLabel("切换配色：\(p.title)")
                    }
                }
                .padding(.horizontal, 4)

                VStack(alignment: .leading, spacing: 5) {
                    HStack(spacing: 6) {
                        Image(systemName: viewModel.engineHealth.isHealthy ? "checkmark.circle.fill" : "exclamationmark.triangle.fill")
                            .font(.system(size: 12))
                            .foregroundStyle(viewModel.engineHealth.isHealthy ? QingYuTheme.success : QingYuTheme.warning)
                        Text(viewModel.settings.asrMode.shortTitle)
                            .font(.system(size: 12, weight: .semibold))
                            .foregroundStyle(QingYuTheme.ink)
                            .lineLimit(1)
                        Spacer()
                        Button {
                            Task { await viewModel.refreshEngineHealth() }
                        } label: {
                            Image(systemName: "arrow.clockwise")
                                .font(.system(size: 11))
                                .foregroundStyle(QingYuTheme.inkSecondary)
                        }
                        .buttonStyle(.plain)
                        .help("重新检测识别引擎")
                        .accessibilityLabel("重新检测识别引擎")
                    }
                    Text("\(viewModel.engineHealth.title) · \(viewModel.engineHealth.detail)")
                        .font(.system(size: 11))
                        .foregroundStyle(QingYuTheme.inkSecondary)
                        .lineLimit(2)
                    EngineLocationBadge(location: viewModel.engineHealth.location)
                        .padding(.top, 2)
                }
                .padding(10)
                .background(
                    RoundedRectangle(cornerRadius: 10, style: .continuous)
                        .fill(QingYuTheme.surface)
                )
                .overlay(
                    RoundedRectangle(cornerRadius: 10, style: .continuous)
                        .strokeBorder(QingYuTheme.border, lineWidth: 1)
                )
            }
            .padding(12)
        }
    }

    private func badgeCount(for section: NavSection) -> Int? {
        switch section {
        case .lexicon: return viewModel.entries.count
        case .associations: return viewModel.associations.count
        case .history: return viewModel.history.isEmpty ? nil : viewModel.history.count
        default: return nil
        }
    }
}
