import SwiftUI
import QingYuCore

struct MainWindowView: View {
    @ObservedObject var viewModel: AppViewModel
    @Environment(\.openWindow) private var openWindow

    var body: some View {
        HStack(spacing: 0) {
            sidebar
                .frame(width: QingYuTheme.largeText ? 254 : 238)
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
                    case .theme:
                        ThemeView(viewModel: viewModel)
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
                            .font(.qingYu(.action, weight: .medium))
                            .foregroundStyle(QingYuTheme.ink)
                        if viewModel.selectedSection == .lexicon, viewModel.latestLexiconUndo != nil {
                            Button(uiText("撤销")) {
                                viewModel.undoLexiconAction()
                            }
                            .font(.qingYu(.action, weight: .semibold))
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
        .frame(minWidth: 1040, minHeight: 640)
        .font(.qingYu(.body))
        .tint(QingYuTheme.accent)
        .onAppear {
            // An AppKit-hosted panel has no SwiftUI scene of its own.
            let action = openWindow
            viewModel.reopenMainWindow = { action(id: "main") }
            viewModel.applyAppearance()
        }
        .sheet(isPresented: $viewModel.showOnboarding) {
            OnboardingView(viewModel: viewModel)
        }
    }

    private var sidebar: some View {
        VStack(alignment: .leading, spacing: 0) {
            HStack(spacing: 11) {
                QingYuLogoMark(size: 44)
                VStack(alignment: .leading, spacing: 2) {
                    Text(uiText("清语输入法")).font(.qingYu(.heading, weight: .semibold))
                        .foregroundStyle(QingYuTheme.ink)
                    Text("TaroBird Voice").font(.qingYu(.caption, weight: .medium, design: .rounded))
                        .foregroundStyle(QingYuTheme.inkTertiary)
                }
                Spacer(minLength: 0)
                InterfaceLanguageMenu(viewModel: viewModel, compact: true)
            }
            .padding(.horizontal, 16)
            .padding(.vertical, 14)

            ScrollView {
                VStack(spacing: 3) {
                    ForEach(NavSection.allCases) { section in
                        if section == .engines { Divider().padding(.vertical, 3).padding(.horizontal, 10) }
                        navRow(section)
                    }
                }
                .padding(.horizontal, 12)
            }
            .scrollBounceBehavior(.basedOnSize)

            VStack(spacing: 9) {
                HStack(spacing: 8) {
                    Button {
                        viewModel.setLauncher(viewModel.launcher == .closed ? .compact : .closed)
                    } label: {
                        Label(viewModel.launcher == .closed ? uiText("打开桌面浮标") : uiText("关闭桌面浮标"), systemImage: "macwindow")
                            .font(.qingYu(.action, weight: .medium))
                            .frame(maxWidth: .infinity, minHeight: 39)
                            .background(QingYuTheme.surface, in: RoundedRectangle(cornerRadius: 11))
                    }
                    .buttonStyle(.plain)
                    Button { viewModel.showOnboarding = true } label: {
                        Image(systemName: "questionmark.circle").font(.qingYu(.editor))
                            .frame(width: 39, height: 39)
                            .background(QingYuTheme.surface, in: RoundedRectangle(cornerRadius: 11))
                    }
                    .buttonStyle(.plain)
                    .help(uiText("快速上手向导"))
                    .accessibilityLabel(uiText("快速上手向导"))
                }
                .foregroundStyle(QingYuTheme.ink)
                HStack(spacing: 7) {
                    Circle().fill(viewModel.settings.aiPolishEnabled
                                  ? ((!viewModel.isRewriteConfiguredCached() || viewModel.lastPolishFailed) ? QingYuTheme.warning : QingYuTheme.success)
                                  : QingYuTheme.inkTertiary.opacity(0.45))
                        .frame(width: 8, height: 8)
                    Button { viewModel.openRewriteSettings() } label: {
                        VStack(alignment: .leading, spacing: 2) {
                            Text(uiText("AI 润色")).font(.qingYu(.action, weight: .semibold))
                                .foregroundStyle(QingYuTheme.ink).lineLimit(1)
                            Text(viewModel.aiPolishStatusSummary).lineLimit(1)
                                .font(.qingYu(.caption)).foregroundStyle(QingYuTheme.inkSecondary)
                        }
                        .frame(maxWidth: .infinity, alignment: .leading)
                        .contentShape(Rectangle())
                    }
                    .buttonStyle(.plain)
                    Toggle("", isOn: Binding(
                        get: { viewModel.settings.aiPolishEnabled },
                        set: { viewModel.toggleAIPolish($0) }
                    ))
                    .labelsHidden()
                    .toggleStyle(.switch)
                    .controlSize(.mini)
                    .accessibilityLabel(uiText("开关 AI 润色"))
                }
                .padding(.horizontal, 12).padding(.vertical, 9)
                .background(QingYuTheme.surface, in: RoundedRectangle(cornerRadius: 13))

                HStack(spacing: 7) {
                    Circle().fill(viewModel.engineHealth.isHealthy ? QingYuTheme.success : QingYuTheme.warning)
                        .frame(width: 8, height: 8)
                    VStack(alignment: .leading, spacing: 3) {
                        Text(viewModel.settings.asrMode.shortTitle).font(.qingYu(.action, weight: .semibold))
                            .foregroundStyle(QingYuTheme.ink).lineLimit(1)
                        Text(viewModel.engineHealth.title).lineLimit(1)
                            .font(.qingYu(.caption)).foregroundStyle(QingYuTheme.inkSecondary)
                    }
                    Spacer(minLength: 2)
                    Button { Task { await viewModel.refreshEngineHealth() } } label: {
                        Image(systemName: "arrow.clockwise").font(.qingYu(.action, weight: .medium))
                            .foregroundStyle(QingYuTheme.accent)
                            .frame(width: 32, height: 32)
                            .background(QingYuTheme.surfaceSubtle, in: Circle())
                    }
                    .buttonStyle(.plain)
                    .help(uiText("重新检测识别引擎"))
                    .accessibilityLabel(uiText("重新检测识别引擎"))
                }
                .padding(12)
                .background(QingYuTheme.surface, in: RoundedRectangle(cornerRadius: 13))
                .help(viewModel.engineHealth.detail)

                versionBadge
            }
            .padding(.horizontal, 16).padding(.bottom, 16)
        }
    }

    private var versionBadge: some View {
        let availableTag = viewModel.updateNotice?.tag_name
        let hasUpdate = availableTag != nil
        let isActive = viewModel.updateDownloadState.isActive
        let isReady = viewModel.updateDownloadState.isReady
        let highlight = hasUpdate || isActive || isReady
        let leftText: String
        let rightText: String
        switch viewModel.updateDownloadState {
        case .downloading(let downloaded, let total):
            let pct = total > 0 ? min(100, max(0, Int((Double(downloaded) / Double(total) * 100.0).rounded()))) : 0
            leftText = uiText("更新中 \(pct)%")
            rightText = uiText("查看更新")
        case .verifying, .installing:
            leftText = uiText("正在准备安装并重启…")
            rightText = uiText("查看更新")
        case .readyToInstall:
            leftText = uiText("更新已就绪")
            rightText = uiText("立即重启")
        case .idle, .failed:
            if let tag = availableTag {
                leftText = uiText("发现新版 \(tag)")
                rightText = uiText("去更新")
            } else {
                leftText = AppViewModel.displayedVersion
                rightText = viewModel.checkingForUpdates ? uiText("检查中…") : uiText("检查更新")
            }
        }
        let dotColor = isReady ? QingYuTheme.success : QingYuTheme.accent
        let fillColor = isReady ? QingYuTheme.successSoft : (highlight ? QingYuTheme.accentSoft : QingYuTheme.surfaceSubtle)
        let borderColor = isReady ? QingYuTheme.successBorder : (highlight ? QingYuTheme.accentBorder : QingYuTheme.border)
        let rightColor = isReady ? QingYuTheme.success : (highlight ? QingYuTheme.accent : QingYuTheme.inkTertiary)
        return Button {
            if highlight {
                viewModel.showUpdateSheet = true
            } else {
                Task { await viewModel.checkForUpdates(manual: true) }
            }
        } label: {
            HStack(spacing: 6) {
                if highlight {
                    Circle().fill(dotColor).frame(width: 7, height: 7)
                }
                Text(leftText)
                    .font(.qingYu(.caption, weight: highlight ? .semibold : .medium))
                    .foregroundStyle(highlight ? QingYuTheme.ink : QingYuTheme.inkSecondary)
                    .lineLimit(1)
                    .truncationMode(.tail)
                Spacer(minLength: 4)
                Text(rightText)
                    .font(.qingYu(.caption, weight: highlight ? .semibold : .regular))
                    .foregroundStyle(rightColor)
                    .fixedSize()
            }
            .padding(.horizontal, 11)
            .padding(.vertical, 7)
            .background(RoundedRectangle(cornerRadius: 10, style: .continuous).fill(fillColor))
            .overlay(RoundedRectangle(cornerRadius: 10, style: .continuous).strokeBorder(borderColor, lineWidth: 1))
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .disabled(viewModel.checkingForUpdates && !highlight)
    }

    private func navRow(_ section: NavSection) -> some View {
        let selected = viewModel.selectedSection == section
        return Button { viewModel.selectedSection = section } label: {
            HStack(spacing: 11) {
                Image(systemName: section.symbolName)
                    .font(.qingYu(.section, weight: selected ? .semibold : .regular))
                    .frame(width: 23)
                Text(section.title).font(.qingYu(.body, weight: selected ? .semibold : .medium))
                Spacer(minLength: 2)
                if let count = badgeCount(for: section) {
                    Text("\(count)").font(.qingYu(.caption, weight: .medium, design: .rounded))
                        .monospacedDigit()
                        .foregroundStyle(QingYuTheme.inkSecondary)
                        .padding(.horizontal, 7).padding(.vertical, 3)
                        .background(selected ? QingYuTheme.accentSoft : QingYuTheme.surface.opacity(0.76), in: Capsule())
                }
            }
            .foregroundStyle(selected ? QingYuTheme.accent : QingYuTheme.inkSecondary)
            .padding(.horizontal, 12)
            .frame(minHeight: 42)
            .background(selected ? QingYuTheme.surface : Color.clear, in: RoundedRectangle(cornerRadius: 11))
            .overlay(alignment: .leading) {
                if selected { Capsule().fill(QingYuTheme.accent).frame(width: 3, height: 19) }
            }
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .accessibilityAddTraits(selected ? .isSelected : [])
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
