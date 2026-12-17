import SwiftUI
import AppKit
import QingYuCore

@main
struct QingYuAppMain: App {
    @StateObject private var viewModel = AppViewModel()

    init() {
        let args = CommandLine.arguments
        if let idx = args.firstIndex(of: "--render-icon"), idx + 1 < args.count {
            let outDir = args[idx + 1]
            let ok = MainActor.assumeIsolated { () -> Bool in
                let app = NSApplication.shared
                app.setActivationPolicy(.prohibited)
                return PreviewSnapshotRenderer.renderIconSet(to: outDir)
            }
            Foundation.exit(ok ? 0 : 1)
        }
        if let idx = args.firstIndex(of: "--render-previews"), idx + 1 < args.count {
            let outDir = args[idx + 1]
            let ok = MainActor.assumeIsolated { () -> Bool in
                let app = NSApplication.shared
                app.setActivationPolicy(.prohibited)
                return PreviewSnapshotRenderer.render(to: outDir)
            }
            Foundation.exit(ok ? 0 : 1)
        }
    }

    var body: some Scene {
        Window("清语输入法", id: "main") {
            MainWindowView(viewModel: viewModel)
        }
        .defaultSize(width: 1180, height: 780)
        .windowResizability(.contentMinSize)

        MenuBarExtra {
            MenuBarContentView(viewModel: viewModel)
        } label: {
            Image(systemName: viewModel.recorder.isRecording ? "waveform.circle.fill" : "bird.fill")
        }
        .menuBarExtraStyle(.window)
    }
}

private struct MenuBarContentView: View {
    @ObservedObject var viewModel: AppViewModel
    @Environment(\.openWindow) private var openWindow

    var body: some View {
        VStack(alignment: .leading, spacing: 10) {
            HStack(spacing: 8) {
                QingYuLogoMark(size: 24)
                VStack(alignment: .leading, spacing: 1) {
                    Text("清语输入法")
                        .font(.system(size: 13.5, weight: .semibold))
                    Text(viewModel.engineHealth.isHealthy
                         ? "[\(viewModel.engineHealth.location.label)] \(viewModel.settings.asrMode.shortTitle) · \(viewModel.engineHealth.title)"
                         : "\(viewModel.settings.asrMode.shortTitle) · \(viewModel.engineHealth.title)")
                        .font(.system(size: 11))
                        .foregroundStyle(QingYuTheme.inkSecondary)
                        .lineLimit(1)
                }
                Spacer()
                KeycapBadge(text: viewModel.settings.hotkeyPreset.title)
            }

            Divider()

            Button {
                viewModel.toggleRecording(inSandbox: false)
            } label: {
                HStack {
                    Image(systemName: viewModel.recorder.isRecording ? "stop.circle.fill" : "mic.fill")
                        .foregroundStyle(viewModel.recorder.isRecording ? QingYuTheme.danger : QingYuTheme.accent)
                    Text(viewModel.recorder.isRecording ? "停止录音并识别" : "开始语音输入")
                    Spacer()
                }
            }
            .buttonStyle(.plain)
            .padding(.vertical, 4)

            Toggle("说完直接出字（免确认）", isOn: Binding(
                get: { viewModel.settings.commitStyle == .directWithUndo },
                set: { viewModel.settings.commitStyle = $0 ? .directWithUndo : .candidateBar; viewModel.persistSettings() }
            ))
            .font(.system(size: 12))
            .toggleStyle(.switch)
            .controlSize(.mini)

            if viewModel.hotkeyRegistrationFailed {
                Label("快捷键冲突，请打开主窗口更换", systemImage: "exclamationmark.triangle.fill")
                    .font(.system(size: 11))
                    .foregroundStyle(QingYuTheme.warning)
            }

            Button {
                viewModel.showFloatingPanel(!viewModel.isFloatingPanelVisible)
            } label: {
                HStack {
                    Image(systemName: "rectangle.on.rectangle")
                    Text(viewModel.isFloatingPanelVisible ? "隐藏悬浮候选窗" : "显示悬浮候选窗")
                    Spacer()
                }
            }
            .buttonStyle(.plain)
            .padding(.vertical, 4)

            if !viewModel.history.isEmpty {
                Divider()
                Text("最近上屏")
                    .font(.system(size: 11, weight: .semibold))
                    .foregroundStyle(QingYuTheme.inkTertiary)
                ForEach(viewModel.history.prefix(3)) { rec in
                    Button {
                        viewModel.copyText(rec.finalText)
                    } label: {
                        Text(rec.finalText)
                            .font(.system(size: 12))
                            .lineLimit(1)
                            .frame(maxWidth: .infinity, alignment: .leading)
                    }
                    .buttonStyle(.plain)
                }
            }

            Divider()

            HStack {
                Button("打开主窗口") {
                    openWindow(id: "main")
                    NSApp.activate(ignoringOtherApps: true)
                }
                .buttonStyle(.borderedProminent)
                .controlSize(.small)
                Spacer()
                Button("退出") {
                    NSApp.terminate(nil)
                }
                .buttonStyle(.bordered)
                .controlSize(.small)
            }
        }
        .padding(14)
        .frame(width: 280)
        .onAppear { viewModel.refreshPermissions() }
    }
}

@MainActor
private enum PreviewSnapshotRenderer {
    static func render(to directory: String) -> Bool {
        let dirURL = URL(fileURLWithPath: directory, isDirectory: true)
        try? FileManager.default.createDirectory(at: dirURL, withIntermediateDirectories: true)

        let tempData = FileManager.default.temporaryDirectory
            .appendingPathComponent("qingyu-preview-\(UUID().uuidString)", isDirectory: true)
        defer { try? FileManager.default.removeItem(at: tempData) }

        QingYuTheme.currentPalette = .monoWarmGray
        let store = LexiconStore(dataDirectory: tempData)

        // Single, internally consistent mixed sample produced by the real ChineseFormatter
        let raw = "嗯，那个，我们今天把 Mac 上的 Typeless 替代原型跑通。不对，是先用 Quin三 A S R 测一下延迟，然后再接 A P I 做口语润色，顺便支持一下 Git Hub。"
        let out = ChineseFormatter.format(rawText: raw, scene: .general, settings: store.settings, entries: store.entries)
        let assoc = ChineseFormatter.predictAssociations(for: out.primaryText, rules: store.associations, entries: store.entries, history: [], limit: 4)
        let session = CandidateSession(
            rawText: raw,
            editedText: out.primaryText,
            primaryStyle: out.primaryStyle,
            asrLatencyMs: 637,
            polishLatencyMs: 4,
            scene: .general,
            activeAppName: "微信",
            activeBundleID: "com.tencent.xinWeChat",
            target: FocusTarget(pid: 100, bundleID: "com.tencent.xinWeChat", appName: "微信"),
            isPrivateApp: false,
            candidates: out.candidates,
            edits: out.edits,
            diffSegments: out.diffSegments,
            appliedReplacements: out.appliedReplacements,
            corrections: out.corrections,
            associations: assoc,
            asrEngineLabel: "本机 Qwen3-ASR 0.6B",
            engineLocation: .local
        )

        // Consistent homophone + enumeration sample for drawer comparison
        let rawEnum = "第一，按住快捷键就能开始说话。第二，日常沟通还需要一层清亮的上下文润色。第三，本地完成识别更安心。"
        let outEnum = ChineseFormatter.format(rawText: rawEnum, scene: .notes, settings: store.settings, entries: store.entries)
        let enumSession = CandidateSession(
            rawText: rawEnum,
            editedText: outEnum.primaryText,
            primaryStyle: outEnum.primaryStyle,
            asrLatencyMs: 1120,
            polishLatencyMs: 3,
            scene: .notes,
            activeAppName: "备忘录",
            candidates: outEnum.candidates,
            edits: outEnum.edits,
            diffSegments: outEnum.diffSegments,
            appliedReplacements: outEnum.appliedReplacements,
            corrections: outEnum.corrections,
            associations: [],
            asrEngineLabel: "本机 Qwen3-ASR 0.6B",
            engineLocation: .local
        )

        let hudLight = makeHUDShowcase(session: session, enumSession: enumSession, dark: false)
        let hudDark = makeHUDShowcase(session: session, enumSession: enumSession, dark: true)

        let vmSandbox = AppViewModel(dataDirectory: tempData, enableSystemHooks: false)
        vmSandbox.engineHealth = EngineHealth(isHealthy: true, location: .local, title: "本机已就绪", detail: "Qwen3-ASR-0.6B · 127.0.0.1:8412", latencyMs: 2)
        vmSandbox.sandboxText = "明天下午三点半开产品评审会。"
        vmSandbox.updateSandboxLiveAssociations()
        vmSandbox.hudMode = .candidates(session)

        let sandboxView = MainWindowView(viewModel: vmSandbox)
            .frame(width: 1180, height: 800)

        let vmLex = AppViewModel(dataDirectory: tempData, enableSystemHooks: false)
        vmLex.engineHealth = vmSandbox.engineHealth
        vmLex.selectedSection = .lexicon
        vmLex.lexiconUndoStack.append(LexiconUndoItem(label: "新增「清语测试」", previousEntries: vmLex.entries))
        let lexView = MainWindowView(viewModel: vmLex)
            .frame(width: 1180, height: 740)

        let r1 = saveOffscreenWindow(hudLight, size: NSSize(width: 1140, height: 980), dark: false, to: dirURL.appendingPathComponent("v03-hud-light.png"))
        let r2 = saveOffscreenWindow(hudDark, size: NSSize(width: 1140, height: 980), dark: true, to: dirURL.appendingPathComponent("v03-hud-dark.png"))
        let r3 = saveOffscreenWindow(sandboxView, size: NSSize(width: 1180, height: 800), dark: false, to: dirURL.appendingPathComponent("v03-sandbox-light.png"))
        let r4 = saveOffscreenWindow(lexView, size: NSSize(width: 1180, height: 740), dark: false, to: dirURL.appendingPathComponent("v03-lexicon-light.png"))

        // Multi-provider EnginesView (empty key field, zero secrets, Aliyun Qwen selected)
        let vmEngines = AppViewModel(dataDirectory: tempData, enableSystemHooks: false)
        vmEngines.settings.asrMode = .aliyunQwen
        vmEngines.store.settings = vmEngines.settings
        vmEngines.engineHealth = EngineHealth(isHealthy: false, location: .cloud, title: "外发已锁定", detail: "请开启「允许向阿里千问上传音频」")
        vmEngines.selectedSection = .engines
        let enginesView = MainWindowView(viewModel: vmEngines)
            .frame(width: 1180, height: 800)
        let r5 = saveOffscreenWindow(enginesView, size: NSSize(width: 1180, height: 800), dark: false, to: dirURL.appendingPathComponent("v03-engines-light.png"))

        // 3-step beginner-friendly OnboardingView framed on warm-stone surface
        let vmOnboard = AppViewModel(dataDirectory: tempData, enableSystemHooks: false)
        // The public onboarding images should not reflect the host's actual permission state.
        vmOnboard.micPermission = .notDetermined
        vmOnboard.accessibilityTrusted = false
        vmOnboard.settings.asrMode = .aliyunQwen
        vmOnboard.store.settings = vmOnboard.settings
        let onboardView = ZStack {
            Color(red: 0.91, green: 0.89, blue: 0.87)
            OnboardingView(viewModel: vmOnboard, initialStep: 0)
                .clipShape(RoundedRectangle(cornerRadius: 16, style: .continuous))
                .overlay(RoundedRectangle(cornerRadius: 16, style: .continuous).strokeBorder(Color.black.opacity(0.08), lineWidth: 1))
                .shadow(color: Color.black.opacity(0.14), radius: 22, y: 10)
        }
        .frame(width: 780, height: 630)
        let r6 = saveOffscreenWindow(onboardView, size: NSSize(width: 780, height: 630), dark: false, to: dirURL.appendingPathComponent("v03-onboarding-light.png"))

        let onboardStep2 = ZStack {
            Color(red: 0.91, green: 0.89, blue: 0.87)
            OnboardingView(viewModel: vmOnboard, initialStep: 1)
                .clipShape(RoundedRectangle(cornerRadius: 16, style: .continuous))
                .overlay(RoundedRectangle(cornerRadius: 16, style: .continuous).strokeBorder(Color.black.opacity(0.08), lineWidth: 1))
                .shadow(color: Color.black.opacity(0.14), radius: 22, y: 10)
        }
        .frame(width: 780, height: 630)
        let step2OK = saveOffscreenWindow(onboardStep2, size: NSSize(width: 780, height: 630), dark: false, to: dirURL.appendingPathComponent("v03-onboarding-step2.png"))

        // Standalone transparent HUD card & recording capsule for README hero banner compositing
        let heroHUD = CompactCandidateHUD(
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
        .frame(width: 472)
        .fixedSize()
        .padding(44)
        .frame(width: 580, height: 360, alignment: .center)
        let r7 = saveOffscreenWindow(heroHUD, size: NSSize(width: 580, height: 360), dark: true, transparent: true, to: dirURL.appendingPathComponent("v03-hero-hud-dark.png"))
        let r8 = saveOffscreenWindow(heroHUD, size: NSSize(width: 580, height: 360), dark: false, transparent: true, to: dirURL.appendingPathComponent("v03-hero-hud-light.png"))

        let heroCapsule = RecordingCapsuleView(
            appName: "微信",
            scene: .chat,
            location: .local,
            elapsed: 2.8,
            levels: [0.18, 0.34, 0.56, 0.82, 0.64, 0.92, 0.88, 0.58, 0.42, 0.78, 0.90, 0.60, 0.36, 0.52, 0.74, 0.50, 0.28, 0.22],
            onStop: {},
            onCancel: {}
        )
        .fixedSize()
        .padding(44)
        .frame(width: 660, height: 156, alignment: .center)
        let r9 = saveOffscreenWindow(heroCapsule, size: NSSize(width: 660, height: 156), dark: false, transparent: true, to: dirURL.appendingPathComponent("v03-hero-capsule-light.png"))

        return r1 && r2 && r3 && r4 && r5 && r6 && step2OK && r7 && r8 && r9
    }

    private static func makeHUDShowcase(session: CandidateSession, enumSession: CandidateSession, dark: Bool) -> some View {
        let bg = dark ? Color(red: 0.04, green: 0.04, blue: 0.04) : Color(red: 0.91, green: 0.89, blue: 0.87)
        return VStack(alignment: .leading, spacing: 18) {
            HStack(alignment: .top, spacing: 24) {
                VStack(alignment: .leading, spacing: 14) {
                    sectionTag("默认态（收起抽屉 · 单个可编辑结果）")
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
                    .frame(width: 472)

                    sectionTag("按需展开「建议」抽屉（高风险改口 / 同音默认不静默覆盖）")
                    CompactCandidateHUD(
                        session: session,
                        activeDrawer: .suggestions,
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
                    .frame(width: 472)
                }

                VStack(alignment: .leading, spacing: 14) {
                    sectionTag("按需展开「改动」抽屉（原文差异对比 + 逐项撤销 + 一键恢复）")
                    CompactCandidateHUD(
                        session: enumSession,
                        activeDrawer: .changes,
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
                    .frame(width: 472)

                    sectionTag("全状态胶囊（录音 / 识别中 / 完成 / 焦点切换 / 失败恢复）")
                    RecordingCapsuleView(
                        appName: "微信",
                        scene: .chat,
                        location: .local,
                        elapsed: 3.4,
                        levels: [0.16, 0.28, 0.48, 0.72, 0.56, 0.88, 0.94, 0.64, 0.38, 0.74, 0.86, 0.52, 0.34, 0.50, 0.78, 0.60, 0.28, 0.22, 0.46, 0.68, 0.52, 0.30, 0.18, 0.14],
                        onStop: {},
                        onCancel: {}
                    )
                    HStack(spacing: 10) {
                        TranscribingCapsuleView(engineLabel: "Qwen3-ASR 0.6B", location: .local, onCancel: {})
                    }
                    CommittedToastCapsule(
                        toast: CommittedToast(
                            text: "明天下午三点半开产品评审会",
                            rawText: "明天下午三点半开产品评审会。",
                            insertedIntoSandbox: false,
                            outcomeTitle: "已发送",
                            outcomeNote: "已向微信发送粘贴",
                            isClipboardFallback: false,
                            previousSandboxText: nil,
                            location: .local
                        ),
                        onUndo: {},
                        onRevertRaw: {},
                        onClose: {}
                    )
                    FocusMismatchCard(
                        prompt: FocusMismatchPrompt(
                            text: session.editedText,
                            rawText: session.rawText,
                            style: session.primaryStyle,
                            session: session,
                            expected: FocusTarget(pid: 100, bundleID: "com.tencent.xinWeChat", appName: "微信"),
                            actual: FocusTarget(pid: 200, bundleID: "com.todesktop.cursor", appName: "Cursor")
                        ),
                        onReturnToExpected: {},
                        onInsertIntoActual: {},
                        onCopyOnly: {}
                    )
                    .frame(width: 472)

                    ErrorRecoveryCard(
                        info: HUDErrorInfo(
                            kind: .engineUnavailable,
                            title: "识别服务不可用",
                            message: "无法连接 127.0.0.1:8412。你的录音已暂存，服务恢复后可直接重试。",
                            location: .local,
                            canRetryAudio: true,
                            canRetryRecording: false,
                            canOpenMicSettings: false,
                            canOpenAccessibilitySettings: false,
                            canRecheckEngine: true,
                            preservedText: nil
                        ),
                        onRetryAudio: {},
                        onRetryRecording: {},
                        onOpenMicSettings: {},
                        onOpenAccessibilitySettings: {},
                        onRecheckEngine: {},
                        onCopyPreserved: {},
                        onClose: {}
                    )
                    .frame(width: 472)
                }
            }
        }
        .padding(26)
        .frame(width: 1140, height: 980, alignment: .topLeading)
        .background(bg)
    }

    private static func sectionTag(_ text: String) -> some View {
        Text(text)
            .font(.system(size: 11.5, weight: .semibold))
            .foregroundStyle(QingYuTheme.inkSecondary)
    }

    static func renderIconSet(to directory: String) -> Bool {
        let dirURL = URL(fileURLWithPath: directory, isDirectory: true)
        try? FileManager.default.createDirectory(at: dirURL, withIntermediateDirectories: true)
        let sizes: [(Int, String)] = [
            (16, "icon_16x16.png"), (32, "icon_16x16@2x.png"),
            (32, "icon_32x32.png"), (64, "icon_32x32@2x.png"),
            (128, "icon_128x128.png"), (256, "icon_128x128@2x.png"),
            (256, "icon_256x256.png"), (512, "icon_256x256@2x.png"),
            (512, "icon_512x512.png"), (1024, "icon_512x512@2x.png")
        ]
        for (px, name) in sizes {
            let s = CGFloat(px)
            let pad = s * 0.08
            let view = QingYuLogoMark(size: s - pad * 2)
                .padding(pad)
                .frame(width: s, height: s)
            let renderer = ImageRenderer(content: view)
            renderer.scale = 1
            guard let img = renderer.nsImage,
                  let tiff = img.tiffRepresentation,
                  let rep = NSBitmapImageRep(data: tiff),
                  let png = rep.representation(using: .png, properties: [:]) else {
                return false
            }
            if (try? png.write(to: dirURL.appendingPathComponent(name), options: .atomic)) == nil {
                return false
            }
        }
        return true
    }

    private static func saveOffscreenWindow<V: View>(_ view: V, size: NSSize, dark: Bool, transparent: Bool = false, to url: URL) -> Bool {
        let appearance = NSAppearance(named: dark ? .darkAqua : .aqua)
        let hosting = NSHostingView(rootView: view.environment(\.colorScheme, dark ? .dark : .light))
        hosting.frame = NSRect(origin: .zero, size: size)
        hosting.appearance = appearance

        let win = NSWindow(
            contentRect: NSRect(x: -10000, y: -10000, width: size.width, height: size.height),
            styleMask: [.borderless],
            backing: .buffered,
            defer: false
        )
        win.appearance = appearance
        if transparent {
            win.isOpaque = false
            win.backgroundColor = .clear
            hosting.wantsLayer = true
            hosting.layer?.backgroundColor = NSColor.clear.cgColor
        }
        win.contentView = hosting
        hosting.layoutSubtreeIfNeeded()
        RunLoop.main.run(until: Date().addingTimeInterval(0.08))
        hosting.layoutSubtreeIfNeeded()

        guard let rep = NSBitmapImageRep(
            bitmapDataPlanes: nil,
            pixelsWide: Int(size.width * 2),
            pixelsHigh: Int(size.height * 2),
            bitsPerSample: 8,
            samplesPerPixel: 4,
            hasAlpha: true,
            isPlanar: false,
            colorSpaceName: .deviceRGB,
            bytesPerRow: 0,
            bitsPerPixel: 0
        ) else {
            return false
        }
        rep.size = size
        hosting.cacheDisplay(in: hosting.bounds, to: rep)
        guard let png = rep.representation(using: .png, properties: [:]) else {
            return false
        }
        return (try? png.write(to: url, options: .atomic)) != nil
    }
}
