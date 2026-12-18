import Foundation

@MainActor
public final class DictationPipeline {
    public let store: LexiconStore
    private let secretResolver: ASRSecretResolver?
    private let secretPresenceResolver: ASRSecretPresenceResolver?
    private let session: URLSession
    /// Runtime registration in this login session. Never rewrite the user's chosen endpoint.
    public var localAgentEnabled = false

    public init(
        store: LexiconStore,
        secretResolver: ASRSecretResolver? = nil,
        secretPresenceResolver: ASRSecretPresenceResolver? = nil,
        session: URLSession = .shared
    ) {
        self.store = store
        self.secretResolver = secretResolver
        self.secretPresenceResolver = secretPresenceResolver
        self.session = session
    }

    public func resolveCredentials(for mode: ASREngineMode, config: CloudASRConfig? = nil, metadataOnly: Bool = false) -> ResolvedCloudCredentials {
        let cfg = config ?? store.settings.cloudConfig(for: mode)
        guard store.settings.credentialMatchesEndpoint(for: mode, config: cfg) else {
            return ResolvedCloudCredentials(missingHint: uiText("请为当前自定义接口单独保存密钥"))
        }
        let needsPair = mode == .volcengineDoubao && cfg.volcAuthMode == .appKeyPair
        switch cfg.credentialMode {
        case .environment:
            let pName = cfg.apiKeyEnvVar.trimmingCharacters(in: .whitespacesAndNewlines)
            let sName = cfg.secondaryKeyEnvVar.trimmingCharacters(in: .whitespacesAndNewlines)
            let env = ProcessInfo.processInfo.environment
            let p = pName.isEmpty ? nil : env[pName]
            let s = !needsPair || sName.isEmpty ? nil : env[sName]
            let hasP = !(p?.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty ?? true)
            let hasS = !(s?.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty ?? true)
            return ResolvedCloudCredentials(
                primary: metadataOnly ? nil : p,
                secondary: metadataOnly ? nil : s,
                hasPrimary: hasP,
                hasSecondary: hasS,
                sourceLabel: pName.isEmpty ? uiText("环境变量") : uiText("环境变量 \(pName)"),
                missingHint: pName.isEmpty ? uiText("请填写环境变量名") : uiText("未检测到环境变量 \(pName)")
            )
        case .keychain, .sessionOnly:
            if metadataOnly {
                guard let presence = secretPresenceResolver else { return ResolvedCloudCredentials() }
                return ResolvedCloudCredentials(
                    primary: nil,
                    secondary: nil,
                    hasPrimary: presence(mode, .primary, cfg.credentialMode),
                    hasSecondary: needsPair && presence(mode, .secondary, cfg.credentialMode),
                    sourceLabel: cfg.credentialMode.title,
                    missingHint: uiText("请在「识别与润色」中粘贴并保存 API Key")
                )
            }
            guard let resolver = secretResolver else {
                let fallbackEnv = cfg.apiKeyEnvVar.isEmpty ? uiText("对应 API Key") : cfg.apiKeyEnvVar
                return ResolvedCloudCredentials(
                    primary: nil,
                    secondary: nil,
                    hasPrimary: false,
                    hasSecondary: false,
                    sourceLabel: cfg.credentialMode.title,
                    missingHint: uiText("当前环境无法读取应用密钥库，请在设置中切换为环境变量 \(fallbackEnv)")
                )
            }
            return ResolvedCloudCredentials(
                primary: resolver(mode, .primary, cfg.credentialMode),
                secondary: needsPair ? resolver(mode, .secondary, cfg.credentialMode) : nil,
                sourceLabel: cfg.credentialMode.title,
                missingHint: uiText("请在「识别与润色」中粘贴并保存 API Key")
            )
        }
    }

    public func makeASRClient(for bundleID: String? = nil, modeOverride: ASREngineMode? = nil, metadataOnly: Bool = false) -> ASRTranscribing {
        let s = store.settings
        let mode = bundleID.map { isPrivateApp(bundleID: $0) } == true ? .localQwenHTTP : (modeOverride ?? s.asrMode)
        func localClient() -> LocalQwenASRClient {
            LocalQwenASRClient(baseURLString: s.localQwenURL, timeoutSeconds: s.asrTimeoutSeconds, session: session,
                               localAgentEnabled: localAgentEnabled)
        }
        if mode == .localQwenHTTP {
            return localClient()
        }
        let cfg = s.cloudConfig(for: mode)
        let allowed = s.isUploadConsented(for: mode)
        let localCustom = mode == .openAICompatibleCloud && URL(string: cfg.endpoint.trimmingCharacters(in: .whitespacesAndNewlines)).map(EngineEndpoint.loopback) == true
        let creds = allowed && mode.acceptsEndpoint(cfg.endpoint) && !localCustom
            ? resolveCredentials(for: mode, config: cfg, metadataOnly: metadataOnly)
            : ResolvedCloudCredentials()

        switch mode {
        case .localQwenHTTP:
            return localClient()
        case .aliyunQwen:
            return AliyunQwenASRClient(
                endpoint: cfg.endpoint,
                model: cfg.model,
                language: cfg.language,
                enableITN: cfg.enableITN,
                credentials: creds,
                allowExternalUpload: allowed,
                timeoutSeconds: s.asrTimeoutSeconds,
                session: session
            )
        case .volcengineDoubao:
            return VolcengineDoubaoASRClient(
                endpoint: cfg.endpoint,
                resourceID: cfg.resourceID,
                authMode: cfg.volcAuthMode,
                enableITN: cfg.enableITN,
                language: cfg.language,
                credentials: creds,
                allowExternalUpload: allowed,
                timeoutSeconds: s.asrTimeoutSeconds,
                session: session
            )
        case .googleGemini:
            return GoogleGeminiASRClient(
                endpointTemplate: cfg.endpoint,
                model: cfg.model,
                language: cfg.language,
                credentials: creds,
                allowExternalUpload: allowed,
                timeoutSeconds: s.asrTimeoutSeconds,
                session: session
            )
        case .googleCloudSTT:
            return GoogleCloudSTTASRClient(
                endpoint: cfg.endpoint,
                model: cfg.model,
                language: cfg.language,
                credentials: creds,
                allowExternalUpload: allowed,
                timeoutSeconds: s.asrTimeoutSeconds,
                session: session
            )
        case .deepgram:
            return DeepgramASRClient(
                endpoint: cfg.endpoint,
                model: cfg.model,
                language: cfg.language,
                smartFormat: cfg.enableITN,
                credentials: creds,
                allowExternalUpload: allowed,
                timeoutSeconds: s.asrTimeoutSeconds,
                session: session
            )
        case .openai, .groq:
            return OpenAICompatibleASRClient(
                endpoint: cfg.endpoint,
                model: cfg.model,
                apiKeyEnvVar: cfg.apiKeyEnvVar,
                allowExternalUpload: allowed,
                timeoutSeconds: s.asrTimeoutSeconds,
                session: session,
                providerTitle: mode.shortTitle,
                defaultLanguage: cfg.language,
                credentials: creds,
                allowLoopbackWithoutKey: false,
                fixedProvider: mode
            )
        case .openAICompatibleCloud:
            return OpenAICompatibleASRClient(
                endpoint: cfg.endpoint,
                model: cfg.model,
                apiKeyEnvVar: cfg.apiKeyEnvVar,
                allowExternalUpload: allowed,
                timeoutSeconds: s.asrTimeoutSeconds,
                session: session,
                providerTitle: mode.shortTitle,
                defaultLanguage: cfg.language,
                credentials: creds,
                allowLoopbackWithoutKey: true
            )
        }
    }

    public func makeRewriter() -> TextRewriting {
        switch store.settings.rewriteMode {
        case .localRules:
            return LocalRuleRewriter()
        case .openAICompatibleLLM:
            return OpenAICompatibleRewriter(settings: store.settings)
        }
    }

    public func isPrivateApp(bundleID: String) -> Bool {
        store.settings.privateAppBundleIDs.contains { $0.caseInsensitiveCompare(bundleID) == .orderedSame }
    }

    public func processAudioFile(
        url: URL,
        audioDurationMs: Int = 0,
        activeAppName: String = uiText("沙盒试写区"),
        activeBundleID: String = "local.qingyu.sandbox",
        target: FocusTarget? = nil,
        sceneOverride: SceneMode? = nil
    ) async throws -> CandidateSession {
        try Task.checkCancellation()
        let effectiveBundleID = target?.bundleID ?? activeBundleID
        let client = makeASRClient(for: effectiveBundleID)
        let initialSettings = store.settings
        // The external upload toggle covers audio only, not the personal dictionary.
        let hints = client is LocalQwenASRClient ? store.contextHints(limit: 40) : []
        let asr = try await client.transcribe(
            audioFileURL: url,
            contextHints: hints,
            language: client is LocalQwenASRClient ? "zh" : nil
        )
        try Task.checkCancellation()
        return await buildSession(
            rawText: asr.text,
            audioDurationMs: audioDurationMs,
            asrLatencyMs: asr.latencyMs,
            asrEngineLabel: asr.engineLabel,
            engineLocation: asr.location,
            activeAppName: activeAppName,
            activeBundleID: effectiveBundleID,
            target: target,
            sceneOverride: sceneOverride,
            localRulesOnly: initialSettings != store.settings
        )
    }

    public func buildSession(
        rawText: String,
        audioDurationMs: Int = 0,
        asrLatencyMs: Int = 0,
        asrEngineLabel: String = uiText("本地模拟"),
        engineLocation: EngineLocation = .simulated,
        activeAppName: String = uiText("沙盒试写区"),
        activeBundleID: String = "local.qingyu.sandbox",
        target: FocusTarget? = nil,
        sceneOverride: SceneMode? = nil,
        localRulesOnly: Bool = false
    ) async -> CandidateSession {
        let activeBundleID = target?.bundleID ?? activeBundleID
        let settings = store.settings
        let requestedScene = sceneOverride ?? settings.defaultScene
        let effectiveScene: SceneMode = (requestedScene == .auto)
            ? AppSceneDetector.detect(bundleID: activeBundleID, appName: activeAppName)
            : requestedScene
        let privateApp = isPrivateApp(bundleID: activeBundleID)

        let start = Date()
        var externalText: String?
        var rewriteLabel = uiText("本地安全规则")

        if !Task.isCancelled && !localRulesOnly && !privateApp && settings.rewriteMode == .openAICompatibleLLM {
            let rewriter = makeRewriter()
            do {
                if let res = try await rewriter.rewrite(
                    rawText: rawText,
                    scene: effectiveScene,
                    contextHints: [],
                    activeBundleID: activeBundleID
                ) {
                    if res.bypassedForPrivacy {
                        rewriteLabel = res.engineLabel
                    } else if !res.text.isEmpty {
                        externalText = res.text
                        rewriteLabel = res.engineLabel
                    }
                }
            } catch {
                rewriteLabel = uiText("本地规则（外置润色降级）")
            }
        }

        // Snapshot the mutable store on its owning actor. CPU work runs off the UI thread.
        let entries = store.entries
        let rules = store.associations
        let history = privateApp ? [] : store.history
        let (formatted, associations) = await Task.detached(priority: .userInitiated) { [externalText] in
            let formatted = ChineseFormatter.format(
                rawText: rawText,
                scene: effectiveScene,
                settings: settings,
                entries: entries,
                externalPolishedText: externalText
            )

            let associations = settings.enableAssociations
                ? ChineseFormatter.predictAssociations(
                    for: formatted.primaryText,
                    rules: rules,
                    entries: entries,
                    history: history,
                    limit: settings.maxAssociations
                )
                : []

            return (formatted, associations)
        }.value
        let polishMs = max(1, Int(Date().timeIntervalSince(start) * 1000))

        return CandidateSession(
            rawText: rawText,
            editedText: formatted.primaryText,
            primaryStyle: formatted.primaryStyle,
            hasManualEdits: false,
            audioDurationMs: audioDurationMs,
            asrLatencyMs: asrLatencyMs,
            polishLatencyMs: polishMs,
            scene: effectiveScene,
            activeAppName: activeAppName,
            activeBundleID: activeBundleID,
            target: target,
            isPrivateApp: privateApp,
            candidates: formatted.candidates,
            edits: formatted.edits,
            diffSegments: formatted.diffSegments,
            appliedReplacements: formatted.appliedReplacements,
            corrections: formatted.corrections,
            associations: associations,
            selectedIndex: formatted.recommendedIndex,
            asrEngineLabel: asrEngineLabel,
            engineLocation: engineLocation,
            rewriteEngineLabel: rewriteLabel
        )
    }

    public func rebuildSession(_ session: CandidateSession, forScene newScene: SceneMode) async -> CandidateSession {
        await buildSession(
            rawText: session.rawText,
            audioDurationMs: session.audioDurationMs,
            asrLatencyMs: session.asrLatencyMs,
            asrEngineLabel: session.asrEngineLabel,
            engineLocation: session.engineLocation,
            activeAppName: session.activeAppName,
            activeBundleID: session.activeBundleID,
            target: session.target,
            sceneOverride: newScene
        )
    }
}
