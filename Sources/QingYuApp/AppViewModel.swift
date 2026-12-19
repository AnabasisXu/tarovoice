import Foundation
import SwiftUI
import AppKit
import Combine
import QingYuCore

enum NavSection: String, CaseIterable, Identifiable {
    case sandbox
    case lexicon
    case associations
    case modes
    case engines
    case history
    case permissions

    var id: String { rawValue }

    var title: String {
        switch self {
        case .sandbox: return uiText("试写与浮窗")
        case .lexicon: return uiText("词库管理")
        case .associations: return uiText("联想与短语")
        case .modes: return uiText("场景与排版")
        case .engines: return uiText("识别与润色")
        case .history: return uiText("历史记录")
        case .permissions: return uiText("权限与快捷键")
        }
    }

    var symbolName: String {
        switch self {
        case .sandbox: return "character.bubble"
        case .lexicon: return "books.vertical"
        case .associations: return "sparkles.rectangle.stack"
        case .modes: return "slider.horizontal.3"
        case .engines: return "waveform.badge.magnifyingglass"
        case .history: return "clock.arrow.circlepath"
        case .permissions: return "hand.raised"
        }
    }
}

enum LauncherState { case closed, compact, expanded }

enum HUDDrawer: String, Equatable {
    case changes
    case suggestions
    case alternatives
    case associations
}

struct FocusMismatchPrompt: Equatable {
    let text: String
    let rawText: String
    let style: CandidateStyle
    let session: CandidateSession
    let expected: FocusTarget
    let actual: FocusTarget
}

/// Snapshot the destination before capture (or file selection), including retries.
struct AudioDestination: Equatable {
    let mode: ASREngineMode
    let endpoint: String
    let location: EngineLocation

    init(settings: AppSettings, location: EngineLocation) {
        mode = settings.asrMode
        endpoint = settings.cloudConfig(for: mode).endpoint
        self.location = location
    }

    func permits(_ next: AudioDestination) -> Bool {
        next.location == .local || self == next
    }
}

enum HUDErrorKind: Equatable {
    case noMicrophone
    case engineUnavailable
    case timeout
    case emptyTranscript
    case injectionFailed
    case generic
}

struct HUDErrorInfo: Equatable {
    let kind: HUDErrorKind
    let title: String
    let message: String
    let location: EngineLocation
    let canRetryAudio: Bool
    let canRetryRecording: Bool
    let canOpenMicSettings: Bool
    let canOpenAccessibilitySettings: Bool
    let canRecheckEngine: Bool
    let preservedText: String?
}

struct CommittedToast: Equatable {
    let text: String
    let rawText: String
    let insertedIntoSandbox: Bool
    let outcomeTitle: String
    let outcomeNote: String
    let isClipboardFallback: Bool
    var target: FocusTarget? = nil
    var committedSandboxText: String? = nil
    let previousSandboxText: String?
    let location: EngineLocation
    var polishPending: Bool = false
    var latePolishedText: String? = nil
    var latePolishLabel: String? = nil
}

enum HUDMode: Equatable {
    case hidden
    case recording(appName: String, scene: SceneMode, location: EngineLocation)
    case transcribing(engineLabel: String, location: EngineLocation)
    case candidates(CandidateSession)
    case focusMismatch(FocusMismatchPrompt)
    case committed(CommittedToast)
    case error(HUDErrorInfo)
}

struct LexiconUndoItem: Identifiable {
    let id = UUID()
    let label: String
    let previousEntries: [LexiconEntry]
    var previousAssociations: [AssociationRule]? = nil
}

struct DemoSample: Identifiable {
    let id: String
    let title: String
    let tag: String
    let scene: SceneMode
    let rawText: String
}

@MainActor
final class AppViewModel: ObservableObject {
    @Published private(set) var interfaceLanguage = InterfaceLanguage.active

    func selectLanguage(_ selection: InterfaceLanguage, defaults: UserDefaults = .standard) {
        guard selection != interfaceLanguage else { return }
        let usesDefaultName = sandboxTargetAppName == uiText("沙盒试写区")
        selection.activate()
        interfaceLanguage = selection
        defaults.set(selection.rawValue, forKey: InterfaceLanguage.preference)
        if usesDefaultName { sandboxTargetAppName = uiText("沙盒试写区") }
        statusBanner = nil
        agentMessage = nil
        engineHealth = .unknown
        if systemHooksEnabled {
            Task { await refreshEngineHealth() }
            if isFloatingPanelVisible || launcher != .closed {
                DispatchQueue.main.async { [weak self] in
                    self?.hudController?.resizeAndPosition()
                }
            }
        }
    }

    @Published var selectedSection: NavSection = .sandbox
    @Published var entries: [LexiconEntry] = []
    @Published var associations: [AssociationRule] = []
    @Published var history: [HistoryRecord] = []
    @Published var settings: AppSettings = AppSettings()

    @Published var engineHealth: EngineHealth = .unknown
    @Published var isCheckingHealth = false
    @Published var localAgent: LocalAgentStatus = .off
    @Published var installation = LocalASRInstallation()
    @Published var changingAgent = false
    @Published var agentMessage: String?
    @Published var hudMode: HUDMode = .hidden
    @Published var activeDrawer: HUDDrawer? = nil
    @Published var isFloatingPanelVisible = false
    var reopenMainWindow: (() -> Void)?
    @Published private(set) var launcher: LauncherState = .closed

    // Sandbox playground state (zero system permissions needed)
    @Published var sandboxText: String = ""
    @Published var sandboxRawInput: String = "嗯，那个，我们今天把 Mac 上的 Typeless 替代原型跑通。不对，是先用 Quin三 A S R 测一下延迟，然后再接 A P I 做口语润色，顺便支持一下 Git Hub。"
    @Published var sandboxScene: SceneMode = .general
    @Published var sandboxTargetAppName: String = uiText("沙盒试写区")
    @Published var sandboxLiveAssociations: [AssociationItem] = []

    @Published var statusBanner: String?
    @Published var candidateWarning: String?
    @Published var lexiconUndoStack: [LexiconUndoItem] = []
    @Published var micPermission: MicrophonePermissionState = .notDetermined
    @Published var accessibilityTrusted: Bool = false
    @Published var hotkeyRegistrationFailed = false
    @Published var showOnboarding = false
    @Published var updateNotice: ReleaseNotice?
    @Published var checkingForUpdates = false
    @Published var recorder = AudioRecorder()
    @Published private var secretPresenceCache: [SecretCacheKey: Bool] = [:]
    @Published private var llmSecretPresenceCache: [LLMSecretCacheKey: Bool] = [:]
    @Published var lastPolishStatus: String?
    @Published var lastPolishFailed = false
    @Published var isTestingRewrite = false
    @Published var rewriteTestOutcome: RewriteTestOutcome?
    @Published var isProbingLocalLLM = false
    @Published var localLLMProbeResult: LocalLLMProbeResult?
    @Published var scrollToRewriteTrigger = 0

    let store: LexiconStore
    let pipeline: DictationPipeline
    private let secretStore: SecretStoring
    private let injector = TextInjector()
    private let hotkeyManager = HotkeyManager()
    private var hudController: FloatingHUDController?
    private var localKeyMonitor: Any?
    let systemHooksEnabled: Bool
    private var healthRequestID = UUID()
    private var startTask: Task<Void, Never>?
    private var pasteTask: Task<Void, Never>?
    private var recordingDestination: AudioDestination?
    private var recordingFocus: TextInjector.InputFocus?
    private var recordingCommitStyle: CommitStyle?
    private var sandboxInputAtCapture: String?
    private var transcriptionTask: Task<Void, Never>?
    private var polishTask: Task<Void, Never>?
    private var trackingHUD = false
    private var toastDismissTask: Task<Void, Never>?
    private var bannerDismissTask: Task<Void, Never>?

    private var activeRecordingTargetSandbox = true
    private var capturedTarget: FocusTarget?
    private var preservedAudioURL: URL?
    private var preservedAudioDurationMs: Int = 0
    private var preservedAudioSandbox: Bool = true
    private var cancellables = Set<AnyCancellable>()

    static var demoSamples: [DemoSample] { [
        DemoSample(
            id: "mixed",
            title: uiText("中英混输 + 改口"),
            tag: uiText("高风险不静默"),
            scene: .general,
            rawText: "嗯，那个，我们今天把 Mac 上的 Typeless 替代原型跑通。不对，是先用 Quin三 A S R 测一下延迟，然后再接 A P I 做口语润色，顺便支持一下 Git Hub。"
        ),
        DemoSample(
            id: "homophone",
            title: uiText("分点 + 同音词"),
            tag: uiText("逐项撤销"),
            scene: .notes,
            rawText: "第一，按住快捷键就能开始说话。第二，日常沟通里经常会夹杂很多“嗯啊”之类的口水话，还需要一层清亮的上下文润色。第三，涉及私人备忘录时，完全在本地完成识别更安心。"
        ),
        DemoSample(
            id: "protected",
            title: uiText("人名/数字/否定保护"),
            tag: uiText("安全边界"),
            scene: .general,
            rawText: "明天不要发给李明，等张总确认 3.14 版本和 ¥1200 预算后，再把 https://example.com:8412 贴过去。明天两点开会，不对，是三点。"
        ),
        DemoSample(
            id: "meeting",
            title: uiText("会议短句 + 联想"),
            tag: uiText("聊天模式"),
            scene: .chat,
            rawText: "明天下午三点半开产品评审会。"
        )
    ] }

    init(dataDirectory: URL? = nil, enableSystemHooks: Bool = true, secretStore: SecretStoring? = nil) {
        let store = LexiconStore(dataDirectory: dataDirectory)
        let resolvedSecrets: SecretStoring = secretStore ?? (enableSystemHooks ? KeychainSecretStore() : InMemorySecretStore())
        systemHooksEnabled = enableSystemHooks
        self.store = store
        self.secretStore = resolvedSecrets
        self.pipeline = DictationPipeline(
            store: store,
            secretResolver: { [resolvedSecrets] mode, slot, storage in
                resolvedSecrets.read(mode: mode, slot: slot, storage: storage)
            },
            secretPresenceResolver: { [resolvedSecrets] mode, slot, storage in
                resolvedSecrets.hasSecret(mode: mode, slot: slot, storage: storage)
            },
            llmSecretResolver: { [resolvedSecrets] presetID, storage in
                resolvedSecrets.readLLM(presetID: presetID, storage: storage)
            },
            llmSecretPresenceResolver: { [resolvedSecrets] presetID, storage in
                resolvedSecrets.hasLLMSecret(presetID: presetID, storage: storage)
            }
        )
        syncFromStore()
        refreshPermissions()
        updateSandboxLiveAssociations()

        recorder.objectWillChange
            .sink { [weak self] _ in self?.objectWillChange.send() }
            .store(in: &cancellables)

        if let problem = store.lastPersistenceError { showBanner(problem) }
        if enableSystemHooks {
            syncLocalAgent()
            if !settings.hasCompletedOnboarding {
                showOnboarding = true
            }
            NotificationCenter.default.publisher(for: NSApplication.willTerminateNotification)
                .sink { [weak self] _ in self?.shutDown() }
                .store(in: &cancellables)
            NotificationCenter.default.publisher(for: NSApplication.didBecomeActiveNotification)
                .sink { [weak self] _ in
                    guard let self else { return }
                    self.refreshPermissions()
                    self.syncLocalAgent()
                    if self.settings.asrMode == .localQwenHTTP && !self.isCheckingHealth {
                        Task { await self.refreshEngineHealth() }
                    }
                    if self.hotkeyRegistrationFailed {
                        self.hotkeyRegistrationFailed = !self.hotkeyManager.configure(preset: self.settings.hotkeyPreset)
                    }
                }
                .store(in: &cancellables)
            setupHotkeys()
            setupLocalKeyMonitor()
            Task {
                await refreshEngineHealth()
            }
        }
    }

    func shutDown() {
        reopenMainWindow = nil
        launcher = .closed
        dismissHUD()
        hotkeyManager.unregisterAll()
        bannerDismissTask?.cancel()
        if let localKeyMonitor {
            NSEvent.removeMonitor(localKeyMonitor)
            self.localKeyMonitor = nil
        }
        hudController = nil
    }

    var engineStatusLine: String {
        switch hudMode {
        case .recording(_, _, let location): return location.label + uiText(" · 正在听写")
        case .transcribing(let engine, _): return engine + uiText(" · 正在识别")
        default: return settings.asrMode.shortTitle + " · " + engineHealth.title
        }
    }

    var currentEngineLocation: EngineLocation {
        switch hudMode {
        case .recording(_, _, let location), .transcribing(_, let location): return location
        default: break
        }
        let mode = settings.asrMode
        if mode == .localQwenHTTP { return .local }
        if mode == .openAICompatibleCloud {
            let endpoint = settings.cloudConfig(for: mode).endpoint.trimmingCharacters(in: .whitespacesAndNewlines)
            if mode.acceptsEndpoint(endpoint), let host = URL(string: endpoint)?.host?.lowercased(),
               ["127.0.0.1", "localhost", "::1", "[::1]"].contains(host) { return .local }
        }
        return .cloud
    }

    var latestLexiconUndo: LexiconUndoItem? {
        lexiconUndoStack.last
    }

    // MARK: - Cloud ASR Providers, Secrets & Onboarding

    func cloudConfig(for mode: ASREngineMode) -> CloudASRConfig {
        settings.cloudConfig(for: mode)
    }

    func updateCloudConfig(for mode: ASREngineMode, _ mutate: (inout CloudASRConfig) -> Void) {
        var cfg = settings.cloudConfig(for: mode)
        mutate(&cfg)
        guard !cfg.endpoint.contains(where: { "?#@".contains($0) }) else {
            showBanner(uiText("接口地址不能包含查询参数、账号或密钥，请使用单独的密钥输入框"))
            return
        }
        settings.setCloudConfig(cfg, for: mode)
        persistSettings()
        if mode == settings.asrMode {
            Task { await refreshEngineHealth() }
        }
    }

    func resetCloudConfig(for mode: ASREngineMode) {
        guard mode.isCloud else { return }
        settings.setCloudConfig(mode.defaultConfig, for: mode)
        persistSettings()
        showBanner(uiText("已恢复「\(mode.shortTitle)」默认接口参数"))
        Task { await refreshEngineHealth() }
    }

    func selectASRProvider(_ mode: ASREngineMode) {
        settings.asrMode = mode
        persistSettings()
        if mode.isCloud {
            refreshSecretPresence(for: mode)
        }
        if systemHooksEnabled || mode.isCloud {
            Task { await refreshEngineHealth() }
        }
    }

    func selectQuickEngine(_ mode: ASREngineMode, openSettings: () -> Void) {
        selectASRProvider(mode)
        if mode.isCloud && !isProviderQuickReady(mode) {
            openSettings()
        }
    }

    func setUploadConsent(_ allowed: Bool, for mode: ASREngineMode) {
        guard !allowed || mode.acceptsEndpoint(settings.cloudConfig(for: mode).endpoint) else {
            showBanner(uiText("请先检查接口地址或恢复默认参数"))
            return
        }
        settings.setUploadConsent(allowed, for: mode)
        persistSettings()
        Task { await refreshEngineHealth() }
    }

    func hasConfiguredSecret(for mode: ASREngineMode, slot: SecretSlot = .primary) -> Bool {
        guard mode.isCloud else { return false }
        let cfg = settings.cloudConfig(for: mode)
        guard settings.credentialMatchesEndpoint(for: mode, config: cfg) else { return false }
        switch cfg.credentialMode {
        case .environment:
            let envName = (slot == .primary ? cfg.apiKeyEnvVar : cfg.secondaryKeyEnvVar)
                .trimmingCharacters(in: .whitespacesAndNewlines)
            guard !envName.isEmpty else { return false }
            let val = ProcessInfo.processInfo.environment[envName]?.trimmingCharacters(in: .whitespacesAndNewlines) ?? ""
            return !val.isEmpty
        case .sessionOnly:
            return secretStore.hasSecret(mode: mode, slot: slot, storage: .sessionOnly)
        case .keychain:
            let key = SecretCacheKey(mode: mode, slot: slot, storage: .keychain)
            if let cached = secretPresenceCache[key] { return cached }
            return false
        }
    }

    func uploadRecipient(for mode: ASREngineMode) -> String {
        guard mode == .openAICompatibleCloud || mode == .aliyunQwen else { return mode.shortTitle }
        let endpoint = settings.cloudConfig(for: mode).endpoint.trimmingCharacters(in: .whitespacesAndNewlines)
        guard mode.acceptsEndpoint(endpoint), let host = URL(string: endpoint)?.host else { return uiText("无效接口") }
        return "\(mode.shortTitle) · \(host)"
    }

    func isProviderQuickReady(_ mode: ASREngineMode) -> Bool {
        guard mode.isCloud else { return engineHealth.location == .local && engineHealth.isHealthy }
        let cfg = settings.cloudConfig(for: mode)
        guard mode.acceptsEndpoint(cfg.endpoint) else { return false }
        if mode == .openAICompatibleCloud,
           let url = URL(string: cfg.endpoint.trimmingCharacters(in: .whitespacesAndNewlines)),
           ["127.0.0.1", "localhost", "::1", "[::1]"].contains(url.host?.lowercased() ?? "") {
            return true
        }
        guard settings.isUploadConsented(for: mode) else { return false }
        let hasPrimary = hasConfiguredSecret(for: mode, slot: .primary)
        if mode == .volcengineDoubao && cfg.volcAuthMode == .appKeyPair {
            return hasPrimary && hasConfiguredSecret(for: mode, slot: .secondary)
        }
        return hasPrimary
    }

    func refreshSecretPresence(for mode: ASREngineMode) {
        guard mode.isCloud else { return }
        let cfg = settings.cloudConfig(for: mode)
        guard cfg.credentialMode == .keychain, settings.credentialMatchesEndpoint(for: mode, config: cfg),
              mode.acceptsEndpoint(cfg.endpoint) else { return }
        let needsPair = mode == .volcengineDoubao && cfg.volcAuthMode == .appKeyPair
        for slot in SecretSlot.allCases where slot == .primary || needsPair {
            let key = SecretCacheKey(mode: mode, slot: slot, storage: .keychain)
            secretPresenceCache[key] = secretStore.hasSecret(mode: mode, slot: slot, storage: .keychain)
        }
    }

    func refreshAllCloudSecretPresence() {
        for mode in ASREngineMode.cloudProviders {
            refreshSecretPresence(for: mode)
        }
    }

    // MARK: - AI Polish Presets, Secrets & Controls (Issue #11)

    func rewriteConfig(for presetID: String? = nil) -> RewriteProviderConfig {
        settings.rewriteConfig(for: presetID)
    }

    func hasConfiguredLLMSecret(for presetID: String) -> Bool {
        let cfg = settings.rewriteConfig(for: presetID)
        switch cfg.credentialMode {
        case .environment:
            let envName = cfg.apiKeyEnvVar.trimmingCharacters(in: .whitespacesAndNewlines)
            guard !envName.isEmpty else { return false }
            return !(ProcessInfo.processInfo.environment[envName]?.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty ?? true)
        case .sessionOnly:
            return secretStore.hasLLMSecret(presetID: presetID, storage: .sessionOnly)
        case .keychain:
            let key = LLMSecretCacheKey(presetID: presetID, storage: .keychain)
            return llmSecretPresenceCache[key] ?? false
        }
    }

    func refreshLLMSecretPresence(for presetID: String) {
        let cfg = settings.rewriteConfig(for: presetID)
        guard cfg.credentialMode == .keychain else { return }
        let key = LLMSecretCacheKey(presetID: presetID, storage: .keychain)
        llmSecretPresenceCache[key] = secretStore.hasLLMSecret(presetID: presetID, storage: .keychain)
    }

    func refreshAllLLMSecretPresence() {
        refreshAllCloudSecretPresence()
        for preset in RewritePresetCatalog.shared.presets where !preset.isLocal {
            let key = LLMSecretCacheKey(presetID: preset.id, storage: .keychain)
            llmSecretPresenceCache[key] = secretStore.hasLLMSecret(presetID: preset.id, storage: .keychain)
        }
    }

    @discardableResult
    func saveLLMSecret(_ value: String, for presetID: String) -> Bool {
        let cfg = settings.rewriteConfig(for: presetID)
        let preset = RewritePresetCatalog.shared.preset(id: presetID)
        guard cfg.credentialMode != .environment else {
            showBanner(uiText("当前为环境变量模式，请在终端中设置 \(cfg.apiKeyEnvVar)"))
            return false
        }
        let trimmed = value.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !trimmed.isEmpty else {
            showBanner(uiText("请先粘贴有效的密钥"))
            return false
        }
        do {
            try secretStore.saveLLM(trimmed, presetID: presetID, storage: cfg.credentialMode)
            llmSecretPresenceCache[LLMSecretCacheKey(presetID: presetID, storage: cfg.credentialMode)] = true
            let whereText = cfg.credentialMode == .keychain ? uiText("macOS 钥匙串") : uiText("本次会话内存")
            showBanner(uiText("已将「\(preset.localizedShortTitle)」润色密钥存入\(whereText)"))
            return true
        } catch {
            showBanner(error.localizedDescription)
            return false
        }
    }

    func clearLLMSecret(for presetID: String) {
        let cfg = settings.rewriteConfig(for: presetID)
        let preset = RewritePresetCatalog.shared.preset(id: presetID)
        do {
            try secretStore.deleteLLM(presetID: presetID, storage: cfg.credentialMode)
            llmSecretPresenceCache[LLMSecretCacheKey(presetID: presetID, storage: cfg.credentialMode)] = false
            showBanner(uiText("已清除「\(preset.localizedShortTitle)」润色密钥"))
        } catch {
            showBanner(error.localizedDescription)
        }
    }

    func selectRewritePreset(_ presetID: String) {
        settings.selectRewritePreset(presetID)
        rewriteTestOutcome = nil
        localLLMProbeResult = nil
        refreshLLMSecretPresence(for: presetID)
        persistSettings()
    }

    func updateRewriteConfig(for presetID: String, mutate: (inout RewriteProviderConfig) -> Void) {
        var cfg = settings.rewriteConfig(for: presetID)
        mutate(&cfg)
        settings.setRewriteConfig(cfg, for: presetID)
        persistSettings()
    }

    var aiPolishStatusSummary: String {
        guard settings.aiPolishEnabled else { return uiText("关") }
        if let status = lastPolishStatus, !status.isEmpty { return status }
        let preset = settings.activeRewritePreset
        return pipeline.isRewriteConfigured()
            ? uiText("\(preset.localizedShortTitle) · 就绪")
            : uiText("\(preset.localizedShortTitle) · 待配置")
    }

    func openRewriteSettings() {
        selectedSection = .engines
        scrollToRewriteTrigger += 1
        refreshAllLLMSecretPresence()
        reopenMainWindow?()
        if systemHooksEnabled {
            NSApp.activate(ignoringOtherApps: true)
        }
    }

    func toggleAIPolish(_ enabled: Bool) {
        if enabled {
            refreshAllLLMSecretPresence()
            if !pipeline.isRewriteConfigured() {
                settings.aiPolishEnabled = false
                settings.syncLegacyRewriteFields()
                persistSettings()
                openRewriteSettings()
                let preset = settings.activeRewritePreset
                showBanner(preset.isLocal
                    ? uiText("请先在下方选择或填写 \(preset.localizedShortTitle) 模型")
                    : uiText("请先在下方填写 \(preset.localizedShortTitle) API Key 或复用已有 ASR Key"))
                return
            }
            settings.aiPolishEnabled = true
            lastPolishFailed = false
            settings.syncLegacyRewriteFields()
            persistSettings()
            let preset = settings.activeRewritePreset
            showBanner(uiText("已开启 AI 润色（\(preset.localizedShortTitle) · ≥\(settings.rewriteMinChars) 字自动触发）"))
        } else {
            settings.aiPolishEnabled = false
            lastPolishStatus = nil
            lastPolishFailed = false
            settings.syncLegacyRewriteFields()
            persistSettings()
            showBanner(uiText("已关闭 AI 润色（仅使用本地规则）"))
        }
    }

    func testRewriteConnection() async {
        guard !isTestingRewrite else { return }
        isTestingRewrite = true
        rewriteTestOutcome = nil
        defer { isTestingRewrite = false }
        let rewriter = pipeline.makeOpenAIRewriter(timeoutSeconds: 12)
        let outcome = await rewriter.testConnection()
        rewriteTestOutcome = outcome
        let name = settings.activeRewritePreset.localizedShortTitle
        if outcome.ok {
            lastPolishFailed = false
            lastPolishStatus = String(format: "%@ · %.1fs", name, Double(outcome.latencyMs) / 1000.0)
        } else {
            lastPolishFailed = true
            lastPolishStatus = uiText("测试失败")
        }
    }

    func probeLocalLLMModels(for presetID: String) async {
        guard !isProbingLocalLLM else { return }
        isProbingLocalLLM = true
        defer { isProbingLocalLLM = false }
        let preset = RewritePresetCatalog.shared.preset(id: presetID)
        let cfg = settings.rewriteConfig(for: presetID)
        let res = await OpenAICompatibleRewriter.probeLocalModels(for: preset, customEndpoint: cfg.endpoint)
        localLLMProbeResult = res
        if res.reachable {
            updateRewriteConfig(for: presetID) { c in
                if let ep = res.endpoint { c.endpoint = ep }
                if c.model.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty, let first = res.models.first {
                    c.model = first
                }
            }
        }
    }

    @discardableResult
    func saveSecret(_ value: String, for mode: ASREngineMode, slot: SecretSlot = .primary) -> Bool {
        guard mode.isCloud else { return false }
        let cfg = settings.cloudConfig(for: mode)
        guard cfg.credentialMode != .environment else {
            showBanner(uiText("当前为环境变量模式，请在终端中设置 \(cfg.apiKeyEnvVar)"))
            return false
        }
        guard mode.acceptsEndpoint(cfg.endpoint) else {
            showBanner(uiText("请先检查接口地址或恢复默认参数"))
            return false
        }
        let trimmed = value.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !trimmed.isEmpty else {
            showBanner(uiText("请先粘贴有效的密钥"))
            return false
        }
        do {
            if mode == .openAICompatibleCloud && !settings.credentialMatchesEndpoint(for: mode, config: cfg) {
                // Invalidate the old association on disk before replacing the shared custom slot.
                settings.customCredentialEndpoints.removeValue(forKey: cfg.credentialMode.rawValue)
                persistSettings()
                guard store.lastPersistenceError == nil else { return false }
            }
            try secretStore.save(trimmed, mode: mode, slot: slot, storage: cfg.credentialMode)
            if mode == .openAICompatibleCloud {
                settings.customCredentialEndpoints[cfg.credentialMode.rawValue] = cfg.endpoint
                persistSettings()
                guard store.lastPersistenceError == nil else { return false }
            }
            secretPresenceCache[SecretCacheKey(mode: mode, slot: slot, storage: cfg.credentialMode)] = true
            let whereText = cfg.credentialMode == .keychain ? uiText("macOS 钥匙串") : uiText("本次会话内存")
            showBanner(uiText("已将「\(mode.shortTitle)」密钥存入\(whereText)"))
            Task { await refreshEngineHealth() }
            return true
        } catch {
            showBanner(error.localizedDescription)
            return false
        }
    }

    func clearSecret(for mode: ASREngineMode, slot: SecretSlot = .primary) {
        guard mode.isCloud else { return }
        let cfg = settings.cloudConfig(for: mode)
        guard cfg.credentialMode != .environment else { return }
        do {
            try secretStore.delete(mode: mode, slot: slot, storage: cfg.credentialMode)
            secretPresenceCache[SecretCacheKey(mode: mode, slot: slot, storage: cfg.credentialMode)] = false
            showBanner(uiText("已清除「\(mode.shortTitle)」\(cfg.credentialMode.title)中的密钥"))
            Task { await refreshEngineHealth() }
        } catch {
            showBanner(error.localizedDescription)
        }
    }

    func completeOnboarding() {
        settings.hasCompletedOnboarding = true
        showOnboarding = false
        persistSettings()
        if systemHooksEnabled {
            Task { await refreshEngineHealth() }
        }
    }

    func attachHUDController() {
        guard hudController == nil else { return }
        hudController = FloatingHUDController(viewModel: self)
    }

    func syncFromStore() {
        entries = store.entries
        associations = store.associations
        history = store.history
        settings = store.settings
        QingYuTheme.currentPalette = settings.palette
        QingYuTheme.largeText = settings.prefersLargeText
    }

    func persistSettings() {
        let changedURLs = [(settings.localQwenURL, store.settings.localQwenURL),
                           (settings.remoteLLMEndpoint, store.settings.remoteLLMEndpoint)]
        if changedURLs.contains(where: { new, old in new != old && new.contains(where: { "?#@".contains($0) }) }) {
            settings.localQwenURL = store.settings.localQwenURL
            settings.remoteLLMEndpoint = store.settings.remoteLLMEndpoint
            showBanner(uiText("请勿在接口地址中填写查询参数、账号或密钥"))
            return
        }
        let managedRewriteChange = settings.rewritePresetID != store.settings.rewritePresetID
            || settings.rewriteProviderConfigs != store.settings.rewriteProviderConfigs
        if !managedRewriteChange && settings.remoteLLMEndpoint != store.settings.remoteLLMEndpoint {
            settings.allowExternalTextPolish = false
            if settings.remoteLLMKeyEnvVar == store.settings.remoteLLMKeyEnvVar {
                settings.remoteLLMKeyEnvVar = ""
            }
        }
        QingYuTheme.currentPalette = settings.palette
        QingYuTheme.largeText = settings.prefersLargeText
        if settings.prefersLargeText != store.settings.prefersLargeText {
            refreshFloatingPanelSizeIfVisible()
        }
        let hotkeyChanged = settings.hotkeyPreset != store.settings.hotkeyPreset
        let engineChanged = settings.asrMode != store.settings.asrMode
            || settings.localQwenURL != store.settings.localQwenURL
            || settings.allowExternalAudioUpload != store.settings.allowExternalAudioUpload
            || settings.consentedCloudProviders != store.settings.consentedCloudProviders
            || settings.cloudProviderConfigs != store.settings.cloudProviderConfigs
        if engineChanged {
            agentMessage = nil
            engineHealth = .unknown
        }
        store.settings = settings
        store.saveSettings()
        if let problem = store.lastPersistenceError { showBanner(problem) }
        if systemHooksEnabled && (hotkeyChanged || hotkeyRegistrationFailed) {
            hotkeyRegistrationFailed = !hotkeyManager.configure(preset: settings.hotkeyPreset)
        }
        updateSandboxLiveAssociations()
    }

    func selectHotkeyPreset(_ preset: HotkeyPreset) {
        settings.hotkeyPreset = preset
        settings.hotkeyMode = (preset == .rightOptionHold) ? .pushToTalk : .toggle
        persistSettings()
    }

    var displayedDataDirectory: String {
        systemHooksEnabled ? store.dataDirectory.path : "~/Library/Application Support/QingYuIME"
    }

    func refreshPermissions() {
        guard systemHooksEnabled else { return }
        micPermission = AudioRecorder.permissionState()
        accessibilityTrusted = TextInjector.isAccessibilityTrusted()
    }

    func requestMicrophonePermission() {
        Task {
            _ = await AudioRecorder.requestPermission()
            refreshPermissions()
        }
    }

    func requestAccessibilityPermission() {
        TextInjector.requestAccessibilityPrompt()
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.8) {
            self.refreshPermissions()
        }
    }

    func openMicrophoneSettings() {
        TextInjector.openPrivacyPane("Privacy_Microphone")
    }

    func openAccessibilitySettings() {
        TextInjector.openPrivacyPane("Privacy_Accessibility")
    }

    func refreshEngineHealth() async {
        if !systemHooksEnabled && !store.settings.asrMode.isCloud {
            return
        }
        syncLocalAgent()
        let requestID = UUID()
        healthRequestID = requestID
        let snapshot = store.settings
        isCheckingHealth = true
        let status = await pipeline.makeASRClient(metadataOnly: true).checkHealth()
        var detected: LocalASRInstallation?
        if snapshot.asrMode == .localQwenHTTP && !status.isHealthy && localAgent != .unavailable &&
            LocalQwenASRClient.isDefaultAddress(snapshot.localQwenURL) {
            detected = await Task.detached(priority: .utility) { LocalASRInstallation.discover() }.value
        }
        guard healthRequestID == requestID else { return }
        isCheckingHealth = false
        guard !Task.isCancelled,
              snapshot.asrMode == store.settings.asrMode,
              snapshot.localQwenURL == store.settings.localQwenURL,
              snapshot.allowExternalAudioUpload == store.settings.allowExternalAudioUpload,
              snapshot.consentedCloudProviders == store.settings.consentedCloudProviders,
              snapshot.cloudProviderConfigs == store.settings.cloudProviderConfigs else { return }
        if let detected, installation != detected { installation = detected }
        let newConflict = status.localState?.hasConflict == true && engineHealth.localState?.hasConflict != true
        engineHealth = status
        if newConflict && !showOnboarding { showBanner(status.detail) }
    }

    // MARK: - HUD Panel Control

    // A pinned launcher and a live dictation share a single nonactivating panel.
    // Showing the launcher must never cancel a pending recording or replace a draft.
    func setLauncher(_ next: LauncherState) {
        launcher = next
        guard systemHooksEnabled, !isFloatingPanelVisible else { return }
        if next == .closed {
            hudController?.hide()
        } else {
            attachHUDController()
            hudController?.show(editable: false)
        }
    }

    private func returnToLauncher() {
        isFloatingPanelVisible = false
        setLauncher(launcher == .closed ? .closed : .compact)
    }

    func showFloatingPanel(_ visible: Bool) {
        guard systemHooksEnabled else { return }
        attachHUDController()
        isFloatingPanelVisible = visible
        if visible {
            if hudMode == .hidden {
                simulateRawText(sandboxRawInput, scene: sandboxScene, showPanel: true, previewOnly: true)
            } else {
                let editable: Bool
                if case .candidates = hudMode { editable = true } else { editable = false }
                hudController?.show(editable: editable)
            }
        } else {
            returnToLauncher()
        }
    }

    private func setHUDMode(_ mode: HUDMode, openPanel: Bool, resetDrawer: Bool = true) {
        candidateWarning = nil
        pasteTask?.cancel()
        pasteTask = nil
        toastDismissTask?.cancel()
        if resetDrawer { activeDrawer = nil }
        hudMode = mode
        let editable: Bool
        switch mode {
        case .candidates: editable = true
        default: editable = false
        }
        let requiresAction: Bool
        switch mode {
        case .error, .focusMismatch, .candidates: requiresAction = true
        default: requiresAction = false
        }
        if openPanel && (settings.showFloatingHUD || requiresAction || launcher != .closed) && systemHooksEnabled {
            attachHUDController()
            isFloatingPanelVisible = true
            hudController?.show(editable: editable)
        } else if mode == .hidden {
            returnToLauncher()
        } else {
            refreshFloatingPanelSizeIfVisible(editable: editable)
        }
    }

    func toggleDrawer(_ drawer: HUDDrawer) {
        if activeDrawer == drawer {
            activeDrawer = nil
        } else {
            activeDrawer = drawer
        }
        refreshFloatingPanelSizeIfVisible(editable: true)
    }

    private func refreshFloatingPanelSizeIfVisible(editable: Bool? = nil) {
        guard isFloatingPanelVisible || launcher != .closed else { return }
        if let editable { hudController?.setEditable(editable && isFloatingPanelVisible) }
        DispatchQueue.main.async {
            self.hudController?.resizeAndPosition()
        }
    }

    func dismissHUD(discardPreservedAudio: Bool = true) {
        startTask?.cancel()
        startTask = nil
        transcriptionTask?.cancel()
        transcriptionTask = nil
        polishTask?.cancel()
        polishTask = nil
        if recorder.isRecording {
            recorder.cancel()
        }
        if discardPreservedAudio {
            recordingFocus = nil
            recordingCommitStyle = nil
            clearPreservedAudio()
        }
        setHUDMode(.hidden, openPanel: false)
    }

    private func clearPreservedAudio() {
        if let url = preservedAudioURL {
            try? FileManager.default.removeItem(at: url)
            preservedAudioURL = nil
        }
        preservedAudioDurationMs = 0
        sandboxInputAtCapture = nil
    }

    // MARK: - Recording & Transcription (with preserved audio & cancel)

    func toggleRecording(inSandbox: Bool) {
        if recorder.isRecording || startTask != nil {
            stopRecordingAndTranscribe()
        } else {
            startRecording(inSandbox: inSandbox)
        }
    }

    func startRecording(inSandbox: Bool) {
        guard !recorder.isRecording, startTask == nil else { return }
        dismissHUD()

        let selfBundle = Bundle.main.bundleIdentifier ?? ""
        let selfPID = ProcessInfo.processInfo.processIdentifier
        if inSandbox {
            activeRecordingTargetSandbox = true
            capturedTarget = nil
        } else if let front = TextInjector.frontmostTarget(),
                  front.pid != selfPID,
                  (selfBundle.isEmpty || front.bundleID != selfBundle) {
            activeRecordingTargetSandbox = false
            capturedTarget = front
        } else {
            activeRecordingTargetSandbox = true
            capturedTarget = nil
        }

        let appName = activeRecordingTargetSandbox ? sandboxTargetAppName : (capturedTarget?.appName ?? uiText("当前应用"))
        let bundleID = activeRecordingTargetSandbox ? "local.qingyu.sandbox" : (capturedTarget?.bundleID ?? "")
        let scene: SceneMode = activeRecordingTargetSandbox
            ? sandboxScene
            : (settings.defaultScene == .auto
                ? AppSceneDetector.detect(bundleID: bundleID, appName: appName)
                : settings.defaultScene)
        recordingFocus = capturedTarget.flatMap { TextInjector.inputFocus(for: $0) }
        if recordingFocus?.secure == true {
            let info = HUDErrorInfo(kind: .generic, title: uiText("密码输入框已暂停听写"),
                                    message: uiText("未开始录音。请将光标移至普通输入框后重试。"),
                                    location: .local, canRetryAudio: false, canRetryRecording: false,
                                    canOpenMicSettings: false, canOpenAccessibilitySettings: false,
                                    canRecheckEngine: false, preservedText: nil)
            setHUDMode(.error(info), openPanel: true)
            return
        }
        let loc = pipeline.makeASRClient(for: bundleID, metadataOnly: true).engineLocation
        recordingDestination = AudioDestination(settings: store.settings, location: loc)
        recordingCommitStyle = settings.commitStyle
        sandboxInputAtCapture = activeRecordingTargetSandbox ? sandboxRawInput : nil
        startTask = Task {
            defer { if !Task.isCancelled { startTask = nil } }
            do {
                try await recorder.start()
                guard !Task.isCancelled else { return }
                refreshPermissions()
                setHUDMode(.recording(appName: appName, scene: scene, location: loc), openPanel: true)
                if settings.aiPolishEnabled && !pipeline.isPrivateApp(bundleID: bundleID) {
                    let preset = settings.activeRewritePreset
                    let cfg = settings.rewriteConfig(for: preset.id)
                    if preset.isLocal {
                        Task.detached(priority: .utility) {
                            await OpenAICompatibleRewriter.warmupLocal(preset: preset, config: cfg)
                        }
                    }
                }
            } catch {
                guard !Task.isCancelled else { return }
                refreshPermissions()
                let isMicErr = (error as? RecorderError) == .permissionDenied
                let info = HUDErrorInfo(
                    kind: isMicErr ? .noMicrophone : .generic,
                    title: isMicErr ? uiText("缺少麦克风权限") : uiText("无法启动录音"),
                    message: error.localizedDescription,
                    location: loc,
                    canRetryAudio: false,
                    canRetryRecording: !isMicErr,
                    canOpenMicSettings: isMicErr,
                    canOpenAccessibilitySettings: false,
                    canRecheckEngine: false,
                    preservedText: nil
                )
                setHUDMode(.error(info), openPanel: !inSandbox || isFloatingPanelVisible)
                showBanner(info.title)
            }
        }
    }

    func retryRecording() {
        startRecording(inSandbox: activeRecordingTargetSandbox)
    }

    func stopRecordingAndTranscribe() {
        // A key-up can arrive while macOS is still resolving microphone access.
        startTask?.cancel()
        startTask = nil
        guard let rec = recorder.stop() else { return }
        let targetSandbox = activeRecordingTargetSandbox
        let target = capturedTarget

        if rec.durationMs < 250 {
            try? FileManager.default.removeItem(at: rec.url)
            let info = HUDErrorInfo(
                kind: .emptyTranscript,
                title: uiText("录音时间过短"),
                message: uiText("录音不足 0.25 秒，已忽略。请稍长按并靠近麦克风重试。"),
                location: currentEngineLocation,
                canRetryAudio: false,
                canRetryRecording: true,
                canOpenMicSettings: false,
                canOpenAccessibilitySettings: false,
                canRecheckEngine: false,
                preservedText: nil
            )
            setHUDMode(.error(info), openPanel: !targetSandbox || isFloatingPanelVisible)
            return
        }

        // Preserve audio until transcription succeeds so transient server failures never lose speech.
        preservedAudioURL = rec.url
        preservedAudioDurationMs = rec.durationMs
        preservedAudioSandbox = targetSandbox

        runTranscription(url: rec.url, durationMs: rec.durationMs, inSandbox: targetSandbox, target: target, deleteOnSuccess: true)
    }

    func retryPreservedAudio() {
        guard case .error = hudMode, !recorder.isRecording, startTask == nil,
              let url = preservedAudioURL, FileManager.default.fileExists(atPath: url.path) else {
            showBanner(uiText("没有可重试的暂存录音"))
            return
        }
        runTranscription(
            url: url,
            durationMs: preservedAudioDurationMs,
            inSandbox: preservedAudioSandbox,
            target: capturedTarget,
            deleteOnSuccess: true
        )
    }

    func transcribeLocalAudioFile(_ url: URL) {
        guard !recorder.isRecording, startTask == nil else { return }
        let keepOpen = isFloatingPanelVisible
        dismissHUD()
        isFloatingPanelVisible = keepOpen
        activeRecordingTargetSandbox = true
        capturedTarget = nil
        runTranscription(url: url, durationMs: 0, inSandbox: true, target: nil, deleteOnSuccess: false)
    }

    private func runTranscription(
        url: URL,
        durationMs: Int,
        inSandbox: Bool,
        target: FocusTarget?,
        deleteOnSuccess: Bool
    ) {
        let appName = inSandbox ? sandboxTargetAppName : (target?.appName ?? uiText("当前应用"))
        let bundleID = inSandbox ? "local.qingyu.sandbox" : (target?.bundleID ?? "")
        let rawInputAtStart = sandboxInputAtCapture ?? sandboxRawInput
        let client = pipeline.makeASRClient(for: bundleID, metadataOnly: true)
        let selected = AudioDestination(settings: store.settings, location: client.engineLocation)
        let original = deleteOnSuccess ? recordingDestination : selected
        let sceneOverride: SceneMode? = inSandbox ? sandboxScene : nil

        setHUDMode(.transcribing(engineLabel: client.displayName, location: client.engineLocation), openPanel: !inSandbox || isFloatingPanelVisible)

        transcriptionTask?.cancel()
        polishTask?.cancel()
        polishTask = nil
        transcriptionTask = Task {
            do {
                try Task.checkCancellation()
                let actualLocation = pipeline.makeASRClient(for: bundleID, metadataOnly: true).engineLocation
                let current = AudioDestination(settings: store.settings, location: actualLocation)
                guard original?.permits(current) == true, selected.permits(current) else {
                    throw ASRError.serviceUnavailable(uiText("识别目标已改变，未上传音频。请切回原接口或改用本机识别"))
                }
                let (asr, asrChanged) = try await pipeline.transcribeAudioFile(
                    url: url,
                    activeBundleID: bundleID,
                    target: target
                )
                guard !Task.isCancelled else { return }
                let ruleSession = await pipeline.buildRuleSession(
                    rawText: asr.text,
                    audioDurationMs: durationMs,
                    asrLatencyMs: asr.latencyMs,
                    asrEngineLabel: asr.engineLabel,
                    engineLocation: asr.location,
                    activeAppName: appName,
                    activeBundleID: bundleID,
                    target: target,
                    sceneOverride: sceneOverride
                )
                guard !Task.isCancelled else { return }
                if deleteOnSuccess { clearPreservedAudio() }
                if inSandbox && sandboxRawInput == rawInputAtStart { sandboxRawInput = ruleSession.rawText }
                let openPanel = !inSandbox || isFloatingPanelVisible
                let willPolish = !asrChanged && pipeline.shouldAutoPolish(
                    rawText: ruleSession.rawText,
                    scene: ruleSession.scene,
                    activeBundleID: ruleSession.activeBundleID
                )
                if willPolish {
                    deliverSessionWithPolish(ruleSession, inSandbox: inSandbox, openPanel: openPanel)
                } else {
                    handleSessionReady(ruleSession, inSandbox: inSandbox, openPanel: openPanel)
                }
                if !deleteOnSuccess {
                    showBanner(uiText("已完成识别（\(ruleSession.asrLatencyMs) ms）"))
                }
            } catch is CancellationError {
                return
            } catch {
                guard !Task.isCancelled else { return }
                let info = makeHUDError(from: error, location: client.engineLocation, canRetryAudio: deleteOnSuccess && preservedAudioURL != nil)
                setHUDMode(.error(info), openPanel: !inSandbox || isFloatingPanelVisible)
                showBanner(info.title)
                if settings.asrMode == .localQwenHTTP { await refreshEngineHealth() }
            }
        }
    }

    func finishAudioSession(_ session: CandidateSession, inSandbox: Bool, rawInputAtStart: String) {
        if inSandbox && sandboxRawInput == rawInputAtStart { sandboxRawInput = session.rawText }
        handleSessionReady(session, inSandbox: inSandbox, openPanel: !inSandbox || isFloatingPanelVisible)
    }

    private func makeHUDError(from error: Error, location: EngineLocation, canRetryAudio: Bool) -> HUDErrorInfo {
        if let asrErr = error as? ASRError {
            switch asrErr {
            case .serviceUnavailable(let detail):
                return HUDErrorInfo(
                    kind: .engineUnavailable,
                    title: uiText("识别服务不可用"),
                    message: canRetryAudio ? uiText("\(detail)。你的录音已暂存，服务恢复后可直接重试。") : detail,
                    location: location,
                    canRetryAudio: canRetryAudio,
                    canRetryRecording: false,
                    canOpenMicSettings: false,
                    canOpenAccessibilitySettings: false,
                    canRecheckEngine: true,
                    preservedText: nil
                )
            case .timeout(let sec):
                return HUDErrorInfo(
                    kind: .timeout,
                    title: uiText("识别请求超时"),
                    message: uiText("超过 \(Int(sec)) 秒未响应。\(canRetryAudio ? uiText("录音已暂存，可点击重试。") : uiText("请检查服务状态后重试。"))"),
                    location: location,
                    canRetryAudio: canRetryAudio,
                    canRetryRecording: false,
                    canOpenMicSettings: false,
                    canOpenAccessibilitySettings: false,
                    canRecheckEngine: true,
                    preservedText: nil
                )
            case .emptyTranscript:
                return HUDErrorInfo(
                    kind: .emptyTranscript,
                    title: uiText("未检测到清晰语音"),
                    message: uiText("识别结果为空，请检查环境噪声或麦克风输入后重试。"),
                    location: location,
                    canRetryAudio: canRetryAudio,
                    canRetryRecording: true,
                    canOpenMicSettings: false,
                    canOpenAccessibilitySettings: false,
                    canRecheckEngine: false,
                    preservedText: nil
                )
            case .externalUploadDisabled:
                return HUDErrorInfo(
                    kind: .engineUnavailable,
                    title: uiText("未开启在线上传授权"),
                    message: uiText("请打开「识别与润色」，开启当前在线服务的音频上传授权后重试。"),
                    location: location,
                    canRetryAudio: canRetryAudio,
                    canRetryRecording: false,
                    canOpenMicSettings: false,
                    canOpenAccessibilitySettings: false,
                    canRecheckEngine: false,
                    preservedText: nil
                )
            case .missingAPIKey(_, let hint), .missingAPIKeyEnv(let hint):
                return HUDErrorInfo(
                    kind: .engineUnavailable,
                    title: uiText("缺少 API Key"),
                    message: canRetryAudio ? uiText("\(hint)。你的录音已暂存，填好密钥后可直接重试。") : hint,
                    location: location,
                    canRetryAudio: canRetryAudio,
                    canRetryRecording: false,
                    canOpenMicSettings: false,
                    canOpenAccessibilitySettings: false,
                    canRecheckEngine: true,
                    preservedText: nil
                )
            default:
                break
            }
        }
        return HUDErrorInfo(
            kind: .generic,
            title: uiText("识别失败"),
            message: error.localizedDescription,
            location: location,
            canRetryAudio: canRetryAudio,
            canRetryRecording: true,
            canOpenMicSettings: false,
            canOpenAccessibilitySettings: false,
            canRecheckEngine: true,
            preservedText: nil
        )
    }

    func simulateRawText(_ text: String, scene: SceneMode? = nil, showPanel: Bool = false, previewOnly: Bool = false) {
        let trimmed = text.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !trimmed.isEmpty, !recorder.isRecording, startTask == nil else { return }
        let open = showPanel || isFloatingPanelVisible
        dismissHUD()
        activeRecordingTargetSandbox = true
        capturedTarget = nil
        transcriptionTask = Task {
            guard !Task.isCancelled else { return }
            let session = await pipeline.buildSession(
                rawText: trimmed,
                activeAppName: sandboxTargetAppName,
                sceneOverride: scene ?? sandboxScene,
                localRulesOnly: previewOnly
            )
            guard !Task.isCancelled else { return }
            if previewOnly {
                setHUDMode(.candidates(session), openPanel: open)
            } else {
                handleSessionReady(session, inSandbox: true, openPanel: open)
            }
        }
    }

    func loadDemoSample(_ sample: DemoSample) {
        sandboxRawInput = sample.rawText
        sandboxScene = sample.scene
        simulateRawText(sample.rawText, scene: sample.scene, showPanel: isFloatingPanelVisible)
    }

    static func allowsDirectInsert(current: CommitStyle, atStart: CommitStyle?,
                                   privateApp: Bool, secureField: Bool) -> Bool {
        current == .directWithUndo && atStart != .candidateBar && !privateApp && !secureField
    }

    private func handleSessionReady(_ session: CandidateSession, inSandbox: Bool, openPanel: Bool) {
        if Self.allowsDirectInsert(current: settings.commitStyle, atStart: recordingCommitStyle,
                                   privateApp: session.isPrivateApp, secureField: recordingFocus?.secure == true) {
            commitText(session.editedText, from: session, style: session.primaryStyle,
                       inSandbox: inSandbox, showToast: true, automatic: true)
        } else {
            setHUDMode(.candidates(session), openPanel: openPanel, resetDrawer: true)
        }
    }

    private func deliverSessionWithPolish(_ ruleSession: CandidateSession, inSandbox: Bool, openPanel: Bool) {
        let isDirect = Self.allowsDirectInsert(
            current: settings.commitStyle,
            atStart: recordingCommitStyle,
            privateApp: ruleSession.isPrivateApp,
            secureField: recordingFocus?.secure == true
        )
        if !isDirect {
            var pending = ruleSession
            pending.isPolishing = true
            setHUDMode(.candidates(pending), openPanel: openPanel, resetDrawer: true)
            launchCandidatePolish(for: pending, timeoutSeconds: 12)
            return
        }

        // Direct-insert mode: wait up to `rewriteDirectTimeoutSeconds` (default 2.5 s).
        // If it finishes in time, commit polished text; otherwise commit rule text and offer "换成润色版" if it arrives later.
        let budget = max(0.5, min(10.0, settings.rewriteDirectTimeoutSeconds))
        setHUDMode(.transcribing(engineLabel: uiText("AI 润色中…"), location: ruleSession.engineLocation), openPanel: openPanel)
        polishTask?.cancel()
        polishTask = Task {
            let llmRequest = Task<RewriteResult?, Error> { [pipeline] in
                try await pipeline.runLLMPolish(
                    rawText: ruleSession.rawText,
                    scene: ruleSession.scene,
                    activeBundleID: ruleSession.activeBundleID,
                    timeoutSeconds: 12
                )
            }
            let deadlineNs = UInt64(budget * 1_000_000_000)
            enum RaceOutcome {
                case finished(Result<RewriteResult?, Error>)
                case timedOut
            }
            let outcome: RaceOutcome = await withTaskGroup(of: RaceOutcome.self) { group in
                group.addTask {
                    do { return .finished(.success(try await llmRequest.value)) }
                    catch { return .finished(.failure(error)) }
                }
                group.addTask {
                    try? await Task.sleep(nanoseconds: deadlineNs)
                    return .timedOut
                }
                let first = await group.next() ?? .timedOut
                group.cancelAll()
                return first
            }
            if Task.isCancelled {
                llmRequest.cancel()
                return
            }
            switch outcome {
            case .finished(.success(let res?)) where !res.text.isEmpty && !res.bypassedForPrivacy:
                self.recordPolishSuccess(res)
                let polishedSession = await self.pipeline.buildRuleSession(
                    rawText: ruleSession.rawText,
                    audioDurationMs: ruleSession.audioDurationMs,
                    asrLatencyMs: ruleSession.asrLatencyMs,
                    asrEngineLabel: ruleSession.asrEngineLabel,
                    engineLocation: ruleSession.engineLocation,
                    activeAppName: ruleSession.activeAppName,
                    activeBundleID: ruleSession.activeBundleID,
                    target: ruleSession.target,
                    sceneOverride: ruleSession.scene,
                    externalPolishedText: res.text,
                    rewriteEngineLabel: res.engineLabel,
                    llmLatencyMs: res.latencyMs,
                    sessionID: ruleSession.id
                )
                guard !Task.isCancelled else { return }
                self.commitText(polishedSession.editedText, from: polishedSession, style: polishedSession.primaryStyle,
                                inSandbox: inSandbox, showToast: true, automatic: true)
            case .finished(.failure(let err)):
                self.recordPolishFailure(err)
                self.commitText(ruleSession.editedText, from: ruleSession, style: ruleSession.primaryStyle,
                                inSandbox: inSandbox, showToast: true, automatic: true)
            case .finished:
                self.commitText(ruleSession.editedText, from: ruleSession, style: ruleSession.primaryStyle,
                                inSandbox: inSandbox, showToast: true, automatic: true)
            case .timedOut:
                self.lastPolishFailed = true
                self.lastPolishStatus = uiText("上次超时")
                self.commitText(ruleSession.editedText, from: ruleSession, style: ruleSession.primaryStyle,
                                inSandbox: inSandbox, showToast: true, automatic: true)
                if case .committed(var toast) = self.hudMode {
                    toast.polishPending = true
                    self.hudMode = .committed(toast)
                    self.scheduleToastDismissal()
                } else {
                    llmRequest.cancel()
                    return
                }
                do {
                    let lateRes = try await llmRequest.value
                    guard !Task.isCancelled else { return }
                    if let res = lateRes, !res.text.isEmpty && !res.bypassedForPrivacy {
                        self.recordPolishSuccess(res)
                        let formatted = ChineseFormatter.format(
                            rawText: ruleSession.rawText,
                            scene: ruleSession.scene,
                            settings: self.settings,
                            entries: self.store.entries,
                            externalPolishedText: res.text
                        )
                        if case .committed(var toast) = self.hudMode {
                            toast.polishPending = false
                            if formatted.primaryText != toast.text {
                                toast.latePolishedText = formatted.primaryText
                                toast.latePolishLabel = res.engineLabel
                            }
                            self.hudMode = .committed(toast)
                            self.refreshFloatingPanelSizeIfVisible(editable: false)
                            self.scheduleToastDismissal()
                        }
                    } else if case .committed(var toast) = self.hudMode {
                        toast.polishPending = false
                        self.hudMode = .committed(toast)
                        self.scheduleToastDismissal()
                    }
                } catch {
                    if !Task.isCancelled {
                        self.recordPolishFailure(error)
                        if case .committed(var toast) = self.hudMode {
                            toast.polishPending = false
                            self.hudMode = .committed(toast)
                            self.scheduleToastDismissal()
                        }
                    }
                }
            }
        }
    }

    private func recordPolishSuccess(_ res: RewriteResult) {
        lastPolishFailed = false
        lastPolishStatus = String(format: "%@ · %.1fs", res.engineLabel, Double(res.latencyMs) / 1000.0)
    }

    private func recordPolishFailure(_ error: Error) {
        lastPolishFailed = true
        if let re = error as? RewriteError {
            lastPolishStatus = uiText("上次\(re.shortLabel)")
        } else {
            lastPolishStatus = uiText("上次失败")
        }
    }

    func cancelPolish() {
        polishTask?.cancel()
        polishTask = nil
        if case .candidates(var cur) = hudMode, cur.isPolishing {
            cur.isPolishing = false
            hudMode = .candidates(cur)
        }
    }

    func triggerManualPolish() {
        guard case .candidates(var session) = hudMode, !session.isPrivateApp else { return }
        if session.isPolishing {
            cancelPolish()
            return
        }
        refreshAllLLMSecretPresence()
        guard pipeline.isRewriteConfigured() else {
            openRewriteSettings()
            let preset = settings.activeRewritePreset
            showBanner(preset.isLocal
                ? uiText("请先在下方选择或填写 \(preset.localizedShortTitle) 模型")
                : uiText("请先在下方配置 \(preset.localizedShortTitle) API Key"))
            return
        }
        session.isPolishing = true
        session.llmStatusNote = nil
        hudMode = .candidates(session)
        launchCandidatePolish(for: session, timeoutSeconds: 12)
    }

    private func launchCandidatePolish(for baseSession: CandidateSession, timeoutSeconds: Double) {
        polishTask?.cancel()
        let sessionID = baseSession.id
        polishTask = Task {
            do {
                let res = try await pipeline.runLLMPolish(
                    rawText: baseSession.rawText,
                    scene: baseSession.scene,
                    activeBundleID: baseSession.activeBundleID,
                    timeoutSeconds: timeoutSeconds
                )
                guard !Task.isCancelled else { return }
                guard case .candidates(var current) = self.hudMode, current.id == sessionID else { return }
                guard let res, !res.text.isEmpty && !res.bypassedForPrivacy else {
                    current.isPolishing = false
                    self.hudMode = .candidates(current)
                    return
                }
                self.recordPolishSuccess(res)
                if current.hasManualEdits {
                    // Never overwrite the user's manual edits; expose the polished text as an alternative candidate.
                    current.isPolishing = false
                    current.cachedLLMPolish = res.text
                    current.llmLatencyMs = res.latencyMs
                    current.rewriteEngineLabel = res.engineLabel
                    let clean = ChineseFormatter.format(
                        rawText: current.rawText,
                        scene: current.scene,
                        settings: self.settings,
                        entries: self.store.entries,
                        externalPolishedText: res.text
                    ).candidates.first { $0.style == .aiPolished }?.text ?? res.text
                    current.candidates.removeAll { $0.style == .aiPolished }
                    current.candidates.insert(
                        CandidateItem(rank: current.candidates.count + 1, style: .aiPolished, text: clean, isRecommended: false, isHighRisk: false, note: uiText("AI 润色")),
                        at: min(1, current.candidates.count)
                    )
                    self.hudMode = .candidates(current)
                    self.showBanner(uiText("AI 润色已完成，可在「其他候选」中切换"))
                    return
                }
                let rebuilt = await self.pipeline.buildRuleSession(
                    rawText: current.rawText,
                    audioDurationMs: current.audioDurationMs,
                    asrLatencyMs: current.asrLatencyMs,
                    asrEngineLabel: current.asrEngineLabel,
                    engineLocation: current.engineLocation,
                    activeAppName: current.activeAppName,
                    activeBundleID: current.activeBundleID,
                    target: current.target,
                    sceneOverride: current.scene,
                    externalPolishedText: res.text,
                    rewriteEngineLabel: res.engineLabel,
                    llmLatencyMs: res.latencyMs,
                    isPolishing: false,
                    sessionID: sessionID
                )
                guard !Task.isCancelled else { return }
                guard case .candidates(let latest) = self.hudMode, latest.id == sessionID, !latest.hasManualEdits else { return }
                self.hudMode = .candidates(rebuilt)
                if rebuilt.primaryStyle != .aiPolished {
                    self.showCandidateWarning(uiText("AI 润色改动较大，已保留在「其他候选」供核对"))
                }
                self.refreshFloatingPanelSizeIfVisible(editable: true)
            } catch is CancellationError {
                return
            } catch {
                guard !Task.isCancelled else { return }
                self.recordPolishFailure(error)
                guard case .candidates(var current) = self.hudMode, current.id == sessionID else { return }
                current.isPolishing = false
                let short = (error as? RewriteError)?.shortLabel ?? uiText("润色失败")
                current.llmStatusNote = short
                self.hudMode = .candidates(current)
                self.showCandidateWarning(uiText("AI 润色失败（\(short)），已保留规则版"))
            }
        }
    }

    // MARK: - Editable Result, Per-Edit Undo, Suggestions & Candidates

    func updateEditedText(_ newText: String) {
        guard case .candidates(var session) = hudMode else { return }
        guard session.editedText != newText else { return }
        session.editedText = newText
        session.hasManualEdits = true
        session.diffSegments = TextDiff.diff(from: session.rawText, to: newText)
        if settings.enableAssociations {
            session.associations = ChineseFormatter.predictAssociations(
                for: newText,
                rules: store.associations,
                entries: store.entries,
                history: session.isPrivateApp ? [] : store.history,
                limit: settings.maxAssociations
            )
        }
        hudMode = .candidates(session)
        refreshFloatingPanelSizeIfVisible(editable: true)
    }

    func toggleEdit(id: String) {
        guard case .candidates(var session) = hudMode,
              let idx = session.edits.firstIndex(where: { $0.id == id }) else { return }
        func render(_ edits: [TextEditItem]) -> String {
            ChineseFormatter.recomputeText(rawText: session.rawText, edits: edits,
                                           settings: settings, scene: session.scene)
        }
        let baseline = render(session.edits)
        session.edits[idx].applied.toggle()
        let edit = session.edits[idx]
        let result = render(session.edits)
        guard !(edit.kind == .llmRewrite && edit.applied && baseline != edit.original),
              result != baseline,
              let recomputed = TextDiff.mergingToggle(baseline: baseline, draft: session.editedText, result: result) else {
            showCandidateWarning(uiText("这项改动与当前文本冲突，已保留编辑内容"))
            return
        }
        session.editedText = recomputed
        session.hasManualEdits = recomputed != result
        session.appliedReplacements = session.appliedEdits.filter { $0.kind == .aliasCorrection }
            .map { AppliedReplacement(original: $0.original, replacement: $0.replacement) }
        session.diffSegments = TextDiff.diff(from: session.rawText, to: recomputed)
        if settings.enableAssociations {
            session.associations = ChineseFormatter.predictAssociations(
                for: recomputed,
                rules: store.associations,
                entries: store.entries,
                history: session.isPrivateApp ? [] : store.history,
                limit: settings.maxAssociations
            )
        }
        hudMode = .candidates(session)
        refreshFloatingPanelSizeIfVisible(editable: true)

        if edit.applied && edit.learnablePair && !session.isPrivateApp && settings.autoLearnCorrections {
            learnPair(from: edit.original, to: edit.replacement)
        } else {
            showBanner(edit.applied ? uiText("已应用：\(edit.kind.label)") : uiText("已撤销：\(edit.kind.label)"))
        }
    }

    func learnPair(from wrong: String, to right: String) {
        pushLexiconUndo(uiText("记住纠错「\(wrong) → \(right)」"))
        store.learnCorrection(from: wrong, to: right, category: .custom)
        syncFromStore()
        showBanner(uiText("已记入个人词库：\(wrong) → \(right)"))
    }

    func restoreRawText() {
        guard case .candidates(var session) = hudMode else { return }
        for i in session.edits.indices {
            session.edits[i].applied = false
        }
        session.appliedReplacements = []
        session.editedText = session.rawText
        session.primaryStyle = .raw
        session.hasManualEdits = false
        session.diffSegments = TextDiff.diff(from: session.rawText, to: session.rawText)
        if settings.enableAssociations {
            session.associations = ChineseFormatter.predictAssociations(
                for: session.rawText,
                rules: store.associations,
                entries: store.entries,
                history: session.isPrivateApp ? [] : store.history,
                limit: settings.maxAssociations
            )
        }
        hudMode = .candidates(session)
        refreshFloatingPanelSizeIfVisible(editable: true)
        showBanner(uiText("已恢复原始听写文本"))
    }

    func useAlternativeCandidate(_ candidate: CandidateItem) {
        guard case .candidates(var session) = hudMode else { return }
        session.editedText = candidate.text
        session.primaryStyle = candidate.style
        session.hasManualEdits = (candidate.style != .raw && candidate.rank != 1)
        if candidate.style == .raw {
            session.appliedReplacements = []
            for i in session.edits.indices { session.edits[i].applied = false }
        }
        session.diffSegments = TextDiff.diff(from: session.rawText, to: candidate.text)
        if settings.enableAssociations {
            session.associations = ChineseFormatter.predictAssociations(
                for: candidate.text,
                rules: store.associations,
                entries: store.entries,
                history: session.isPrivateApp ? [] : store.history,
                limit: settings.maxAssociations
            )
        }
        hudMode = .candidates(session)
        activeDrawer = nil
        refreshFloatingPanelSizeIfVisible(editable: true)
    }

    func switchCandidateScene(to scene: SceneMode) {
        guard case .candidates(let session) = hudMode else { return }
        guard !session.hasManualEdits else {
            showCandidateWarning(uiText("切换场景会覆盖手动编辑，请先复制或上屏"))
            return
        }
        transcriptionTask?.cancel()
        transcriptionTask = Task {
            guard !Task.isCancelled else { return }
            let rebuilt = await pipeline.rebuildSession(session, forScene: scene)
            guard !Task.isCancelled, hudMode == .candidates(session) else { return }
            setHUDMode(.candidates(rebuilt), openPanel: false)
            refreshFloatingPanelSizeIfVisible(editable: true)
        }
    }

    func cycleCandidateScene() {
        guard case .candidates(let session) = hudMode else { return }
        let list = SceneMode.concreteCases
        let idx = list.firstIndex(of: session.scene) ?? 0
        switchCandidateScene(to: list[(idx + 1) % list.count])
    }

    func appendAssociationToCandidate(_ item: AssociationItem) {
        guard case .candidates(var session) = hudMode else { return }
        let updated = ChineseFormatter.applyAssociation(item, to: session.editedText)
        session.editedText = updated
        session.hasManualEdits = true
        session.diffSegments = TextDiff.diff(from: session.rawText, to: updated)
        if !session.isPrivateApp && (item.source == .builtin || item.source == .custom) {
            store.learnAssociation(trigger: item.trigger, suggestion: item.displayText)
            syncFromStore()
        }
        session.associations = ChineseFormatter.predictAssociations(
            for: updated,
            rules: store.associations,
            entries: store.entries,
            history: session.isPrivateApp ? [] : store.history,
            limit: settings.maxAssociations
        )
        hudMode = .candidates(session)
        refreshFloatingPanelSizeIfVisible(editable: true)
    }

    func applySandboxLiveAssociation(_ item: AssociationItem) {
        sandboxText = ChineseFormatter.applyAssociation(item, to: sandboxText)
        store.recordUsage(in: item.displayText)
        syncFromStore()
        updateSandboxLiveAssociations()
    }

    func updateSandboxLiveAssociations() {
        guard settings.enableAssociations else {
            sandboxLiveAssociations = []
            return
        }
        sandboxLiveAssociations = ChineseFormatter.predictAssociations(
            for: sandboxText,
            rules: store.associations,
            entries: store.entries,
            history: store.history,
            limit: settings.maxAssociations
        )
    }

    // MARK: - Commit with Focus-Change Guard & Recovery

    func commitCurrentResult() {
        guard case .candidates(let session) = hudMode else { return }
        let text = session.editedText.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !text.isEmpty else {
            showBanner(uiText("当前内容为空，已取消上屏"))
            return
        }
        commitText(
            text,
            from: session,
            style: session.primaryStyle,
            inSandbox: session.target == nil,
            showToast: isFloatingPanelVisible || session.target != nil
        )
    }

    func copyCurrentResult() {
        guard case .candidates(let session) = hudMode else { return }
        copyText(session.editedText)
    }

    private func appendingSandboxText(_ text: String, to previous: String) -> String {
        let separate = !previous.isEmpty && !previous.hasSuffix("\n") && text.contains("\n")
        return previous + (separate ? "\n" : "") + text
    }

    private func commitText(
        _ text: String,
        from session: CandidateSession,
        style: CandidateStyle,
        inSandbox: Bool,
        showToast: Bool,
        automatic: Bool = false
    ) {
        guard pasteTask == nil else { return }
        guard !text.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty else {
            dismissHUD()
            return
        }
        if inSandbox {
            let prev = sandboxText
            sandboxText = appendingSandboxText(text, to: prev)
            updateSandboxLiveAssociations()
            recordHistory(text: text, session: session, style: style)
            if showToast {
                presentCommittedToast(
                    text: text,
                    rawText: session.rawText,
                    inSandbox: true,
                    title: uiText("已上屏"),
                    note: uiText("已插入到试写区"),
                    isClipboardFallback: false,
                    previousSandbox: prev,
                    location: session.engineLocation,
                    openPanel: isFloatingPanelVisible
                )
            } else {
                hudMode = .hidden
                showBanner(uiText("已上屏到试写区"))
            }
            return
        }

        // External app insertion: check Accessibility + FocusGuard
        let selfBundle = Bundle.main.bundleIdentifier ?? ""
        let selfPID = ProcessInfo.processInfo.processIdentifier
        let expected = session.target
        let frontmost = TextInjector.frontmostTarget()
        let isAlive = expected.map { TextInjector.isProcessAlive($0) } ?? false
        let trusted = TextInjector.isAccessibilityTrusted()
        refreshPermissions()

        let isSelfFrontmost = (frontmost?.pid == selfPID) || (!selfBundle.isEmpty && frontmost?.bundleID == selfBundle)
        let decision: InsertionDecision
        if automatic || settings.guardFocusChange || isSelfFrontmost {
            let syntheticSelf = "com.tarobird.qingyu.self"
            let normalizedFront: FocusTarget? = frontmost.map {
                isSelfFrontmost ? FocusTarget(pid: $0.pid, bundleID: syntheticSelf, appName: $0.appName) : $0
            }
            decision = FocusGuard.evaluate(
                expected: expected,
                frontmost: normalizedFront,
                selfBundleID: isSelfFrontmost ? syntheticSelf : selfBundle,
                isTargetAlive: isAlive,
                hasAccessibility: trusted
            )
        } else {
            decision = trusted ? (frontmost.map { .insertNow($0) } ?? .copyOnlyTargetGone(uiText("目标应用未知"))) : .copyOnlyNoPermission
        }

        switch decision {
        case .insertNow(let target):
            performPasteAndFinalize(text: text, session: session, style: style, target: target, automatic: automatic)

        case .reactivateTargetFirst(let target):
            // Foreground may be temporarily nil, or the user may have opened QingYu.
            // Only an explicit commit may bring an application back to the foreground.
            guard !automatic else {
                setHUDMode(.candidates(session), openPanel: true)
                showCandidateWarning(uiText("焦点已变化，请确认上屏目标"))
                return
            }
            activateAndPaste(text: text, session: session, style: style, target: target)

        case .confirmFocusSwitch(let expectedTarget, let actualTarget):
            let prompt = FocusMismatchPrompt(
                text: text,
                rawText: session.rawText,
                style: style,
                session: session,
                expected: expectedTarget,
                actual: actualTarget
            )
            setHUDMode(.focusMismatch(prompt), openPanel: true)

        case .copyOnlyNoPermission:
            fallbackCopyWithError(
                text: text,
                session: session,
                style: style,
                title: uiText("未授辅助功能权限，已复制"),
                message: uiText("内容已安全保存到剪贴板，请按 ⌘V 粘贴；或前往系统设置开启辅助功能以支持自动上屏。"),
                openAccessibility: true
            )

        case .copyOnlyTargetGone(let reason):
            fallbackCopyWithError(
                text: text,
                session: session,
                style: style,
                title: uiText("目标窗口不可用，已复制"),
                message: uiText("\(reason)。文本已安全复制到剪贴板，避免误插入。"),
                openAccessibility: false
            )
        }
    }

    enum FocusMismatchAction {
        case returnToExpected
        case insertIntoActual
        case copyOnly
    }

    func resolveFocusMismatch(_ action: FocusMismatchAction) {
        guard case .focusMismatch(let prompt) = hudMode else { return }
        guard pasteTask == nil else { return }
        switch action {
        case .returnToExpected, .insertIntoActual:
            let target = action == .returnToExpected ? prompt.expected : prompt.actual
            activateAndPaste(text: prompt.text, session: prompt.session, style: prompt.style, target: target)
        case .copyOnly:
            guard injector.copyToClipboard(prompt.text) else {
                showBanner(uiText("剪贴板写入失败，请重试"))
                return
            }
            recordHistory(text: prompt.text, session: prompt.session, style: prompt.style)
            presentCommittedToast(
                text: prompt.text,
                rawText: prompt.rawText,
                inSandbox: false,
                title: uiText("已复制到剪贴板"),
                note: uiText("已暂停自动粘贴，请手动 ⌘V"),
                isClipboardFallback: true,
                previousSandbox: nil,
                location: prompt.session.engineLocation,
                openPanel: true
            )
        }
    }

    private func activateAndPaste(text: String, session: CandidateSession, style: CandidateStyle, target: FocusTarget) {
        let expectedMode = hudMode
        var destinationSession = session
        destinationSession.isPrivateApp = session.isPrivateApp || pipeline.isPrivateApp(bundleID: target.bundleID)
        hudController?.setEditable(false)
        let activated = TextInjector.activateProcess(target)
        pasteTask = Task {
            defer { if !Task.isCancelled { pasteTask = nil } }
            if activated { try? await Task.sleep(nanoseconds: 160_000_000) }
            guard !Task.isCancelled, hudMode == expectedMode else { return }
            guard activated, target.matches(TextInjector.frontmostTarget()) else {
                fallbackCopyWithError(text: text, session: destinationSession, style: style,
                                      title: uiText("未能切回「\(target.appName)」"),
                                      message: uiText("已停止自动上屏，文本已复制，请手动粘贴。"),
                                      openAccessibility: false)
                return
            }
            performPasteAndFinalize(text: text, session: destinationSession, style: style, target: target)
        }
    }

    private func performPasteAndFinalize(text: String, session: CandidateSession, style: CandidateStyle,
                                         target: FocusTarget, automatic: Bool = false) {
        hudController?.setEditable(false)
        let targetName = target.appName
        let outcome = injector.insertIntoActiveApp(text, target: target, restoreClipboard: settings.restoreClipboard,
                                                   expectedFocus: automatic ? recordingFocus : nil, automatic: automatic)
        switch outcome {
        case .interrupted:
            setHUDMode(.candidates(session), openPanel: true)
            showCandidateWarning(uiText("焦点或剪贴板已变化，未发送粘贴，请确认后重试"))
        case .pastedToApp:
            var actualSession = session
            actualSession.activeAppName = target.appName
            actualSession.isPrivateApp = session.isPrivateApp || pipeline.isPrivateApp(bundleID: target.bundleID)
            recordHistory(text: text, session: actualSession, style: style)
            presentCommittedToast(
                target: target,
                text: text,
                rawText: session.rawText,
                inSandbox: false,
                title: uiText("已发送"),
                note: uiText("已向 \(targetName) 发送粘贴"),
                isClipboardFallback: false,
                previousSandbox: nil,
                location: session.engineLocation,
                openPanel: true
            )
        case .noPermission:
            fallbackCopyWithError(
                text: text,
                session: session,
                style: style,
                title: uiText("未授辅助功能权限，已复制"),
                message: uiText("文本已保存到剪贴板，请按 ⌘V 粘贴。"),
                openAccessibility: true
            )
        }
    }

    private func fallbackCopyWithError(
        text: String,
        session: CandidateSession,
        style: CandidateStyle,
        title: String,
        message: String,
        openAccessibility: Bool
    ) {
        let copied = injector.copyToClipboard(text)
        if copied { recordHistory(text: text, session: session, style: style) }
        let info = HUDErrorInfo(
            kind: .injectionFailed,
            title: copied ? title : uiText("上屏和复制均失败"),
            message: copied ? message : uiText("文本仍在此处，请重试复制。"),
            location: session.engineLocation,
            canRetryAudio: false,
            canRetryRecording: false,
            canOpenMicSettings: false,
            canOpenAccessibilitySettings: openAccessibility,
            canRecheckEngine: false,
            preservedText: text
        )
        setHUDMode(.error(info), openPanel: true)
    }

    private func recordHistory(text: String, session: CandidateSession, style: CandidateStyle) {
        guard !session.isPrivateApp, !pipeline.isPrivateApp(bundleID: session.activeBundleID) else { return }
        store.recordUsage(in: text)
        store.appendHistory(HistoryRecord(
            activeAppName: session.activeAppName,
            scene: session.scene,
            rawText: session.rawText,
            finalText: text,
            selectedStyle: style,
            asrEngineLabel: session.asrEngineLabel,
            engineLocation: session.engineLocation,
            asrLatencyMs: session.asrLatencyMs,
            appliedReplacements: session.appliedReplacements,
            appliedEdits: session.appliedEdits
        ))
        syncFromStore()
    }

    private func presentCommittedToast(
        target: FocusTarget? = nil,
        text: String,
        rawText: String,
        inSandbox: Bool,
        title: String,
        note: String,
        isClipboardFallback: Bool,
        previousSandbox: String?,
        location: EngineLocation,
        openPanel: Bool
    ) {
        let toast = CommittedToast(
            text: text,
            rawText: rawText,
            insertedIntoSandbox: inSandbox,
            outcomeTitle: title,
            outcomeNote: note,
            isClipboardFallback: isClipboardFallback,
            target: target,
            committedSandboxText: inSandbox ? sandboxText : nil,
            previousSandboxText: previousSandbox,
            location: location
        )
        setHUDMode(.committed(toast), openPanel: openPanel)
        scheduleToastDismissal()
    }

    func trackHUDInteraction(_ active: Bool) {
        trackingHUD = active
        guard case .committed = hudMode, pasteTask == nil else { return }
        if active { toastDismissTask?.cancel() }
        else { scheduleToastDismissal() }
    }

    private func scheduleToastDismissal() {
        toastDismissTask?.cancel()
        guard !trackingHUD else { return }
        let seconds: UInt64
        if case .committed(let toast) = hudMode {
            if toast.polishPending {
                seconds = 13
            } else if toast.latePolishedText != nil {
                seconds = 6
            } else {
                seconds = 4
            }
        } else {
            seconds = 4
        }
        toastDismissTask = Task {
            try? await Task.sleep(nanoseconds: seconds * 1_000_000_000)
            if !Task.isCancelled, case .committed = hudMode {
                polishTask?.cancel()
                polishTask = nil
                setHUDMode(.hidden, openPanel: false)
            }
        }
    }

    private func preserveForManualEdit(_ text: String, location: EngineLocation) {
        let info = HUDErrorInfo(kind: .injectionFailed, title: uiText("请在原输入框中手动处理"),
                                message: uiText("无法核实光标或撤销结果，已暂停自动操作。请先检查原输入框。"),
                                location: location, canRetryAudio: false, canRetryRecording: false,
                                canOpenMicSettings: false, canOpenAccessibilitySettings: false,
                                canRecheckEngine: false, preservedText: text)
        setHUDMode(.error(info), openPanel: true)
    }

    func undoLastCommit() {
        guard case .committed(let toast) = hudMode, pasteTask == nil else { return }
        if toast.insertedIntoSandbox, let prev = toast.previousSandboxText {
            guard sandboxText == toast.committedSandboxText else {
                showBanner(uiText("试写区已修改，未覆盖后续输入"))
                return
            }
            sandboxText = prev
            updateSandboxLiveAssociations()
            showBanner(uiText("已撤销上次上屏"))
        } else if let target = toast.target, !injector.sendUndo(to: target) {
            preserveForManualEdit(toast.rawText, location: toast.location)
            return
        }
        setHUDMode(.hidden, openPanel: false)
    }

    func revertLastCommitToRaw() {
        guard case .committed(let toast) = hudMode else { return }
        replaceLastCommit(toast: toast, replacement: toast.rawText,
                          sandboxBanner: uiText("已切回原始识别文本"),
                          pasteBanner: uiText("已发送原文粘贴请求"),
                          fallbackBanner: uiText("已复制原文到剪贴板"),
                          copyOnFailure: false)
    }

    func applyLatePolishedCommit() {
        guard case .committed(let toast) = hudMode, let polished = toast.latePolishedText else { return }
        replaceLastCommit(toast: toast, replacement: polished,
                          sandboxBanner: uiText("已替换为 AI 润色版"),
                          pasteBanner: uiText("已替换为 AI 润色版"),
                          fallbackBanner: uiText("原窗口已变化，已复制润色版到剪贴板"),
                          copyOnFailure: true)
    }

    private func replaceLastCommit(
        toast: CommittedToast,
        replacement: String,
        sandboxBanner: String,
        pasteBanner: String,
        fallbackBanner: String,
        copyOnFailure: Bool
    ) {
        guard pasteTask == nil else { return }
        func handleFailure() {
            if copyOnFailure {
                copyText(replacement)
                showBanner(fallbackBanner)
                setHUDMode(.hidden, openPanel: false)
            } else {
                preserveForManualEdit(replacement, location: toast.location)
            }
        }
        if toast.insertedIntoSandbox, let prev = toast.previousSandboxText {
            guard sandboxText == toast.committedSandboxText else {
                showBanner(uiText("试写区已修改，未覆盖后续输入"))
                return
            }
            sandboxText = appendingSandboxText(replacement, to: prev)
            updateSandboxLiveAssociations()
            showBanner(sandboxBanner)
        } else if let target = toast.target, injector.sendUndo(to: target) {
            toastDismissTask?.cancel()
            pasteTask = Task {
                defer { if !Task.isCancelled { pasteTask = nil } }
                try? await Task.sleep(nanoseconds: 80_000_000)
                guard !Task.isCancelled, hudMode == .committed(toast) else { return }
                guard let focus = injector.focusAfterUndo(of: target) else {
                    handleFailure()
                    return
                }
                let outcome = injector.insertIntoActiveApp(replacement, target: target,
                                                           restoreClipboard: settings.restoreClipboard, expectedFocus: focus)
                if case .pastedToApp = outcome {
                    showBanner(pasteBanner)
                } else {
                    handleFailure()
                    return
                }
                setHUDMode(.hidden, openPanel: false)
            }
            return
        } else if toast.isClipboardFallback {
            copyText(replacement)
        } else {
            handleFailure()
            return
        }
        setHUDMode(.hidden, openPanel: false)
    }

    // MARK: - Lexicon & Association Mutations (with Undo Stack)

    private func pushLexiconUndo(_ label: String, previous: [LexiconEntry]? = nil, includeAssociations: Bool = false) {
        lexiconUndoStack.append(LexiconUndoItem(label: label, previousEntries: previous ?? store.entries,
                                               previousAssociations: includeAssociations ? store.associations : nil))
        if lexiconUndoStack.count > 20 {
            lexiconUndoStack.removeFirst()
        }
    }

    func undoLexiconAction() {
        guard let item = lexiconUndoStack.popLast() else { return }
        store.replaceEntries(item.previousEntries)
        if let rules = item.previousAssociations { store.replaceAssociations(rules) }
        syncFromStore()
        updateSandboxLiveAssociations()
        showBanner(uiText("已撤销：\(item.label)"))
    }

    func saveEntry(_ entry: LexiconEntry) {
        let existed = store.entries.contains { $0.id == entry.id }
        pushLexiconUndo(existed ? uiText("编辑「\(entry.term)」") : uiText("新增「\(entry.term)」"))
        store.upsertEntry(entry)
        syncFromStore()
        updateSandboxLiveAssociations()
        showBanner(existed ? uiText("已更新词条「\(entry.term)」") : uiText("已添加词条「\(entry.term)」"))
    }

    func deleteEntry(id: UUID) {
        guard let target = store.entries.first(where: { $0.id == id }) else { return }
        pushLexiconUndo(uiText("删除「\(target.term)」"))
        store.deleteEntry(id: id)
        syncFromStore()
        updateSandboxLiveAssociations()
        showBanner(uiText("已删除词条「\(target.term)」（可点击撤销）"))
    }

    func toggleEntryEnabled(id: UUID) {
        guard let target = store.entries.first(where: { $0.id == id }) else { return }
        pushLexiconUndo(target.enabled ? uiText("停用「\(target.term)」") : uiText("启用「\(target.term)」"))
        store.toggleEntryEnabled(id: id)
        syncFromStore()
        updateSandboxLiveAssociations()
    }

    func toggleEntryPinned(id: UUID) {
        guard let target = store.entries.first(where: { $0.id == id }) else { return }
        pushLexiconUndo(target.pinned ? uiText("取消置顶「\(target.term)」") : uiText("置顶「\(target.term)」"))
        store.toggleEntryPinned(id: id)
        syncFromStore()
    }

    func applyImportPreview(_ preview: ImportPreviewResult, skipConflicts: Bool, mergeExisting: Bool) {
        let before = store.entries
        let res = store.applyImportPreview(preview, skipConflicts: skipConflicts, mergeExisting: mergeExisting)
        guard res.added + res.merged > 0 else {
            showBanner(store.lastPersistenceError ?? uiText("没有可导入的词条"))
            return
        }
        pushLexiconUndo(uiText("批量导入词库"), previous: before)
        syncFromStore()
        updateSandboxLiveAssociations()
        showBanner(uiText("导入完成：新增 \(res.added) 条、合并 \(res.merged) 条、跳过 \(res.skipped) 条（可撤销）"))
    }

    func saveAssociation(_ rule: AssociationRule) {
        store.upsertAssociation(rule)
        syncFromStore()
        updateSandboxLiveAssociations()
    }

    func deleteAssociation(id: UUID) {
        store.deleteAssociation(id: id)
        syncFromStore()
        updateSandboxLiveAssociations()
    }

    func toggleAssociationEnabled(id: UUID) {
        store.toggleAssociationEnabled(id: id)
        syncFromStore()
        updateSandboxLiveAssociations()
    }

    func resetDefaultLexicon() {
        pushLexiconUndo(uiText("恢复默认词库"), includeAssociations: true)
        store.resetDefaults()
        syncFromStore()
        updateSandboxLiveAssociations()
        showBanner(uiText("已恢复默认内置词库与联想规则（可撤销）"))
    }

    @discardableResult
    func copyText(_ text: String) -> Bool {
        let copied = injector.copyToClipboard(text)
        showBanner(copied ? uiText("已复制到剪贴板") : uiText("剪贴板写入失败，请重试"))
        return copied
    }

    func clearHistory() {
        store.clearHistory()
        syncFromStore()
        showBanner(uiText("已清空历史记录"))
    }

    private func showCandidateWarning(_ message: String) {
        showBanner(message)
        candidateWarning = message
    }

    func showBanner(_ message: String) {
        candidateWarning = nil
        bannerDismissTask?.cancel()
        statusBanner = message
        bannerDismissTask = Task {
            try? await Task.sleep(nanoseconds: 3_600_000_000)
            if !Task.isCancelled {
                statusBanner = nil
                candidateWarning = nil
            }
        }
    }

    // MARK: - Hotkeys & Local IME Keyboard Navigation

    private func setupHotkeys() {
        hotkeyManager.onToggle = { [weak self] in
            self?.toggleRecording(inSandbox: false)
        }
        hotkeyManager.onHoldStart = { [weak self] in
            self?.startRecording(inSandbox: false)
        }
        hotkeyManager.onHoldEnd = { [weak self] in
            self?.stopRecordingAndTranscribe()
        }
        hotkeyRegistrationFailed = !hotkeyManager.configure(preset: settings.hotkeyPreset)
    }

    private func setupLocalKeyMonitor() {
        localKeyMonitor = NSEvent.addLocalMonitorForEvents(matching: .keyDown) { [weak self] event in
            guard let self else { return event }
            let mods = event.modifierFlags.intersection([.command, .option, .control, .shift])
            guard self.hudController?.isKeyWindow == true,
                  let window = event.window, window === NSApp.keyWindow else { return event }
            let responder = window.firstResponder
            if let editor = responder as? NSTextInputClient, editor.hasMarkedText() { return event }
            let isEditingText = (responder is NSTextView)

            switch self.hudMode {
            case .recording, .transcribing:
                if event.keyCode == 53 { // Escape
                    self.dismissHUD()
                    return nil
                }
            case .candidates:
                if event.keyCode == 53 { // Escape
                    self.dismissHUD()
                    return nil
                }
                if mods == [.command] && event.keyCode == 36 { // ⌘Return commits even while editing inline
                    self.commitCurrentResult()
                    return nil
                }
                if !isEditingText && mods.isEmpty {
                    if event.keyCode == 36 { // Return
                        self.commitCurrentResult()
                        return nil
                    }
                    if event.keyCode == 48 { // Tab cycles scene
                        self.cycleCandidateScene()
                        return nil
                    }
                }
            case .focusMismatch, .error:
                if event.keyCode == 53 {
                    self.dismissHUD()
                    return nil
                }
            default:
                break
            }
            return event
        }
    }
}
