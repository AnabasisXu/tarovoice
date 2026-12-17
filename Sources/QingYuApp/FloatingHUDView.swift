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
                .frame(width: 492)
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

// MARK: - 1. Recording Capsule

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
        return String(format: "%02d:%02d.%d", mins, secs, tenths)
    }

    var body: some View {
        let displayLevels = Array(levels.suffix(14))
        HStack(spacing: 7) {
            QingYuLogoMark(size: 22, isRecording: true)

            PillTag(
                text: "录音中",
                foreground: QingYuTheme.danger,
                background: QingYuTheme.dangerSoft,
                borderColor: QingYuTheme.dangerBorder,
                icon: "record.circle"
            )

            HStack(alignment: .center, spacing: 2) {
                ForEach(Array(displayLevels.enumerated()), id: \.offset) { _, level in
                    Capsule()
                        .fill(QingYuTheme.birdFlame)
                        .frame(width: 2.5, height: max(4, level * 20))
                }
            }
            .frame(height: 22)
            .accessibilityHidden(true)

            Text(formattedElapsed)
                .font(.system(size: 12, weight: .semibold, design: .rounded))
                .monospacedDigit()
                .foregroundStyle(QingYuTheme.ink)
                .fixedSize()

            EngineLocationBadge(location: location, compact: true)

            PillTag(
                text: "\(appName) · \(scene.shortTitle)",
                foreground: QingYuTheme.inkSecondary,
                background: QingYuTheme.surfaceSubtle,
                icon: scene.symbolName
            )

            Button(action: onCancel) {
                Text("取消")
                    .font(.system(size: 12, weight: .medium))
                    .foregroundStyle(QingYuTheme.inkSecondary)
                    .padding(.horizontal, 9)
                    .padding(.vertical, 5)
                    .background(Capsule().fill(QingYuTheme.surfaceSubtle))
                    .fixedSize()
            }
            .buttonStyle(.plain)
            .accessibilityLabel("取消录音")

            Button(action: onStop) {
                Text("完成")
                    .font(.system(size: 12, weight: .semibold))
                    .foregroundStyle(QingYuTheme.accentButtonFg)
                    .padding(.horizontal, 11)
                    .padding(.vertical, 5)
                    .background(Capsule().fill(QingYuTheme.accentButtonBg))
                    .fixedSize()
            }
            .buttonStyle(.plain)
            .accessibilityLabel("停止录音并开始识别")
        }
        .padding(.horizontal, 12)
        .padding(.vertical, 8)
        .background(Capsule().fill(QingYuTheme.hudBackground))
        .overlay(Capsule().strokeBorder(QingYuTheme.accentBorder, lineWidth: 1.2))
        .shadow(color: Color.black.opacity(0.18), radius: 16, y: 6)
    }
}

// MARK: - 2. Transcribing Capsule

struct TranscribingCapsuleView: View {
    let engineLabel: String
    let location: EngineLocation
    let onCancel: () -> Void

    var body: some View {
        HStack(spacing: 10) {
            QingYuLogoMark(size: 20)
            ProgressView()
                .controlSize(.small)
            Text("识别中…")
                .font(.system(size: 12.5, weight: .semibold))
                .foregroundStyle(QingYuTheme.ink)
            EngineLocationBadge(location: location, compact: true)
            Text(engineLabel)
                .font(.system(size: 11.5))
                .foregroundStyle(QingYuTheme.inkTertiary)
            Button(action: onCancel) {
                Text("取消")
                    .font(.system(size: 11.5, weight: .medium))
                    .foregroundStyle(QingYuTheme.inkSecondary)
                    .padding(.horizontal, 9)
                    .padding(.vertical, 4)
                    .background(Capsule().fill(QingYuTheme.surfaceSubtle))
            }
            .buttonStyle(.plain)
            .accessibilityLabel("取消当前识别")
        }
        .padding(.horizontal, 14)
        .padding(.vertical, 10)
        .background(Capsule().fill(QingYuTheme.hudBackground))
        .overlay(Capsule().strokeBorder(QingYuTheme.borderStrong, lineWidth: 1))
        .shadow(color: Color.black.opacity(0.16), radius: 14, y: 6)
    }
}

// MARK: - 3. Compact Default Candidate HUD (Editable primary + On-demand drawers)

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

    private var appliedCount: Int { session.appliedEdits.count }
    private var suggestedCount: Int { session.suggestedEdits.count }
    private var alternatives: [CandidateItem] { session.alternativeCandidates }

    var body: some View {
        VStack(alignment: .leading, spacing: 10) {
            // Compact status header (icon + text, never color-only)
            HStack(spacing: 8) {
                QingYuLogoMark(size: 22)

                Menu {
                    ForEach(SceneMode.concreteCases) { mode in
                        Button {
                            onSwitchScene(mode)
                        } label: {
                            Label(mode.title, systemImage: mode == session.scene ? "checkmark" : mode.symbolName)
                        }
                    }
                } label: {
                    HStack(spacing: 4) {
                        Image(systemName: session.scene.symbolName)
                            .font(.system(size: 11, weight: .medium))
                        Text(session.scene.shortTitle)
                            .font(.system(size: 12, weight: .semibold))
                        Image(systemName: "chevron.down")
                            .font(.system(size: 9, weight: .semibold))
                    }
                    .foregroundStyle(QingYuTheme.ink)
                    .padding(.horizontal, 8)
                    .padding(.vertical, 3.5)
                    .background(RoundedRectangle(cornerRadius: 7, style: .continuous).fill(QingYuTheme.surfaceSubtle))
                    .overlay(RoundedRectangle(cornerRadius: 7, style: .continuous).strokeBorder(QingYuTheme.border, lineWidth: 1))
                }
                .menuStyle(.borderlessButton)
                .fixedSize()
                .accessibilityLabel("当前场景：\(session.scene.title)，点击切换")

                PillTag(
                    text: "待确认",
                    foreground: QingYuTheme.accent,
                    background: QingYuTheme.accentSoft,
                    icon: "checkmark.circle"
                )

                EngineLocationBadge(location: session.engineLocation, compact: true)

                if session.isPrivateApp {
                    PillTag(
                        text: "隐私保护",
                        foreground: QingYuTheme.warning,
                        background: QingYuTheme.warningSoft,
                        icon: "lock.shield"
                    )
                }

                Spacer(minLength: 4)

                Text(session.asrLatencyMs > 0 ? "\(session.asrLatencyMs) ms" : "\(session.polishLatencyMs) ms")
                    .font(.system(size: 11, weight: .medium))
                    .monospacedDigit()
                    .foregroundStyle(QingYuTheme.inkTertiary)
            }

            // Primary editable result box
            VStack(alignment: .leading, spacing: 6) {
                TextField(
                    "识别结果（可直接编辑）",
                    text: Binding(
                        get: { session.editedText },
                        set: { onEditText($0) }
                    ),
                    axis: .vertical
                )
                .textFieldStyle(.plain)
                .font(.system(size: 14, weight: .regular))
                .foregroundStyle(QingYuTheme.ink)
                .lineSpacing(4)
                .lineLimit(1...(activeDrawer == nil ? 8 : 5))
                .fixedSize(horizontal: false, vertical: true)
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

                HStack(spacing: 8) {
                    Text(session.hasManualEdits ? "已手动编辑" : session.primaryStyle.title)
                        .font(.system(size: 11, weight: .medium))
                        .foregroundStyle(QingYuTheme.accent)
                    Text("·")
                        .foregroundStyle(QingYuTheme.inkTertiary)
                    Text("目标：\(session.activeAppName)")
                        .font(.system(size: 11))
                        .foregroundStyle(QingYuTheme.inkTertiary)
                    Spacer()
                    if session.hasChangesFromRaw {
                        Button(action: onRestoreRaw) {
                            Label("恢复原文", systemImage: "arrow.uturn.backward")
                                .font(.system(size: 11, weight: .medium))
                                .foregroundStyle(QingYuTheme.inkSecondary)
                        }
                        .buttonStyle(.plain)
                        .help("放弃全部改动，恢复为原始听写文本")
                    }
                }
            }
            .padding(.horizontal, 12)
            .padding(.vertical, 10)
            .background(
                RoundedRectangle(cornerRadius: 10, style: .continuous)
                    .fill(QingYuTheme.surfaceSubtle.opacity(0.65))
            )
            .overlay(
                RoundedRectangle(cornerRadius: 10, style: .continuous)
                    .strokeBorder(QingYuTheme.accentBorder, lineWidth: 1.2)
            )

            // Compact on-demand drawer strip (ALL collapsed by default)
            if hasAnyDrawer {
                FlowLayout(spacing: 6, lineSpacing: 6) {
                    if appliedCount > 0 || session.hasChangesFromRaw {
                        drawerToggleButton(
                            drawer: .changes,
                            title: appliedCount > 0 ? "改动 (\(appliedCount))" : "查看原文",
                            icon: "text.badge.checkmark",
                            accent: QingYuTheme.accent,
                            softBg: QingYuTheme.accentSoft
                        )
                    }
                    if suggestedCount > 0 {
                        drawerToggleButton(
                            drawer: .suggestions,
                            title: "建议 (\(suggestedCount))",
                            icon: "exclamationmark.shield",
                            accent: QingYuTheme.warning,
                            softBg: QingYuTheme.warningSoft
                        )
                    }
                    if !alternatives.isEmpty {
                        drawerToggleButton(
                            drawer: .alternatives,
                            title: "其他候选 (\(alternatives.count))",
                            icon: "list.bullet.rectangle",
                            accent: QingYuTheme.inkSecondary,
                            softBg: QingYuTheme.surfaceSubtle
                        )
                    }
                    if !session.associations.isEmpty {
                        drawerToggleButton(
                            drawer: .associations,
                            title: "联想 (\(session.associations.count))",
                            icon: "sparkles",
                            accent: QingYuTheme.indigo,
                            softBg: QingYuTheme.indigoSoft
                        )
                    }
                }
            }

            // Expanded drawer content (only when user requests)
            if let drawer = activeDrawer {
                ViewThatFits(in: .vertical) {
                    drawerContent(drawer).fixedSize(horizontal: false, vertical: true)
                    ScrollView { drawerContent(drawer) }
                        .frame(height: 164)
                }
                    .frame(maxHeight: 164)
                    .padding(10)
                    .background(
                        RoundedRectangle(cornerRadius: 10, style: .continuous)
                            .fill(QingYuTheme.surfaceSubtle.opacity(0.55))
                    )
                    .overlay(
                        RoundedRectangle(cornerRadius: 10, style: .continuous)
                            .strokeBorder(QingYuTheme.border, lineWidth: 1)
                    )
            }

            // Explicit footer with clear Cancel / Copy / Commit actions
            HStack(spacing: 8) {
                HStack(spacing: 8) {
                    keyHint("⌘↵", "上屏")
                    keyHint("Esc", "取消")
                    keyHint("Tab", "场景")
                }

                Spacer()

                Button(action: onCopy) {
                    Label("复制", systemImage: "doc.on.doc")
                        .font(.system(size: 12, weight: .medium))
                        .foregroundStyle(QingYuTheme.inkSecondary)
                        .padding(.horizontal, 10)
                        .padding(.vertical, 6)
                        .background(RoundedRectangle(cornerRadius: 8, style: .continuous).fill(QingYuTheme.surfaceSubtle))
                }
                .buttonStyle(.plain)
                .accessibilityLabel("复制当前文本")

                Button(action: onCancel) {
                    Text("取消")
                        .font(.system(size: 12.5, weight: .medium))
                        .foregroundStyle(QingYuTheme.ink)
                        .padding(.horizontal, 12)
                        .padding(.vertical, 6)
                        .background(RoundedRectangle(cornerRadius: 8, style: .continuous).fill(QingYuTheme.surface))
                        .overlay(RoundedRectangle(cornerRadius: 8, style: .continuous).strokeBorder(QingYuTheme.borderStrong, lineWidth: 1))
                }
                .buttonStyle(.plain)
                .accessibilityLabel("取消并关闭浮窗")

                Button(action: onCommit) {
                    Label("上屏", systemImage: "return")
                        .font(.system(size: 12.5, weight: .semibold))
                        .foregroundStyle(QingYuTheme.accentButtonFg)
                        .padding(.horizontal, 14)
                        .padding(.vertical, 6)
                        .background(RoundedRectangle(cornerRadius: 8, style: .continuous).fill(QingYuTheme.accentButtonBg))
                }
                .buttonStyle(.plain)
                .accessibilityLabel("确认上屏到\(session.activeAppName)")
            }
        }
        .padding(14)
        .background(QingYuTheme.hudBackground)
        .clipShape(RoundedRectangle(cornerRadius: QingYuTheme.panelRadius, style: .continuous))
        .overlay(
            RoundedRectangle(cornerRadius: QingYuTheme.panelRadius, style: .continuous)
                .strokeBorder(QingYuTheme.borderStrong, lineWidth: 1)
        )
        .shadow(color: Color.black.opacity(0.20), radius: 22, y: 10)
    }

    private var hasAnyDrawer: Bool {
        appliedCount > 0 || suggestedCount > 0 || !alternatives.isEmpty || !session.associations.isEmpty || session.hasChangesFromRaw
    }

    private func drawerToggleButton(
        drawer: HUDDrawer,
        title: String,
        icon: String,
        accent: Color,
        softBg: Color
    ) -> some View {
        let isOpen = activeDrawer == drawer
        return Button {
            onToggleDrawer(drawer)
        } label: {
            HStack(spacing: 5) {
                Image(systemName: icon)
                    .font(.system(size: 11, weight: .medium))
                Text(title)
                    .font(.system(size: 11.5, weight: isOpen ? .semibold : .medium))
                Image(systemName: isOpen ? "chevron.up" : "chevron.down")
                    .font(.system(size: 9, weight: .semibold))
            }
            .foregroundStyle(isOpen ? accent : QingYuTheme.inkSecondary)
            .padding(.horizontal, 9)
            .padding(.vertical, 4.5)
            .background(Capsule().fill(isOpen ? softBg : QingYuTheme.surfaceSubtle.opacity(0.85)))
            .overlay(Capsule().strokeBorder(isOpen ? accent.opacity(0.55) : QingYuTheme.border, lineWidth: 1))
        }
        .buttonStyle(.plain)
        .accessibilityLabel("\(isOpen ? "收起" : "展开")\(title)")
    }

    @ViewBuilder
    private func drawerContent(_ drawer: HUDDrawer) -> some View {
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
                                    .overlay(RoundedRectangle(cornerRadius: 6).strokeBorder(QingYuTheme.border, lineWidth: 1))
                                    .buttonStyle(.plain)
                            }
                        }
                    }
                }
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
                ForEach(alternatives.prefix(3)) { item in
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

    private func keyHint(_ key: String, _ label: String) -> some View {
        HStack(spacing: 3) {
            Text(key)
                .font(.system(size: 10.5, weight: .semibold, design: .rounded))
                .foregroundStyle(QingYuTheme.inkSecondary)
                .padding(.horizontal, 4.5)
                .padding(.vertical, 1.5)
                .background(RoundedRectangle(cornerRadius: 4).fill(QingYuTheme.surfaceSubtle))
                .overlay(RoundedRectangle(cornerRadius: 4).strokeBorder(QingYuTheme.border, lineWidth: 0.8))
            Text(label)
                .font(.system(size: 11))
                .foregroundStyle(QingYuTheme.inkTertiary)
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
