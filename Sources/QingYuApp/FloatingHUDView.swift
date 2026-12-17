import SwiftUI
import QingYuCore

struct FloatingHUDView: View {
    @ObservedObject var viewModel: AppViewModel

    var body: some View {
        Group {
            switch viewModel.hudMode {
            case .hidden:
                EmptyView()
            case .recording(let appName, let scene, let location):
                RecordingCapsuleView(
                    appName: appName,
                    scene: scene,
                    location: location,
                    elapsed: viewModel.recorder.elapsedSeconds,
                    levels: viewModel.recorder.levels,
                    onStop: { viewModel.stopRecordingAndTranscribe() },
                    onCancel: { viewModel.dismissHUD() }
                )
            case .transcribing(let engineLabel, let location):
                TranscribingCapsuleView(
                    engineLabel: engineLabel,
                    location: location,
                    onCancel: { viewModel.dismissHUD() }
                )
            case .candidates(let session):
                CompactCandidateHUD(
                    session: session,
                    activeDrawer: viewModel.activeDrawer,
                    onToggleDrawer: { viewModel.toggleDrawer($0) },
                    onEditText: { viewModel.updateEditedText($0) },
                    onSwitchScene: { viewModel.switchCandidateScene(to: $0) },
                    onToggleEdit: { viewModel.toggleEdit(id: $0) },
                    onLearnPair: { viewModel.learnPair(from: $0, to: $1) },
                    onRestoreRaw: { viewModel.restoreRawText() },
                    onUseAlternative: { viewModel.useAlternativeCandidate($0) },
                    onApplyAssociation: { viewModel.appendAssociationToCandidate($0) },
                    onCopy: { viewModel.copyCurrentResult() },
                    onCancel: { viewModel.dismissHUD() },
                    onCommit: { viewModel.commitCurrentResult() }
                )
                .frame(width: 472)
                .overlay(alignment: .top) {
                    if let problem = viewModel.candidateWarning {
                        Text(problem)
                            .font(.system(size: 12, weight: .medium))
                            .foregroundStyle(QingYuTheme.warning)
                            .padding(8)
                            .background(Capsule().fill(QingYuTheme.warningSoft))
                            .allowsHitTesting(false)
                    }
                }
            case .focusMismatch(let prompt):
                FocusMismatchCard(
                    prompt: prompt,
                    onReturnToExpected: { viewModel.resolveFocusMismatch(.returnToExpected) },
                    onInsertIntoActual: { viewModel.resolveFocusMismatch(.insertIntoActual) },
                    onCopyOnly: { viewModel.resolveFocusMismatch(.copyOnly) }
                )
                .frame(width: 492)
            case .committed(let toast):
                CommittedToastCapsule(
                    toast: toast,
                    onUndo: { viewModel.undoLastCommit() },
                    onRevertRaw: { viewModel.revertLastCommitToRaw() },
                    onClose: { viewModel.dismissHUD() }
                )
            case .error(let info):
                ErrorRecoveryCard(
                    info: info,
                    onRetryAudio: { viewModel.retryPreservedAudio() },
                    onRetryRecording: { viewModel.retryRecording() },
                    onOpenMicSettings: { viewModel.openMicrophoneSettings() },
                    onOpenAccessibilitySettings: { viewModel.openAccessibilitySettings() },
                    onRecheckEngine: { Task { await viewModel.refreshEngineHealth() } },
                    onCopyPreserved: { if let t = info.preservedText { viewModel.copyText(t) } },
                    onClose: { viewModel.dismissHUD() }
                )
                .frame(width: 480)
            }
        }
        .padding(14)
        .fixedSize()
    }
}

// MARK: - 1. Recording Capsule (minimal pill, zero nested borders)

struct RecordingCapsuleView: View {
    let appName: String
    let scene: SceneMode
    let location: EngineLocation
    let elapsed: TimeInterval
    let levels: [CGFloat]
    let onStop: () -> Void
    let onCancel: () -> Void

    private var formattedElapsed: String {
        let totalTenths = Int(elapsed * 10)
        let mins = totalTenths / 600
        let secs = (totalTenths % 600) / 10
        let tenths = totalTenths % 10
        return String(format: "%d:%02d.%d", mins, secs, tenths)
    }

    private var locationColor: Color {
        switch location {
        case .local: return QingYuTheme.success
        case .cloud: return QingYuTheme.warning
        case .simulated: return QingYuTheme.inkTertiary
        }
    }

    var body: some View {
        let displayLevels = Array(levels.suffix(14))
        HStack(spacing: 10) {
            QingYuLogoMark(size: 20, isRecording: true)

            HStack(spacing: 4) {
                Image(systemName: "record.circle.fill")
                    .font(.system(size: 10))
                Text("录音中")
                    .font(.system(size: 12, weight: .semibold))
            }
            .foregroundStyle(QingYuTheme.danger)
            .fixedSize()

            HStack(alignment: .center, spacing: 2.2) {
                ForEach(Array(displayLevels.enumerated()), id: \.offset) { _, level in
                    Capsule()
                        .fill(QingYuTheme.birdFlame)
                        .frame(width: 2.2, height: max(4, level * 18))
                }
            }
            .frame(height: 20)
            .accessibilityHidden(true)

            Text(formattedElapsed)
                .font(.system(size: 12, weight: .medium, design: .rounded))
                .monospacedDigit()
                .foregroundStyle(QingYuTheme.inkSecondary)
                .fixedSize()

            Rectangle()
                .fill(QingYuTheme.border)
                .frame(width: 1, height: 12)

            HStack(spacing: 3.5) {
                Image(systemName: location.symbolName)
                    .font(.system(size: 10.5, weight: .medium))
                Text(location.label)
                    .font(.system(size: 11.5, weight: .medium))
            }
            .foregroundStyle(locationColor)
            .fixedSize()
            .help("目标：\(appName)（\(scene.title)）· \(location.detailLabel)")

            Button("取消", action: onCancel)
                .font(.system(size: 12, weight: .medium))
                .foregroundStyle(QingYuTheme.inkSecondary)
                .padding(.horizontal, 4)
                .buttonStyle(.plain)
                .fixedSize()
                .accessibilityLabel("取消录音")

            Button(action: onStop) {
                Text("完成")
                    .font(.system(size: 12, weight: .semibold))
                    .foregroundStyle(QingYuTheme.accentButtonFg)
                    .padding(.horizontal, 12)
                    .padding(.vertical, 5)
                    .background(Capsule().fill(QingYuTheme.accentButtonBg))
                    .fixedSize()
            }
            .buttonStyle(.plain)
            .accessibilityLabel("停止录音并开始识别")
        }
        .padding(.leading, 10)
        .padding(.trailing, 8)
        .padding(.vertical, 7)
        .background(Capsule().fill(QingYuTheme.hudBackground))
        .overlay(Capsule().strokeBorder(QingYuTheme.border, lineWidth: 0.8))
        .shadow(color: Color.black.opacity(0.14), radius: 20, y: 8)
        .shadow(color: Color.black.opacity(0.05), radius: 3, y: 1)
    }
}

// MARK: - 2. Transcribing Capsule

struct TranscribingCapsuleView: View {
    let engineLabel: String
    let location: EngineLocation
    let onCancel: () -> Void

    private var locationColor: Color {
        switch location {
        case .local: return QingYuTheme.success
        case .cloud: return QingYuTheme.warning
        case .simulated: return QingYuTheme.inkTertiary
        }
    }

    var body: some View {
        HStack(spacing: 9) {
            QingYuLogoMark(size: 18)
            ProgressView()
                .controlSize(.small)
                .scaleEffect(0.8)
            Text("识别中…")
                .font(.system(size: 12, weight: .medium))
                .foregroundStyle(QingYuTheme.ink)
                .fixedSize()
            HStack(spacing: 3) {
                Image(systemName: location.symbolName)
                    .font(.system(size: 10.5))
                Text(location.label)
                    .font(.system(size: 11.5, weight: .medium))
            }
            .foregroundStyle(locationColor)
            .fixedSize()
            .help(engineLabel)
            Button("取消", action: onCancel)
                .font(.system(size: 11.5, weight: .medium))
                .foregroundStyle(QingYuTheme.inkTertiary)
                .padding(.leading, 4)
                .buttonStyle(.plain)
                .accessibilityLabel("取消当前识别")
        }
        .padding(.horizontal, 13)
        .padding(.vertical, 8)
        .background(Capsule().fill(QingYuTheme.hudBackground))
        .overlay(Capsule().strokeBorder(QingYuTheme.border, lineWidth: 0.8))
        .shadow(color: Color.black.opacity(0.14), radius: 18, y: 7)
        .shadow(color: Color.black.opacity(0.05), radius: 3, y: 1)
    }
}

// MARK: - 3. Minimal Candidate HUD (Single-surface editable text + whisper action bar)

/// Report the natural height under a fixed width, even when NSHostingView
/// proposes the panel's previous (taller) size during a drawer switch.
private struct DrawerViewport: Layout {
    func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) -> CGSize {
        guard let content = subviews.first else { return .zero }
        let size = content.sizeThatFits(.unspecified)
        return CGSize(width: size.width, height: min(172, size.height))
    }

    func placeSubviews(in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) {
        subviews.first?.place(at: bounds.origin, anchor: .topLeading, proposal: .unspecified)
    }
}

struct CompactCandidateHUD: View {
    let session: CandidateSession
    let activeDrawer: HUDDrawer?
    let onToggleDrawer: (HUDDrawer) -> Void
    let onEditText: (String) -> Void
    let onSwitchScene: (SceneMode) -> Void
    let onToggleEdit: (String) -> Void
    let onLearnPair: (String, String) -> Void
    let onRestoreRaw: () -> Void
    let onUseAlternative: (CandidateItem) -> Void
    let onApplyAssociation: (AssociationItem) -> Void
    let onCopy: () -> Void
    let onCancel: () -> Void
    let onCommit: () -> Void

    @State private var isHoveringText = false
    @Environment(\.colorScheme) private var colorScheme

    private var appliedCount: Int { session.appliedEdits.count }
    private var suggestedCount: Int { session.suggestedEdits.count }
    private var latencyText: String {
        session.asrLatencyMs > 0 ? "\(session.asrLatencyMs) ms" : "\(session.polishLatencyMs) ms"
    }

    private var locationColor: Color {
        switch session.engineLocation {
        case .local: return QingYuTheme.success
        case .cloud: return QingYuTheme.warning
        case .simulated: return QingYuTheme.inkTertiary
        }
    }

    private func drawers(for alternatives: [CandidateItem]) -> [HUDDrawer] {
        var list: [HUDDrawer] = []
        if appliedCount > 0 || session.hasChangesFromRaw { list.append(.changes) }
        if suggestedCount > 0 { list.append(.suggestions) }
        if !alternatives.isEmpty { list.append(.alternatives) }
        if !session.associations.isEmpty { list.append(.associations) }
        return list
    }

    /// Keep at most 2 quiet inline links in the footer; overflow the rest into the `···` menu.
    /// If the user opens an overflow drawer, promote it temporarily so it stays easy to toggle off.
    private func inlineLinks(from availableDrawers: [HUDDrawer]) -> [HUDDrawer] {
        var picked = Array(availableDrawers.prefix(2))
        if let active = activeDrawer, availableDrawers.contains(active), !picked.contains(active) {
            if picked.count >= 2 { picked.removeLast() }
            picked.append(active)
        }
        return picked
    }

    var body: some View {
        // Similarity filtering runs once per edit, not once per footer link and menu item.
        let alternatives = session.alternativeCandidates
        let availableDrawers = drawers(for: alternatives)
        let inlineDrawers = inlineLinks(from: availableDrawers)
        let overflowDrawers = availableDrawers.filter { !inlineDrawers.contains($0) }
        let visibleDrawer = activeDrawer.flatMap { availableDrawers.contains($0) ? $0 : nil }
        VStack(alignment: .leading, spacing: 0) {
            // Top whisper header: zero pills, zero boxes, icon+text status
            HStack(spacing: 6) {
                QingYuLogoMark(size: 16)

                Menu {
                    ForEach(SceneMode.concreteCases) { mode in
                        Button {
                            onSwitchScene(mode)
                        } label: {
                            Label(mode.title, systemImage: mode == session.scene ? "checkmark" : mode.symbolName)
                        }
                    }
                } label: {
                    Text(session.scene.shortTitle)
                        .font(.system(size: 11.5, weight: .medium))
                        .foregroundStyle(QingYuTheme.inkSecondary)
                }
                .menuStyle(.borderlessButton)
                .fixedSize()
                .help("切换场景（Tab）")
                .accessibilityLabel("当前场景：\(session.scene.title)，点击切换")

                Text("·")
                    .font(.system(size: 11))
                    .foregroundStyle(QingYuTheme.inkTertiary)

                Text(session.activeAppName)
                    .font(.system(size: 11.5))
                    .foregroundStyle(QingYuTheme.inkTertiary)
                    .lineLimit(1)

                if session.hasManualEdits {
                    Text("· 已编辑")
                        .font(.system(size: 11))
                        .foregroundStyle(QingYuTheme.inkTertiary)
                }

                if session.isPrivateApp {
                    HStack(spacing: 3) {
                        Image(systemName: "lock.fill")
                            .font(.system(size: 9.5))
                        Text("隐私")
                            .font(.system(size: 11, weight: .medium))
                    }
                    .foregroundStyle(QingYuTheme.warning)
                    .padding(.leading, 2)
                }

                Spacer(minLength: 8)

                HStack(spacing: 3.5) {
                    Image(systemName: session.engineLocation.symbolName)
                        .font(.system(size: 10.5, weight: .medium))
                    Text(session.engineLocation.label)
                        .font(.system(size: 11, weight: .medium))
                }
                .foregroundStyle(locationColor)
                .fixedSize()
                .help("\(session.engineLocation.detailLabel) · \(session.asrEngineLabel) · \(latencyText)")
                .accessibilityLabel("识别完成，\(session.engineLocation.detailLabel)")
            }
            .padding(.horizontal, 16)
            .padding(.top, 12)
            .padding(.bottom, 8)

            // Hero editable text directly on the floating card surface (no box-in-box)
            TextField(
                "识别结果（可直接编辑）",
                text: Binding(
                    get: { session.editedText },
                    set: { onEditText($0) }
                ),
                axis: .vertical
            )
            .textFieldStyle(.plain)
            .font(.system(size: 14.5, weight: .regular))
            .foregroundStyle(QingYuTheme.ink)
            .lineSpacing(5)
            .lineLimit(1...(visibleDrawer == nil ? 8 : 5))
            .fixedSize(horizontal: false, vertical: true)
            .padding(.horizontal, 8)
            .padding(.vertical, 6)
            .background(
                RoundedRectangle(cornerRadius: 8, style: .continuous)
                    .fill(isHoveringText ? QingYuTheme.surfaceSubtle.opacity(0.48) : Color.clear)
            )
            .padding(.horizontal, 8)
            .padding(.bottom, 10)
            .onHover { isHoveringText = $0 }
            .onKeyPress(keys: [.return, .escape]) { press in
                // Embedded sandbox editor has no NSPanel monitor. Respect IME composition.
                if let input = NSApp.keyWindow?.firstResponder as? NSTextInputClient,
                   input.hasMarkedText() { return .ignored }
                if press.key == .return && press.modifiers == .command {
                    onCommit()
                    return .handled
                }
                if press.key == .escape && press.modifiers.isEmpty {
                    onCancel()
                    return .handled
                }
                return .ignored
            }
            .accessibilityLabel("可编辑的识别结果")

            // On-demand drawer (collapsed by default)
            if let drawer = visibleDrawer {
                let inner = drawerContent(drawer, alternatives: alternatives)
                    .frame(width: 424, alignment: .topLeading)
                DrawerViewport {
                    inner.fixedSize(horizontal: false, vertical: true).hidden()
                }
                .overlay(alignment: .topLeading) {
                    ScrollView(.vertical, showsIndicators: true) { inner }
                        .scrollBounceBehavior(.basedOnSize)
                        .id(drawer)
                }
                .padding(.horizontal, 12)
                .padding(.vertical, 10)
                .frame(maxWidth: .infinity, alignment: .topLeading)
                .background(
                    RoundedRectangle(cornerRadius: 10, style: .continuous)
                        .fill(QingYuTheme.surfaceSubtle.opacity(colorScheme == .dark ? 0.65 : 0.72))
                )
                .overlay(
                    RoundedRectangle(cornerRadius: 10, style: .continuous)
                        .strokeBorder(QingYuTheme.border.opacity(0.7), lineWidth: 0.5)
                )
                .padding(.horizontal, 12)
                .padding(.bottom, 10)
            }

            // Hairline separator
            Rectangle()
                .fill(QingYuTheme.border.opacity(0.75))
                .frame(height: 0.5)

            // Single calm footer bar: quiet links on left, ONE solid primary button on right
            HStack(spacing: 6) {
                ForEach(inlineDrawers, id: \.self) { drawer in
                    footerDrawerLink(drawer, alternativeCount: alternatives.count)
                }

                if !overflowDrawers.isEmpty || session.hasChangesFromRaw {
                    Menu {
                        ForEach(overflowDrawers, id: \.self) { drawer in
                            Button {
                                onToggleDrawer(drawer)
                            } label: {
                                Label(drawerLabel(drawer, alternativeCount: alternatives.count), systemImage: drawerIcon(drawer))
                            }
                        }
                        if session.hasChangesFromRaw {
                            if !overflowDrawers.isEmpty { Divider() }
                            Button(action: onRestoreRaw) {
                                Label("恢复原文", systemImage: "arrow.uturn.backward")
                            }
                        }
                        Divider()
                        Text("\(session.asrEngineLabel) · \(latencyText)")
                    } label: {
                        Image(systemName: "ellipsis")
                            .font(.system(size: 12, weight: .semibold))
                            .foregroundStyle(QingYuTheme.inkSecondary)
                            .frame(width: 24, height: 22)
                            .contentShape(Rectangle())
                    }
                    .menuStyle(.borderlessButton)
                    .menuIndicator(.hidden)
                    .fixedSize()
                    .help("更多选项（其他候选、联想、恢复原文）")
                    .accessibilityLabel("更多选项")
                }

                Spacer(minLength: 8)

                Button(action: onCopy) {
                    Image(systemName: "doc.on.doc")
                        .font(.system(size: 12, weight: .medium))
                        .foregroundStyle(QingYuTheme.inkSecondary)
                        .frame(width: 26, height: 26)
                        .contentShape(Rectangle())
                }
                .buttonStyle(.plain)
                .help("复制当前文本")
                .accessibilityLabel("复制当前文本")

                Button(action: onCancel) {
                    Text("取消")
                        .font(.system(size: 12.5, weight: .medium))
                        .foregroundStyle(QingYuTheme.inkSecondary)
                        .padding(.horizontal, 8)
                        .padding(.vertical, 5)
                        .contentShape(Rectangle())
                }
                .buttonStyle(.plain)
                .help("取消（Esc）")
                .accessibilityLabel("取消并关闭浮窗")

                Button(action: onCommit) {
                    HStack(spacing: 5) {
                        Text("上屏")
                            .font(.system(size: 12.5, weight: .semibold))
                        Text("⌘↵")
                            .font(.system(size: 10.5, weight: .medium, design: .rounded))
                            .opacity(0.76)
                    }
                    .foregroundStyle(QingYuTheme.accentButtonFg)
                    .padding(.horizontal, 12)
                    .padding(.vertical, 5.5)
                    .background(RoundedRectangle(cornerRadius: 8, style: .continuous).fill(QingYuTheme.accentButtonBg))
                }
                .buttonStyle(.plain)
                .help("上屏到「\(session.activeAppName)」（⌘↵）")
                .accessibilityLabel("确认上屏到\(session.activeAppName)")
            }
            .padding(.horizontal, 12)
            .padding(.vertical, 8)
        }
        .background(QingYuTheme.hudBackground)
        .clipShape(RoundedRectangle(cornerRadius: 16, style: .continuous))
        .overlay(
            RoundedRectangle(cornerRadius: 16, style: .continuous)
                .strokeBorder(
                    colorScheme == .dark ? Color.white.opacity(0.11) : Color.black.opacity(0.08),
                    lineWidth: 0.8
                )
        )
        .shadow(color: Color.black.opacity(colorScheme == .dark ? 0.38 : 0.14), radius: 26, y: 12)
        .shadow(color: Color.black.opacity(colorScheme == .dark ? 0.22 : 0.05), radius: 4, y: 1)
    }

    private func drawerLabel(_ drawer: HUDDrawer, alternativeCount: Int) -> String {
        switch drawer {
        case .changes: return appliedCount > 0 ? "改动 \(appliedCount)" : "原文"
        case .suggestions: return "建议 \(suggestedCount)"
        case .alternatives: return "候选 \(alternativeCount)"
        case .associations: return "联想 \(session.associations.count)"
        }
    }

    private func drawerIcon(_ drawer: HUDDrawer) -> String {
        switch drawer {
        case .changes: return "text.badge.checkmark"
        case .suggestions: return "exclamationmark.circle"
        case .alternatives: return "list.bullet.rectangle"
        case .associations: return "sparkles"
        }
    }

    private func footerDrawerLink(_ drawer: HUDDrawer, alternativeCount: Int) -> some View {
        let isOpen = activeDrawer == drawer
        let isSuggestion = drawer == .suggestions
        let fg: Color = {
            if isSuggestion { return QingYuTheme.warning }
            if isOpen { return drawer == .associations ? QingYuTheme.indigo : QingYuTheme.accent }
            return QingYuTheme.inkSecondary
        }()
        let bg: Color = {
            if !isOpen { return Color.clear }
            if isSuggestion { return QingYuTheme.warningSoft }
            return drawer == .associations ? QingYuTheme.indigoSoft : QingYuTheme.accentSoft
        }()
        return Button {
            onToggleDrawer(drawer)
        } label: {
            HStack(spacing: 3.5) {
                if isSuggestion {
                    Image(systemName: "exclamationmark.circle.fill")
                        .font(.system(size: 10.5))
                }
                Text(drawerLabel(drawer, alternativeCount: alternativeCount))
                    .font(.system(size: 12, weight: (isOpen || isSuggestion) ? .semibold : .medium))
            }
            .foregroundStyle(fg)
            .padding(.horizontal, isOpen ? 8 : 6)
            .padding(.vertical, 3.5)
            .background(Capsule().fill(bg))
            .contentShape(Capsule())
        }
        .buttonStyle(.plain)
        .accessibilityLabel("\(isOpen ? "收起" : "展开")\(drawerLabel(drawer, alternativeCount: alternativeCount))")
    }

    @ViewBuilder
    private func drawerContent(_ drawer: HUDDrawer, alternatives: [CandidateItem]) -> some View {
        switch drawer {
        case .changes:
            VStack(alignment: .leading, spacing: 8) {
                HStack {
                    Text("改动对比（删除线为移除，下划线为新增）")
                        .font(.system(size: 11, weight: .semibold))
                        .foregroundStyle(QingYuTheme.inkSecondary)
                    Spacer()
                    if session.hasChangesFromRaw {
                        Button("一键恢复原文", action: onRestoreRaw)
                            .font(.system(size: 11, weight: .semibold))
                            .foregroundStyle(QingYuTheme.accent)
                            .buttonStyle(.plain)
                    }
                }

                InlineDiffView(segments: session.diffSegments)
                    .padding(8)
                    .background(RoundedRectangle(cornerRadius: 8).fill(QingYuTheme.surface))
                    .overlay(RoundedRectangle(cornerRadius: 8).strokeBorder(QingYuTheme.border, lineWidth: 1))

                if !session.appliedEdits.isEmpty {
                    VStack(spacing: 5) {
                        ForEach(session.appliedEdits) { edit in
                            HStack(spacing: 8) {
                                Image(systemName: edit.risk.symbolName)
                                    .font(.system(size: 11))
                                    .foregroundStyle(QingYuTheme.accent)
                                Text(editSummary(edit))
                                    .font(.system(size: 11.5))
                                    .foregroundStyle(QingYuTheme.ink)
                                    .lineLimit(2)
                                    .frame(maxWidth: .infinity, alignment: .leading)
                                Button("撤销") { onToggleEdit(edit.id) }
                                    .font(.system(size: 11, weight: .medium))
                                    .foregroundStyle(QingYuTheme.ink)
                                    .padding(.horizontal, 8)
                                    .padding(.vertical, 3)
                                    .background(RoundedRectangle(cornerRadius: 6).fill(QingYuTheme.surface))
                                    .overlay(RoundedRectangle(cornerRadius: 6).strokeBorder(QingYuTheme.border, lineWidth: 0.7))
                                    .buttonStyle(.plain)
                            }
                        }
                    }
                }

                Text("\(session.asrEngineLabel) · \(latencyText) · \(session.primaryStyle.title)")
                    .font(.system(size: 10.5))
                    .foregroundStyle(QingYuTheme.inkTertiary)
                    .padding(.top, 2)
            }

        case .suggestions:
            VStack(alignment: .leading, spacing: 8) {
                Text("以下改动可能影响原意、人名或数字，默认未静默覆盖：")
                    .font(.system(size: 11, weight: .medium))
                    .foregroundStyle(QingYuTheme.warning)
                ForEach(session.suggestedEdits) { edit in
                    VStack(alignment: .leading, spacing: 6) {
                        HStack(alignment: .top, spacing: 8) {
                            Image(systemName: edit.risk.symbolName)
                                .font(.system(size: 12))
                                .foregroundStyle(QingYuTheme.warning)
                                .padding(.top, 1)
                            VStack(alignment: .leading, spacing: 3) {
                                Text(editSummary(edit))
                                    .font(.system(size: 12, weight: .medium))
                                    .foregroundStyle(QingYuTheme.ink)
                                    .fixedSize(horizontal: false, vertical: true)
                                if let note = edit.protectionNote {
                                    Text(note)
                                        .font(.system(size: 11))
                                        .foregroundStyle(QingYuTheme.inkTertiary)
                                }
                            }
                            Spacer()
                            HStack(spacing: 6) {
                                if edit.learnablePair {
                                    Button("记住词条") {
                                        onLearnPair(edit.original, edit.replacement)
                                    }
                                    .font(.system(size: 11, weight: .medium))
                                    .foregroundStyle(QingYuTheme.inkSecondary)
                                    .padding(.horizontal, 7)
                                    .padding(.vertical, 3.5)
                                    .background(RoundedRectangle(cornerRadius: 6).fill(QingYuTheme.surface))
                                    .overlay(RoundedRectangle(cornerRadius: 6).strokeBorder(QingYuTheme.border, lineWidth: 1))
                                    .buttonStyle(.plain)
                                }
                                Button("应用") { onToggleEdit(edit.id) }
                                    .font(.system(size: 11, weight: .semibold))
                                    .foregroundStyle(QingYuTheme.warning)
                                    .padding(.horizontal, 9)
                                    .padding(.vertical, 3.5)
                                    .background(RoundedRectangle(cornerRadius: 6).fill(QingYuTheme.warningSoft))
                                    .overlay(RoundedRectangle(cornerRadius: 6).strokeBorder(QingYuTheme.warningBorder, lineWidth: 1))
                                    .buttonStyle(.plain)
                            }
                        }
                    }
                    .padding(8)
                    .background(RoundedRectangle(cornerRadius: 8).fill(QingYuTheme.surface))
                    .overlay(RoundedRectangle(cornerRadius: 8).strokeBorder(QingYuTheme.border, lineWidth: 1))
                }
            }

        case .alternatives:
            VStack(alignment: .leading, spacing: 6) {
                ForEach(alternatives) { item in
                    HStack(alignment: .top, spacing: 8) {
                        VStack(alignment: .leading, spacing: 3) {
                            HStack(spacing: 6) {
                                Text(item.style.title)
                                    .font(.system(size: 11, weight: .semibold))
                                    .foregroundStyle(item.isHighRisk ? QingYuTheme.warning : QingYuTheme.accent)
                                if let note = item.note {
                                    Text(note)
                                        .font(.system(size: 11))
                                        .foregroundStyle(QingYuTheme.inkTertiary)
                                }
                            }
                            Text(item.text)
                                .font(.system(size: 12.5))
                                .foregroundStyle(QingYuTheme.ink)
                                .lineLimit(2)
                                .lineSpacing(3)
                        }
                        Spacer()
                        Button("采用") { onUseAlternative(item) }
                            .font(.system(size: 11, weight: .semibold))
                            .foregroundStyle(QingYuTheme.accent)
                            .padding(.horizontal, 9)
                            .padding(.vertical, 4)
                            .background(RoundedRectangle(cornerRadius: 6).fill(QingYuTheme.accentSoft))
                            .buttonStyle(.plain)
                    }
                    .padding(8)
                    .background(RoundedRectangle(cornerRadius: 8).fill(QingYuTheme.surface))
                    .overlay(RoundedRectangle(cornerRadius: 8).strokeBorder(QingYuTheme.border, lineWidth: 1))
                }
            }

        case .associations:
            FlowLayout(spacing: 6, lineSpacing: 6) {
                ForEach(session.associations) { item in
                    Button {
                        onApplyAssociation(item)
                    } label: {
                        HStack(spacing: 4) {
                            Text(item.displayText)
                                .font(.system(size: 12))
                                .foregroundStyle(QingYuTheme.ink)
                                .lineLimit(1)
                            Text(item.source.label)
                                .font(.system(size: 10.5, weight: .medium))
                                .foregroundStyle(QingYuTheme.indigo)
                        }
                        .padding(.horizontal, 9)
                        .padding(.vertical, 4.5)
                        .background(RoundedRectangle(cornerRadius: 8).fill(QingYuTheme.indigoSoft))
                        .overlay(RoundedRectangle(cornerRadius: 8).strokeBorder(QingYuTheme.indigoBorder.opacity(0.6), lineWidth: 1))
                    }
                    .buttonStyle(.plain)
                }
            }
        }
    }

    private func editSummary(_ edit: TextEditItem) -> String {
        switch edit.kind {
        case .punctuationAndSpacing, .enumeration, .tonePolish:
            return "\(edit.kind.label)：\(edit.reason)"
        case .fillerRemoval:
            return edit.reason
        case .aliasCorrection, .homophone, .spokenNumber:
            return "\(edit.original) → \(edit.replacement)（\(edit.kind.label)）"
        case .selfCorrection, .llmRewrite:
            let shortOrig = edit.original.count > 26 ? String(edit.original.prefix(26)) + "…" : edit.original
            let shortRep = edit.replacement.count > 26 ? String(edit.replacement.prefix(26)) + "…" : edit.replacement
            return "\(edit.reason)：\(shortOrig) → \(shortRep)"
        }
    }
}

// MARK: - 4. Focus Mismatch Guard Card

struct FocusMismatchCard: View {
    let prompt: FocusMismatchPrompt
    let onReturnToExpected: () -> Void
    let onInsertIntoActual: () -> Void
    let onCopyOnly: () -> Void

    var body: some View {
        VStack(alignment: .leading, spacing: 10) {
            HStack(spacing: 8) {
                Image(systemName: "exclamationmark.triangle.fill")
                    .font(.system(size: 15))
                    .foregroundStyle(QingYuTheme.warning)
                Text("焦点已切换，已暂停自动上屏")
                    .font(.system(size: 13.5, weight: .semibold))
                    .foregroundStyle(QingYuTheme.ink)
                Spacer()
                PillTag(text: "防误插入", foreground: QingYuTheme.warning, background: QingYuTheme.warningSoft, icon: "shield.lefthalf.filled")
            }

            Text("录音开始时你在「\(prompt.expected.appName)」，当前前台是「\(prompt.actual.appName)」。请选择上屏目标，或只复制文本。")
                .font(.system(size: 12))
                .foregroundStyle(QingYuTheme.inkSecondary)
                .lineSpacing(3.5)

            Text(prompt.text)
                .font(.system(size: 12.5))
                .foregroundStyle(QingYuTheme.ink)
                .lineLimit(2)
                .padding(8)
                .frame(maxWidth: .infinity, alignment: .leading)
                .background(RoundedRectangle(cornerRadius: 8).fill(QingYuTheme.surfaceSubtle))

            HStack(spacing: 8) {
                Button("仅复制到剪贴板", action: onCopyOnly)
                    .font(.system(size: 12, weight: .medium))
                    .foregroundStyle(QingYuTheme.inkSecondary)
                    .padding(.horizontal, 10)
                    .padding(.vertical, 6)
                    .background(RoundedRectangle(cornerRadius: 8).fill(QingYuTheme.surfaceSubtle))
                    .buttonStyle(.plain)

                Spacer()

                Button("插入「\(prompt.actual.appName)」", action: onInsertIntoActual)
                    .font(.system(size: 12, weight: .medium))
                    .foregroundStyle(QingYuTheme.ink)
                    .padding(.horizontal, 10)
                    .padding(.vertical, 6)
                    .background(RoundedRectangle(cornerRadius: 8).fill(QingYuTheme.surface))
                    .overlay(RoundedRectangle(cornerRadius: 8).strokeBorder(QingYuTheme.borderStrong, lineWidth: 1))
                    .buttonStyle(.plain)

                Button("切回「\(prompt.expected.appName)」上屏", action: onReturnToExpected)
                    .font(.system(size: 12, weight: .semibold))
                    .foregroundStyle(QingYuTheme.accentButtonFg)
                    .padding(.horizontal, 12)
                    .padding(.vertical, 6)
                    .background(RoundedRectangle(cornerRadius: 8).fill(QingYuTheme.accentButtonBg))
                    .buttonStyle(.plain)
            }
        }
        .padding(14)
        .background(QingYuTheme.hudBackground)
        .clipShape(RoundedRectangle(cornerRadius: QingYuTheme.panelRadius, style: .continuous))
        .overlay(
            RoundedRectangle(cornerRadius: QingYuTheme.panelRadius, style: .continuous)
                .strokeBorder(QingYuTheme.warningBorder, lineWidth: 1.2)
        )
        .shadow(color: Color.black.opacity(0.20), radius: 20, y: 8)
    }
}

// MARK: - 5. Committed Toast Capsule

struct CommittedToastCapsule: View {
    let toast: CommittedToast
    let onUndo: () -> Void
    let onRevertRaw: () -> Void
    let onClose: () -> Void

    var body: some View {
        HStack(spacing: 10) {
            PillTag(
                text: toast.outcomeTitle,
                foreground: QingYuTheme.success,
                background: QingYuTheme.successSoft,
                icon: "checkmark.circle.fill"
            )

            VStack(alignment: .leading, spacing: 1) {
                Text(toast.outcomeNote)
                    .font(.system(size: 12, weight: .medium))
                    .foregroundStyle(QingYuTheme.ink)
                Text(toast.text)
                    .font(.system(size: 11))
                    .foregroundStyle(QingYuTheme.inkTertiary)
                    .lineLimit(1)
                    .frame(maxWidth: 200, alignment: .leading)
            }

            if !toast.isClipboardFallback {
                Button("撤销", action: onUndo)
                    .font(.system(size: 11.5, weight: .medium))
                    .foregroundStyle(QingYuTheme.ink)
                    .padding(.horizontal, 9)
                    .padding(.vertical, 4)
                    .background(Capsule().fill(QingYuTheme.surfaceSubtle))
                    .buttonStyle(.plain)
            }

            if toast.text != toast.rawText {
                Button(toast.isClipboardFallback ? "复制原文" : "切回原文", action: onRevertRaw)
                    .font(.system(size: 11.5, weight: .semibold))
                    .foregroundStyle(QingYuTheme.accent)
                    .padding(.horizontal, 9)
                    .padding(.vertical, 4)
                    .background(Capsule().fill(QingYuTheme.accentSoft))
                    .buttonStyle(.plain)
            }

            Button("关闭", action: onClose)
                .font(.system(size: 11))
                .foregroundStyle(QingYuTheme.inkTertiary)
                .buttonStyle(.plain)
        }
        .padding(.horizontal, 14)
        .padding(.vertical, 9)
        .background(Capsule().fill(QingYuTheme.hudBackground))
        .overlay(Capsule().strokeBorder(QingYuTheme.successBorder, lineWidth: 1))
        .shadow(color: Color.black.opacity(0.16), radius: 16, y: 6)
    }
}

// MARK: - 6. Actionable Error Recovery Card

struct ErrorRecoveryCard: View {
    let info: HUDErrorInfo
    let onRetryAudio: () -> Void
    let onRetryRecording: () -> Void
    let onOpenMicSettings: () -> Void
    let onOpenAccessibilitySettings: () -> Void
    let onRecheckEngine: () -> Void
    let onCopyPreserved: () -> Void
    let onClose: () -> Void

    var body: some View {
        VStack(alignment: .leading, spacing: 10) {
            HStack(spacing: 8) {
                PillTag(
                    text: "操作未完成",
                    foreground: QingYuTheme.danger,
                    background: QingYuTheme.dangerSoft,
                    icon: "exclamationmark.triangle.fill"
                )
                Text(info.title)
                    .font(.system(size: 13, weight: .semibold))
                    .foregroundStyle(QingYuTheme.ink)
                Spacer()
                EngineLocationBadge(location: info.location, compact: true)
            }

            Text(info.message)
                .font(.system(size: 12))
                .foregroundStyle(QingYuTheme.inkSecondary)
                .lineSpacing(3.5)
                .fixedSize(horizontal: false, vertical: true)

            HStack(spacing: 8) {
                Spacer()
                if info.canRecheckEngine {
                    secondaryButton("检测服务", action: onRecheckEngine)
                }
                if info.canOpenMicSettings {
                    primaryButton("打开麦克风设置", action: onOpenMicSettings)
                }
                if info.canOpenAccessibilitySettings {
                    primaryButton("打开辅助功能设置", action: onOpenAccessibilitySettings)
                }
                if info.preservedText != nil {
                    secondaryButton("再次复制", action: onCopyPreserved)
                }
                if info.canRetryAudio {
                    primaryButton("重试识别", action: onRetryAudio)
                }
                if info.canRetryRecording {
                    primaryButton("重新录音", action: onRetryRecording)
                }
                secondaryButton("关闭", action: onClose)
            }
        }
        .padding(14)
        .background(QingYuTheme.hudBackground)
        .clipShape(RoundedRectangle(cornerRadius: QingYuTheme.panelRadius, style: .continuous))
        .overlay(
            RoundedRectangle(cornerRadius: QingYuTheme.panelRadius, style: .continuous)
                .strokeBorder(QingYuTheme.dangerBorder, lineWidth: 1.2)
        )
        .shadow(color: Color.black.opacity(0.18), radius: 18, y: 8)
    }

    private func primaryButton(_ title: String, action: @escaping () -> Void) -> some View {
        Button(title, action: action)
            .font(.system(size: 12, weight: .semibold))
            .foregroundStyle(QingYuTheme.accentButtonFg)
            .padding(.horizontal, 12)
            .padding(.vertical, 5.5)
            .background(RoundedRectangle(cornerRadius: 8).fill(QingYuTheme.accentButtonBg))
            .buttonStyle(.plain)
    }

    private func secondaryButton(_ title: String, action: @escaping () -> Void) -> some View {
        Button(title, action: action)
            .font(.system(size: 12, weight: .medium))
            .foregroundStyle(QingYuTheme.ink)
            .padding(.horizontal, 10)
            .padding(.vertical, 5.5)
            .background(RoundedRectangle(cornerRadius: 8).fill(QingYuTheme.surfaceSubtle))
            .overlay(RoundedRectangle(cornerRadius: 8).strokeBorder(QingYuTheme.border, lineWidth: 1))
            .buttonStyle(.plain)
    }
}
