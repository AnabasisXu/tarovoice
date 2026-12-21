import SwiftUI
import QingYuCore

struct ThemeView: View {
    @ObservedObject var viewModel: AppViewModel
    @State private var cachedSession: CandidateSession?
    @State private var cachedLanguage: InterfaceLanguage?

    private static let sampleLevels: [CGFloat] = [
        0.16, 0.28, 0.48, 0.72, 0.56, 0.88, 0.94, 0.64,
        0.38, 0.74, 0.86, 0.52, 0.34, 0.50, 0.78, 0.60,
        0.28, 0.22, 0.46, 0.68, 0.52, 0.30, 0.18, 0.14
    ]

    var body: some View {
        let session = (cachedLanguage == viewModel.interfaceLanguage ? cachedSession : nil) ?? makePreviewSession()
        VStack(spacing: 0) {
            PageTitleBar(uiText("主题"))
            ScrollView {
                VStack(alignment: .leading, spacing: 18) {
                    PageSubtitle(uiText("统一调整字号、配色与深浅外观，并在下方实时预览浮窗样式。"))

                    // Palette selector
                    SectionCard {
                        VStack(alignment: .leading, spacing: 10) {
                            HStack {
                                Text(uiText("外观配色（TaroBird 系列）"))
                                    .font(.qingYu(.section, weight: .semibold))
                                Spacer()
                                Text(uiText("默认跟随 TaroBird 黑白 · 浅暖灰"))
                                    .font(.qingYu(.note))
                                    .foregroundStyle(QingYuTheme.inkTertiary)
                            }
                            LazyVGrid(
                                columns: Array(repeating: GridItem(.flexible(), spacing: 10),
                                               count: QingYuTheme.largeText ? 2 : 4),
                                spacing: 10
                            ) {
                                ForEach(AppPalette.allCases) { p in
                                    let sw = QingYuTheme.swatchPair(for: p)
                                    let active = viewModel.settings.palette == p
                                    Button {
                                        viewModel.settings.palette = p
                                        viewModel.persistSettings()
                                    } label: {
                                        HStack(spacing: 10) {
                                            ZStack {
                                                RoundedRectangle(cornerRadius: 7, style: .continuous)
                                                    .fill(sw.rail)
                                                    .frame(width: 30, height: 26)
                                                    .overlay(RoundedRectangle(cornerRadius: 7).strokeBorder(QingYuTheme.border, lineWidth: 0.8))
                                                Circle()
                                                    .fill(sw.accent)
                                                    .frame(width: 12, height: 12)
                                            }
                                            VStack(alignment: .leading, spacing: 1) {
                                                Text(p == .monoWarmGray ? uiText("浅暖灰") : p.title)
                                                    .font(.qingYu(.action, weight: .semibold))
                                                    .foregroundStyle(QingYuTheme.ink)
                                                Text(p == .monoWarmGray ? uiText("默认") : p.subtitle)
                                                    .font(.qingYu(.caption))
                                                    .foregroundStyle(QingYuTheme.inkTertiary)
                                            }
                                            Spacer(minLength: 0)
                                            if active {
                                                Image(systemName: "checkmark.circle.fill")
                                                    .font(.qingYu(.body))
                                                    .foregroundStyle(QingYuTheme.accent)
                                            }
                                        }
                                        .padding(10)
                                        .frame(maxWidth: .infinity, alignment: .leading)
                                        .background(RoundedRectangle(cornerRadius: 10).fill(active ? QingYuTheme.accentSoft : QingYuTheme.surfaceSubtle.opacity(0.6)))
                                        .overlay(RoundedRectangle(cornerRadius: 10).strokeBorder(active ? QingYuTheme.accentBorder : QingYuTheme.border, lineWidth: 1))
                                    }
                                    .buttonStyle(.plain)
                                    .accessibilityAddTraits(active ? .isSelected : [])
                                }
                            }
                        }
                    }

                    // Reading size + Appearance mode
                    HStack(alignment: .top, spacing: 14) {
                        SectionCard {
                            VStack(alignment: .leading, spacing: 10) {
                                Text(uiText("界面字号"))
                                    .font(.qingYu(.section, weight: .semibold))
                                    .foregroundStyle(QingYuTheme.ink)
                                HStack(spacing: 10) {
                                    sizeCard(title: uiText("标准"), subtitle: uiText("默认紧凑排版"), isLarge: false)
                                    sizeCard(title: uiText("大字"), subtitle: uiText("整体放大 2 pt，更易阅读"), isLarge: true)
                                }
                                .fixedSize(horizontal: false, vertical: true)
                                Spacer(minLength: 0)
                            }
                            .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
                        }
                        .frame(maxWidth: .infinity, maxHeight: .infinity)

                        SectionCard {
                            VStack(alignment: .leading, spacing: 10) {
                                Text(uiText("深浅外观"))
                                    .font(.qingYu(.section, weight: .semibold))
                                    .foregroundStyle(QingYuTheme.ink)
                                Picker(uiText("深浅外观"), selection: Binding(
                                    get: { viewModel.settings.appearanceMode },
                                    set: {
                                        viewModel.settings.appearanceMode = $0
                                        viewModel.persistSettings()
                                    }
                                )) {
                                    ForEach(AppearanceMode.allCases) { mode in
                                        Text(mode.title).tag(mode)
                                    }
                                }
                                .labelsHidden()
                                .pickerStyle(.segmented)
                                .controlSize(.large)
                                .frame(maxWidth: .infinity)
                                Text(uiText("选择「跟随系统」时会随系统浅深色自动切换"))
                                    .font(.qingYu(.note))
                                    .foregroundStyle(QingYuTheme.inkTertiary)
                                    .fixedSize(horizontal: false, vertical: true)
                                Spacer(minLength: 0)
                            }
                            .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
                        }
                        .frame(maxWidth: .infinity, maxHeight: .infinity)
                    }
                    .fixedSize(horizontal: false, vertical: true)

                    // Static floating HUD style preview
                    SectionCard {
                        VStack(alignment: .leading, spacing: 12) {
                            HStack {
                                Text(uiText("浮窗样式预览"))
                                    .font(.qingYu(.section, weight: .semibold))
                                    .foregroundStyle(QingYuTheme.ink)
                                Spacer()
                                Text(uiText("预览会随上方设置变化"))
                                    .font(.qingYu(.note))
                                    .foregroundStyle(QingYuTheme.inkTertiary)
                            }

                            VStack(spacing: 18) {
                                VStack(spacing: 8) {
                                    Text(uiText("候选浮窗"))
                                        .font(.qingYu(.caption, weight: .medium))
                                        .foregroundStyle(QingYuTheme.inkTertiary)
                                    CompactCandidateHUD(
                                        session: session,
                                        activeDrawer: nil,
                                        onToggleDrawer: { _ in },
                                        onEditText: { _ in },
                                        onSwitchScene: { _ in },
                                        onToggleEdit: { _ in },
                                        onLearnPair: { _, _ in },
                                        onRestoreRaw: {},
                                        onUseAlternative: { _ in },
                                        onApplyAssociation: { _ in },
                                        onCopy: {},
                                        onCancel: {},
                                        onCommit: {}
                                    )
                                    .frame(width: QingYuTheme.hudWidth)
                                }

                                VStack(spacing: 8) {
                                    Text(uiText("录音胶囊"))
                                        .font(.qingYu(.caption, weight: .medium))
                                        .foregroundStyle(QingYuTheme.inkTertiary)
                                    RecordingCapsuleView(
                                        appName: uiText("微信"),
                                        scene: .chat,
                                        location: .local,
                                        elapsed: 3.4,
                                        levels: Self.sampleLevels,
                                        onStop: {},
                                        onCancel: {}
                                    )
                                }
                            }
                            .frame(maxWidth: .infinity)
                            .padding(.vertical, 22)
                            .padding(.horizontal, 16)
                            .background(
                                RoundedRectangle(cornerRadius: 14, style: .continuous)
                                    .fill(QingYuTheme.sidebar.opacity(0.65))
                            )
                            .overlay(
                                RoundedRectangle(cornerRadius: 14, style: .continuous)
                                    .strokeBorder(QingYuTheme.border, lineWidth: 1)
                            )
                            .allowsHitTesting(false)
                            .focusable(false)
                            .accessibilityElement(children: .ignore)
                            .accessibilityLabel(uiText("浮窗样式预览"))
                        }
                    }
                }
                .pageMargins()
            }
        }
        .onAppear { refreshPreviewCache() }
        .onChange(of: viewModel.interfaceLanguage) { _, _ in refreshPreviewCache() }
    }

    private func sizeCard(title: String, subtitle: String, isLarge: Bool) -> some View {
        let active = viewModel.settings.prefersLargeText == isLarge
        return Button {
            guard viewModel.settings.prefersLargeText != isLarge else { return }
            viewModel.settings.prefersLargeText = isLarge
            viewModel.persistSettings()
        } label: {
            VStack(alignment: .leading, spacing: 4) {
                HStack {
                    Text(title)
                        .font(.qingYu(.body, weight: .semibold))
                        .foregroundStyle(QingYuTheme.ink)
                    Spacer()
                    Image(systemName: active ? "checkmark.circle.fill" : "circle")
                        .foregroundStyle(active ? QingYuTheme.accent : QingYuTheme.inkTertiary)
                }
                Text(subtitle)
                    .font(.qingYu(.note))
                    .foregroundStyle(QingYuTheme.inkSecondary)
                    .multilineTextAlignment(.leading)
                    .fixedSize(horizontal: false, vertical: true)
                Spacer(minLength: 0)
            }
            .padding(10)
            .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
            .background(RoundedRectangle(cornerRadius: 10).fill(active ? QingYuTheme.accentSoft : QingYuTheme.surfaceSubtle.opacity(0.6)))
            .overlay(RoundedRectangle(cornerRadius: 10).strokeBorder(active ? QingYuTheme.accentBorder : QingYuTheme.border, lineWidth: 1))
        }
        .buttonStyle(.plain)
        .accessibilityAddTraits(active ? .isSelected : [])
    }

    private func refreshPreviewCache() {
        cachedLanguage = viewModel.interfaceLanguage
        cachedSession = makePreviewSession()
    }

    private func makePreviewSession() -> CandidateSession {
        let raw = uiText("嗯，产品评审会定在明天上午。不对，是明天下午三点半。我会提前把 A P I 文档发到群里。")
        let out = ChineseFormatter.format(
            rawText: raw,
            scene: .general,
            settings: AppSettings(),
            entries: []
        )
        return CandidateSession(
            rawText: raw,
            editedText: out.primaryText,
            primaryStyle: out.primaryStyle,
            asrLatencyMs: 637,
            polishLatencyMs: 4,
            scene: .general,
            activeAppName: uiText("微信"),
            activeBundleID: "com.tencent.xinWeChat",
            target: FocusTarget(pid: 0, bundleID: "com.tencent.xinWeChat", appName: uiText("微信")),
            isPrivateApp: false,
            candidates: out.candidates,
            edits: out.edits,
            diffSegments: out.diffSegments,
            appliedReplacements: out.appliedReplacements,
            corrections: out.corrections,
            associations: [],
            asrEngineLabel: uiText("本机 Qwen3-ASR 0.6B"),
            engineLocation: .local
        )
    }
}
