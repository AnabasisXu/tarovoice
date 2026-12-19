import SwiftUI
import AppKit
import QingYuCore

@main
struct QingYuAppMain: App {
    @StateObject private var viewModel = AppViewModel()
    @AppStorage("automaticallyCheckForUpdates") private var automaticUpdates = true

    init() {
        let args = CommandLine.arguments
        #if !MAC_APP_STORE
        if args.dropFirst().first == "--local-asr-agent" { LocalASRService.runAgent() }
        if args.dropFirst().first == "--local-asr-status" {
            let status = LocalASRService.status()
            print("QingYu local agent: \(status)")
            exit(status == .unavailable ? 1 : 0)
        }
        #endif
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
            let previewLanguage = args.firstIndex(of: "--language").flatMap { index in
                args.indices.contains(index + 1) ? InterfaceLanguage(rawValue: args[index + 1]) : nil
            }
            (previewLanguage ?? .chinese).activate()
            let outDir = args[idx + 1]
            let ok = MainActor.assumeIsolated { () -> Bool in
                let app = NSApplication.shared
                app.setActivationPolicy(.prohibited)
                return PreviewSnapshotRenderer.render(to: outDir)
            }
            Foundation.exit(ok ? 0 : 1)
        }
        InterfaceLanguage.saved().activate()
    }

    var body: some Scene {
        Window(uiText("清语输入法"), id: "main") {
            MainWindowView(viewModel: viewModel)
                .modifier(UpdatePrompt(viewModel: viewModel))
                .environment(\.locale, viewModel.interfaceLanguage.locale)
        }
        .defaultSize(width: 1220, height: 808)
        .windowResizability(.contentMinSize)
        .commands {
            CommandGroup(after: .appInfo) {
                Button(AppViewModel.updatesViaStore ? uiText("在 App Store 检查更新…") : uiText("检查更新…")) {
                    if !AppViewModel.updatesViaStore { viewModel.reopenMainWindow?() }
                    Task { await viewModel.checkForUpdates(manual: true) }
                }
                .disabled(viewModel.checkingForUpdates)
                if !AppViewModel.updatesViaStore {
                    Toggle(uiText("自动检查 GitHub 新版本"), isOn: $automaticUpdates)
                }
            }
        }

        MenuBarExtra {
            QuickPanel(viewModel: viewModel)
                .environment(\.locale, viewModel.interfaceLanguage.locale)
        } label: {
            Image(systemName: viewModel.recorder.isRecording ? "waveform.circle.fill" : "bird.fill")
        }
        .menuBarExtraStyle(.window)
    }
}

/// Reports itself as key so that switches and buttons draw in their active colours off screen.
private final class PreviewWindow: NSWindow {
    override var isKeyWindow: Bool { true }
    override var isMainWindow: Bool { true }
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

        // Synthetic text for the screenshots only. Always show the real formatter's output.
        let raw = uiText("嗯，产品评审会定在明天上午。不对，是明天下午三点半。我会提前把 A P I 文档发到群里。")
        let out = ChineseFormatter.format(rawText: raw, scene: .general, settings: store.settings, entries: store.entries)
        let assoc = ChineseFormatter.predictAssociations(for: out.primaryText, rules: store.associations, entries: store.entries, history: [], limit: 4)
        let session = CandidateSession(
            rawText: raw,
            editedText: out.primaryText,
            primaryStyle: out.primaryStyle,
            asrLatencyMs: 637,
            polishLatencyMs: 4,
            scene: .general,
            activeAppName: uiText("微信"),
            activeBundleID: "com.tencent.xinWeChat",
            target: FocusTarget(pid: 100, bundleID: "com.tencent.xinWeChat", appName: uiText("微信")),
            isPrivateApp: false,
            candidates: out.candidates,
            edits: out.edits,
            diffSegments: out.diffSegments,
            appliedReplacements: out.appliedReplacements,
            corrections: out.corrections,
            associations: assoc,
            asrEngineLabel: uiText("本机 Qwen3-ASR 0.6B"),
            engineLocation: .local
        )

        // Consistent homophone + enumeration sample for drawer comparison
        let rawEnum = uiText("第一，按住快捷键就能开始说话。第二，日常沟通还需要一层清亮的上下文润色。第三，本地完成识别更安心。")
        let outEnum = ChineseFormatter.format(rawText: rawEnum, scene: .notes, settings: store.settings, entries: store.entries)
        let enumSession = CandidateSession(
            rawText: rawEnum,
            editedText: outEnum.primaryText,
            primaryStyle: outEnum.primaryStyle,
            asrLatencyMs: 1120,
            polishLatencyMs: 3,
            scene: .notes,
            activeAppName: uiText("备忘录"),
            candidates: outEnum.candidates,
            edits: outEnum.edits,
            diffSegments: outEnum.diffSegments,
            appliedReplacements: outEnum.appliedReplacements,
            corrections: outEnum.corrections,
            associations: [],
            asrEngineLabel: uiText("本机 Qwen3-ASR 0.6B"),
            engineLocation: .local
        )

        let hudLight = makeHUDShowcase(session: session, enumSession: enumSession, dark: false)
        let hudDark = makeHUDShowcase(session: session, enumSession: enumSession, dark: true)

        let vmSandbox = AppViewModel(dataDirectory: tempData, enableSystemHooks: false)
        vmSandbox.engineHealth = EngineHealth(isHealthy: true, location: .local, title: uiText("本机已就绪"), detail: "Qwen3-ASR-0.6B · 127.0.0.1:8412", latencyMs: 2)
        vmSandbox.sandboxRawInput = raw
        vmSandbox.sandboxText = out.primaryText
        vmSandbox.updateSandboxLiveAssociations()
        vmSandbox.hudMode = .candidates(session)

        let sandboxView = MainWindowView(viewModel: vmSandbox)
            .frame(width: 1180, height: 800)

        let vmLex = AppViewModel(dataDirectory: tempData.appendingPathComponent("dictionary"), enableSystemHooks: false)
        if InterfaceLanguage.active.resolved() != .chinese {
            // Keep the dictionary screenshot independent of the default Chinese vocabulary.
            vmLex.entries = vmLex.entries.filter { entry in
                entry.category == .tech && ([entry.term, entry.note] + entry.aliases)
                    .allSatisfy { $0.allSatisfy(\.isASCII) }
            }
            vmLex.store.replaceEntries(vmLex.entries)
        }
        vmLex.engineHealth = vmSandbox.engineHealth
        vmLex.selectedSection = .lexicon
        vmLex.lexiconUndoStack.append(LexiconUndoItem(label: uiText("新增「清语测试」"), previousEntries: vmLex.entries))
        let lexView = MainWindowView(viewModel: vmLex)
            .frame(width: 1180, height: 740)

        let r1 = saveOffscreenWindow(hudLight, size: NSSize(width: 1190, height: 1140), dark: false, to: dirURL.appendingPathComponent("v03-hud-light.png"))
        let r2 = saveOffscreenWindow(hudDark, size: NSSize(width: 1190, height: 1140), dark: true, to: dirURL.appendingPathComponent("v03-hud-dark.png"))
        let r3 = saveOffscreenWindow(sandboxView, size: NSSize(width: 1180, height: 800), dark: false, to: dirURL.appendingPathComponent("v03-sandbox-light.png"))
        vmSandbox.activeDrawer = .changes
        let editView = FloatingHUDView(viewModel: vmSandbox)
            .frame(width: 620, height: 480).background(QingYuTheme.sidebar)
        guard saveOffscreenWindow(editView, size: NSSize(width: 620, height: 480), dark: false,
                                  to: dirURL.appendingPathComponent("edit.png")) else { return false }
        vmSandbox.activeDrawer = nil
        let r4 = saveOffscreenWindow(lexView, size: NSSize(width: 1180, height: 740), dark: false, to: dirURL.appendingPathComponent("v03-lexicon-light.png"))

        // Multi-provider EnginesView (empty key field, zero secrets, Aliyun Qwen selected)
        let vmEngines = AppViewModel(dataDirectory: tempData, enableSystemHooks: false)
        vmEngines.settings.asrMode = .aliyunQwen
        vmEngines.store.settings = vmEngines.settings
        vmEngines.engineHealth = EngineHealth(isHealthy: false, location: .cloud, title: uiText("外发已锁定"), detail: uiText("请开启「允许向阿里千问上传音频」"))
        vmEngines.selectedSection = .engines
        let enginesView = MainWindowView(viewModel: vmEngines)
            .frame(width: 1180, height: 800)
        let r5 = saveOffscreenWindow(enginesView, size: NSSize(width: 1180, height: 800), dark: false, to: dirURL.appendingPathComponent("v03-engines-light.png"))

        // Settings pages that open in more than one state, with an in-memory demo key.
        let demoSecrets = InMemorySecretStore()
        try? demoSecrets.saveLLM("demo", presetID: "googleGemini", storage: .keychain)
        func settingsShot(_ name: String, section: NavSection, dark: Bool = false, height: CGFloat = 808,
                          _ setup: (AppViewModel) -> Void = { _ in }) -> Bool {
            let vm = AppViewModel(dataDirectory: tempData.appendingPathComponent(name), enableSystemHooks: false,
                                  secretStore: demoSecrets)
            vm.settings.asrMode = .localQwenHTTP
            vm.settings.rewritePresetID = "googleGemini"
            vm.engineHealth = vmSandbox.engineHealth
            vm.micPermission = .authorized
            vm.accessibilityTrusted = true
            vm.refreshAllLLMSecretPresence()
            vm.selectedSection = section
            setup(vm)
            return saveOffscreenWindow(MainWindowView(viewModel: vm).frame(width: 1220, height: height),
                                       size: NSSize(width: 1220, height: height), dark: dark,
                                       to: dirURL.appendingPathComponent(name + ".png"))
        }
        func showPolish(_ vm: AppViewModel) {
            vm.settings.aiPolishEnabled = true
            vm.enginesUI.page = .polish
        }
        guard settingsShot("engines-browse", section: .engines, { $0.enginesUI.viewedASR = .aliyunQwen }),
              settingsShot("engines-polish", section: .engines, showPolish),
              settingsShot("engines-polish-dark", section: .engines, dark: true, showPolish),
              settingsShot("engines-polish-model", section: .engines, {
                  showPolish($0)
                  $0.enginesUI.modelPickerOpen = true
                  $0.enginesUI.viewedPresetID = "deepseek"
              }),
              settingsShot("engines-polish-more", section: .engines, height: 900, {
                  showPolish($0)
                  $0.settings.rewriteToneStyle = .warm
                  $0.enginesUI.moreOpen = true
              }),
              settingsShot("modes", section: .modes),
              settingsShot("modes-dark", section: .modes, dark: true),
              settingsShot("modes-chat", section: .modes, height: 880, {
                  $0.settings.defaultScene = .chat
                  $0.settings.punctuationStyle = .spaced
                  $0.settings.autoApplyHighRiskEdits = true
              }),
              settingsShot("permissions", section: .permissions, height: 1000) else { return false }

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
        .frame(width: 944, height: 722)
        let r6 = saveOffscreenWindow(onboardView, size: NSSize(width: 944, height: 722), dark: false, to: dirURL.appendingPathComponent("v03-onboarding-light.png"))

        let onboardStep2 = ZStack {
            Color(red: 0.91, green: 0.89, blue: 0.87)
            OnboardingView(viewModel: vmOnboard, initialStep: 1)
                .clipShape(RoundedRectangle(cornerRadius: 16, style: .continuous))
                .overlay(RoundedRectangle(cornerRadius: 16, style: .continuous).strokeBorder(Color.black.opacity(0.08), lineWidth: 1))
                .shadow(color: Color.black.opacity(0.14), radius: 22, y: 10)
        }
        .frame(width: 944, height: 722)
        let step2OK = saveOffscreenWindow(onboardStep2, size: NSSize(width: 944, height: 722), dark: false, to: dirURL.appendingPathComponent("v03-onboarding-step2.png"))

        vmOnboard.settings.asrMode = .localQwenHTTP
        vmOnboard.store.settings = vmOnboard.settings
        vmOnboard.engineHealth = EngineHealth(isHealthy: false, title: uiText("服务未启动"), detail: uiText("请启动本机服务"), localState: .offline)
        func localWelcome(_ name: String, dark: Bool = false) -> Bool {
            let sheet = OnboardingView(viewModel: vmOnboard, initialStep: 0)
                .clipShape(RoundedRectangle(cornerRadius: 20, style: .continuous))
                .shadow(color: .black.opacity(0.16), radius: 20, y: 6)
                .frame(width: 944, height: 722)
                .background(dark ? Color.black : QingYuTheme.sidebar)
            return saveOffscreenWindow(sheet, size: NSSize(width: 944, height: 722), dark: dark,
                                       to: dirURL.appendingPathComponent(name + ".png"))
        }
        guard localWelcome("welcome-local") else { return false }
        QingYuTheme.largeText = true
        guard localWelcome("welcome-large", dark: true) else { return false }
        QingYuTheme.largeText = false
        vmOnboard.installation = LocalASRInstallation(python: tempData, model: tempData)
        guard localWelcome("welcome-installed") else { return false }
        vmOnboard.engineHealth = EngineHealth(isHealthy: false, title: uiText("端口冲突"),
            detail: uiText("8412 已被其他服务占用或接口不兼容，请检查本机服务地址。"), localState: .conflict)
        guard localWelcome("welcome-conflict") else { return false }
        vmOnboard.localAgent = .enabled
        vmOnboard.engineHealth = EngineHealth(isHealthy: true, title: uiText("清语常驻中"),
            detail: "Qwen3-ASR-0.6B · 127.0.0.1:18412", localState: .resident)
        guard localWelcome("welcome-resident") else { return false }
        vmOnboard.localAgent = .off
        vmOnboard.engineHealth = vmSandbox.engineHealth
        guard localWelcome("welcome-ready") else { return false }
        vmOnboard.engineHealth = EngineHealth(isHealthy: true, title: uiText("共用 TaroBird"),
            detail: "TaroBird · Qwen3-ASR · 127.0.0.1:8412", localState: .shared)
        guard localWelcome("welcome-tarobird") else { return false }
        vmOnboard.selectedSection = .engines
        let sharedView = MainWindowView(viewModel: vmOnboard).frame(width: 1220, height: 808)
        guard saveOffscreenWindow(sharedView, size: NSSize(width: 1220, height: 808), dark: false,
                                  to: dirURL.appendingPathComponent("engines-tarobird.png")) else { return false }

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
        .frame(width: QingYuTheme.hudWidth)
        .fixedSize()
        .padding(44)
        .frame(width: 630, height: 400, alignment: .center)
        let r7 = saveOffscreenWindow(heroHUD, size: NSSize(width: 630, height: 400), dark: true, transparent: true, to: dirURL.appendingPathComponent("v03-hero-hud-dark.png"))
        let r8 = saveOffscreenWindow(heroHUD, size: NSSize(width: 630, height: 400), dark: false, transparent: true, to: dirURL.appendingPathComponent("v03-hero-hud-light.png"))

        let heroCapsule = RecordingCapsuleView(
            appName: uiText("微信"),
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

        // Render only synthetic, in-memory examples, with no system hooks.
        let vmPanel = AppViewModel(dataDirectory: tempData, enableSystemHooks: false)
        vmPanel.engineHealth = vmSandbox.engineHealth
        vmPanel.history = [uiText("明天下午三点半开产品评审会。"), uiText("记得带上相机和备用电池。"), uiText("周末一起去海边看日出吧。")].map {
            HistoryRecord(activeAppName: uiText("备忘录"), scene: .notes, rawText: $0, finalText: $0,
                          selectedStyle: session.primaryStyle, asrEngineLabel: uiText("本机千问"), asrLatencyMs: 637)
        }
        vmPanel.setLauncher(.compact)
        let banner = ReadmeBanner(viewModel: vmPanel)
        guard saveOffscreenWindow(banner, size: ReadmeBanner.size, dark: false,
                                  to: dirURL.appendingPathComponent("hero-banner.png")) else { return false }
        func panels(_ dark: Bool) -> Bool {
            // Check the same desktop root while it changes state, without ordering a panel on screen.
            let host = NSHostingView(rootView: FloatingHUDView(viewModel: vmPanel, isDesktop: true))
            func measure(_ state: LauncherState) -> NSSize {
                vmPanel.setLauncher(state)
                RunLoop.main.run(until: Date().addingTimeInterval(0.04))
                host.layoutSubtreeIfNeeded()
                return host.fittingSize
            }
            let compact = measure(.compact)
            let expanded = measure(.expanded)
            let collapsed = measure(.compact)
            guard compact.width > 130, compact.height >= 54, compact == collapsed,
                  expanded.width >= 358, expanded.width <= 660,
                  expanded.height > 300, expanded.height <= 600 else {
                print("浮标尺寸异常", compact, expanded, collapsed)
                return false
            }
            let panelView = HStack(spacing: 52) {
                VStack(spacing: 24) {
                    FloatingLauncher(viewModel: vmPanel)
                    QuickPanel(viewModel: vmPanel, floating: true)
                }
                QuickPanel(viewModel: vmPanel)
                    .background(RoundedRectangle(cornerRadius: 20).fill(QingYuTheme.hudBackground)
                        .shadow(color: .black.opacity(0.12), radius: 12, y: 5))
            }
            .frame(width: 960, height: 660)
            .background(QingYuTheme.sidebar)
            return saveOffscreenWindow(panelView, size: NSSize(width: 960, height: 660), dark: dark,
                to: dirURL.appendingPathComponent(dark ? "panels-dark.png" : "panels-light.png"))
        }
        guard panels(false) else { return false }
        for vm in [vmSandbox, vmLex, vmEngines] {
            let shot = MainWindowView(viewModel: vm).frame(width: 1280, height: 800)
            guard saveOffscreenWindow(shot, size: NSSize(width: 1280, height: 800), dark: false,
                  to: dirURL.appendingPathComponent("store-draft-\(vm.selectedSection.rawValue).png")) else { return false }
        }
        QingYuTheme.largeText = true
        defer { QingYuTheme.largeText = false }
        for vm in [vmSandbox, vmLex, vmEngines, vmPanel] { vm.settings.prefersLargeText = true }
        guard panels(true) else { return false }
        vmPanel.selectedSection = .history
        for vm in [vmSandbox, vmLex, vmEngines, vmPanel] {
            let shot = MainWindowView(viewModel: vm).frame(width: 1040, height: 650)
            guard saveOffscreenWindow(shot, size: NSSize(width: 1040, height: 650), dark: vm === vmSandbox,
                  to: dirURL.appendingPathComponent("large-\(vm.selectedSection.rawValue).png")) else { return false }
        }
        for section in [NavSection.associations, .modes, .theme, .permissions] {
            vmPanel.selectedSection = section
            let shot = MainWindowView(viewModel: vmPanel).frame(width: 1040, height: 640)
            guard saveOffscreenWindow(shot, size: NSSize(width: 1040, height: 640), dark: false,
                  to: dirURL.appendingPathComponent("large-\(section.rawValue).png")) else { return false }
        }
        let largeHUD = FloatingHUDView(viewModel: vmSandbox)
            .frame(width: 690, height: 422).background(QingYuTheme.sidebar)
        guard saveOffscreenWindow(largeHUD, size: NSSize(width: 690, height: 422), dark: false,
              to: dirURL.appendingPathComponent("large-hud.png")) else { return false }

        vmSandbox.activeDrawer = .changes
        let drawer = FloatingHUDView(viewModel: vmSandbox)
            .frame(width: 690, height: 550).background(QingYuTheme.sidebar)
        guard saveOffscreenWindow(drawer, size: NSSize(width: 690, height: 550), dark: true,
              to: dirURL.appendingPathComponent("large-drawer.png")) else { return false }
        return r1 && r2 && r3 && r4 && r5 && r6 && step2OK && r7 && r8 && r9
    }

    private static func makeHUDShowcase(session: CandidateSession, enumSession: CandidateSession, dark: Bool) -> some View {
        let bg = dark ? Color(red: 0.04, green: 0.04, blue: 0.04) : Color(red: 0.91, green: 0.89, blue: 0.87)
        return VStack(alignment: .leading, spacing: 18) {
            HStack(alignment: .top, spacing: 24) {
                VStack(alignment: .leading, spacing: 14) {
                    sectionTag(uiText("默认态（收起抽屉 · 单个可编辑结果）"))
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

                    sectionTag(session.suggestedEdits.isEmpty ? uiText("查看其他候选")
                        : uiText("按需展开「建议」抽屉（高风险改口 / 同音默认不静默覆盖）"))
                    CompactCandidateHUD(
                        session: session,
                        activeDrawer: session.suggestedEdits.isEmpty ? .alternatives : .suggestions,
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

                VStack(alignment: .leading, spacing: 14) {
                    sectionTag(uiText("按需展开「改动」抽屉（原文差异对比 + 逐项撤销 + 一键恢复）"))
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
                    .frame(width: QingYuTheme.hudWidth)

                    sectionTag(uiText("全状态胶囊（录音 / 识别中 / 完成 / 焦点切换 / 失败恢复）"))
                    RecordingCapsuleView(
                        appName: uiText("微信"),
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
                            text: uiText("明天下午三点半开产品评审会。"),
                            rawText: uiText("明天下午三点半开产品评审会。"),
                            insertedIntoSandbox: false,
                            outcomeTitle: uiText("已发送"),
                            outcomeNote: uiText("已向微信发送粘贴"),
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
                            expected: FocusTarget(pid: 100, bundleID: "com.tencent.xinWeChat", appName: uiText("微信")),
                            actual: FocusTarget(pid: 200, bundleID: "com.todesktop.cursor", appName: "Cursor")
                        ),
                        onReturnToExpected: {},
                        onInsertIntoActual: {},
                        onCopyOnly: {}
                    )
                    .frame(width: QingYuTheme.hudWidth)

                    ErrorRecoveryCard(
                        info: HUDErrorInfo(
                            kind: .engineUnavailable,
                            title: uiText("识别服务不可用"),
                            message: uiText("无法连接 127.0.0.1:8412。你的录音已暂存，服务恢复后可直接重试。"),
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
                    .frame(width: QingYuTheme.hudWidth)
                }
            }
        }
        .padding(26)
        .frame(width: 1190, height: 1140, alignment: .topLeading)
        .background(bg)
    }

    private static func sectionTag(_ text: String) -> some View {
        Text(text)
            .font(.qingYu(.note, weight: .semibold))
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
        let hosting = NSHostingView(rootView: view.environment(\.colorScheme, dark ? .dark : .light)
            .environment(\.locale, InterfaceLanguage.active.locale)
            .environment(\.controlActiveState, .key))
        hosting.frame = NSRect(origin: .zero, size: size)
        hosting.appearance = appearance

        let win = PreviewWindow(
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
