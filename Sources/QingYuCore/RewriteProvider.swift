import Foundation

public struct RewriteResult: Equatable, Sendable {
    public let text: String
    public let latencyMs: Int
    public let engineLabel: String
    public let bypassedForPrivacy: Bool

    public init(text: String, latencyMs: Int, engineLabel: String, bypassedForPrivacy: Bool = false) {
        self.text = text
        self.latencyMs = latencyMs
        self.engineLabel = engineLabel
        self.bypassedForPrivacy = bypassedForPrivacy
    }
}

public enum RewriteError: LocalizedError, Equatable {
    case externalPolishDisabled
    case missingAPIKeyEnv(String)
    case invalidEndpoint(String)
    case serverError(Int, String)
    case invalidResponse

    public var errorDescription: String? {
        switch self {
        case .externalPolishDisabled:
            return uiText("安全保护已生效：尚未开启「允许外部 LLM 文本润色」")
        case .missingAPIKeyEnv(let env):
            return uiText("未检测到润色 API 环境变量：\(env)")
        case .invalidEndpoint(let url):
            return uiText("无效的润色接口地址：\(url)")
        case .serverError(let code, let body):
            return uiText("润色服务返回错误（HTTP \(code)）：\(body)")
        case .invalidResponse:
            return uiText("润色服务返回了无法解析的响应")
        }
    }
}

public protocol TextRewriting: Sendable {
    func rewrite(
        rawText: String,
        scene: SceneMode,
        contextHints: [String],
        activeBundleID: String
    ) async throws -> RewriteResult?
}

public struct LocalRuleRewriter: TextRewriting {
    public init() {}

    public func rewrite(
        rawText: String,
        scene: SceneMode,
        contextHints: [String],
        activeBundleID: String
    ) async throws -> RewriteResult? {
        // Handled synchronously inside ChineseFormatter.
        return nil
    }
}

/// Optional text-only OpenAI-compatible rewriter (BYOK). Never sends audio, never stores secrets,
/// and automatically falls back to local rules when the foreground app is in `privateAppBundleIDs`.
public final class OpenAICompatibleRewriter: TextRewriting {
    public let settings: AppSettings
    private let session: URLSession

    public init(settings: AppSettings, session: URLSession = .shared) {
        self.settings = settings
        self.session = session
    }

    public func isBlockedByPrivacy(bundleID: String) -> Bool {
        settings.privateAppBundleIDs.contains { $0.caseInsensitiveCompare(bundleID) == .orderedSame }
    }

    public func rewrite(
        rawText: String,
        scene: SceneMode,
        contextHints: [String],
        activeBundleID: String
    ) async throws -> RewriteResult? {
        if isBlockedByPrivacy(bundleID: activeBundleID) {
            return RewriteResult(
                text: "",
                latencyMs: 0,
                engineLabel: uiText("本地规则（隐私应用自动降级）"),
                bypassedForPrivacy: true
            )
        }

        let endpoint = settings.remoteLLMEndpoint.trimmingCharacters(in: .whitespacesAndNewlines)
        guard let url = URL(string: endpoint), EngineEndpoint.allowed(url) else {
            throw RewriteError.invalidEndpoint(endpoint)
        }
        let isLoopback = EngineEndpoint.loopback(url)
        if !isLoopback && !settings.allowExternalTextPolish {
            throw RewriteError.externalPolishDisabled
        }

        let envName = settings.remoteLLMKeyEnvVar.trimmingCharacters(in: .whitespacesAndNewlines)
        let key = isLoopback ? "" : (ProcessInfo.processInfo.environment[envName]?.trimmingCharacters(in: .whitespacesAndNewlines) ?? "")
        if !isLoopback && key.isEmpty {
            throw RewriteError.missingAPIKeyEnv(envName)
        }

        let hintsLine = contextHints.isEmpty ? "" : "\n优先保留以下专有名词拼写：\(contextHints.prefix(30).joined(separator: "、"))。"
        let systemPrompt = """
        你是中文语音输入法的后台润色助手。请将用户的口语听写整理为自然、准确、可直接发送的中文：
        1. 去除“嗯、啊、那个、就是说”等无意义口水词和重复。
        2. 若用户中途改口（如“不对，是……”），只保留最终想表达的意思。
        3. 保留原意与全部关键事实，不要擅自扩写或回答用户的问题。
        4. 中英文之间保留合适空格，使用规范中文标点；若包含明显分点（第一/第二/第三），可整理为简洁列表。
        5. 当前场景：\(scene.promptTitle)（\(scene.promptSubtitle)）。\(hintsLine)
        只输出整理后的最终文本，不要加引号或解释。
        """

        let bodyObj: [String: Any] = [
            "model": settings.remoteLLMModel,
            "temperature": 0.1,
            "messages": [
                ["role": "system", "content": systemPrompt],
                ["role": "user", "content": rawText]
            ]
        ]

        var req = URLRequest(url: url)
        req.httpMethod = "POST"
        req.timeoutInterval = 12
        req.setValue("application/json", forHTTPHeaderField: "Content-Type")
        if !key.isEmpty {
            req.setValue("Bearer \(key)", forHTTPHeaderField: "Authorization")
        }
        req.httpBody = try JSONSerialization.data(withJSONObject: bodyObj)

        let start = Date()
        let (data, response) = try await session.data(for: req, delegate: NoRedirectDelegate())
        let latency = Int(Date().timeIntervalSince(start) * 1000)

        guard let http = response as? HTTPURLResponse else {
            throw RewriteError.invalidResponse
        }
        guard (200...299).contains(http.statusCode) else {
            let msg = String(data: data, encoding: .utf8) ?? ""
            throw RewriteError.serverError(http.statusCode, msg)
        }
        if let json = try? JSONSerialization.jsonObject(with: data) as? [String: Any],
           let choices = json["choices"] as? [[String: Any]],
           let first = choices.first,
           let message = first["message"] as? [String: Any],
           let content = message["content"] as? String {
            let clean = content.trimmingCharacters(in: .whitespacesAndNewlines)
            return RewriteResult(
                text: clean,
                latencyMs: latency,
                engineLabel: isLoopback ? uiText("本机 LLM (\(settings.remoteLLMModel))") : uiText("在线 LLM (\(settings.remoteLLMModel))")
            )
        }
        throw RewriteError.invalidResponse
    }
}
