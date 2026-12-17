import Foundation
import Darwin

// A redirect could forward the local path, transcript, or upload to another origin.
final class NoRedirectDelegate: NSObject, URLSessionTaskDelegate {
    func urlSession(_ session: URLSession, task: URLSessionTask,
                    willPerformHTTPRedirection response: HTTPURLResponse,
                    newRequest request: URLRequest, completionHandler: @escaping @Sendable (URLRequest?) -> Void) {
        completionHandler(nil)
    }
}

enum EngineEndpoint {
    static func loopback(_ url: URL) -> Bool {
        ["127.0.0.1", "localhost", "::1", "[::1]"].contains(url.host?.lowercased() ?? "")
    }

    static func allowed(_ url: URL) -> Bool {
        guard let host = url.host, !host.isEmpty, url.user == nil, url.password == nil else { return false }
        if loopback(url) { return ["http", "https"].contains(url.scheme?.lowercased() ?? "") }
        // Refuse alternate localhost spellings rather than treating them as keyed HTTPS targets.
        let name = host.lowercased().trimmingCharacters(in: CharacterSet(charactersIn: "[]."))
        if name == "localhost" || name.hasSuffix(".localhost") { return false }
        var v4 = in_addr()
        if inet_aton(name, &v4) == 1, UInt32(bigEndian: v4.s_addr) >> 24 == 127 { return false }
        var v6 = in6_addr()
        if inet_pton(AF_INET6, name, &v6) == 1 {
            let bytes = withUnsafeBytes(of: v6) { Array($0) }
            if bytes.dropLast().allSatisfy({ $0 == 0 }) && bytes.last == 1 { return false }
            if bytes.prefix(10).allSatisfy({ $0 == 0 }), bytes[10] == 255, bytes[11] == 255, bytes[12] == 127 { return false }
        }
        return url.scheme?.lowercased() == "https"
    }
}

extension ASREngineMode {
    /// Validate the configured template before substituting the Gemini model or adding Deepgram options.
    public func acceptsEndpoint(_ endpoint: String) -> Bool {
        let raw = endpoint.trimmingCharacters(in: .whitespacesAndNewlines)
        if self == .openAICompatibleCloud || self == .localQwenHTTP {
            guard let url = URL(string: raw), EngineEndpoint.allowed(url),
                  url.query == nil, url.fragment == nil else { return false }
            return self == .openAICompatibleCloud || EngineEndpoint.loopback(url)
        }
        if self == .aliyunQwen && raw == "https://dashscope-intl.aliyuncs.com/compatible-mode/v1/chat/completions" {
            return true
        }
        return raw == defaultConfig.endpoint
    }
}

public struct ASRResult: Equatable, Sendable {
    public let text: String
    public let latencyMs: Int
    public let engineLabel: String
    public let location: EngineLocation

    public init(text: String, latencyMs: Int, engineLabel: String, location: EngineLocation = .local) {
        self.text = text
        self.latencyMs = latencyMs
        self.engineLabel = engineLabel
        self.location = location
    }
}

public typealias ASRSecretResolver = @Sendable (_ mode: ASREngineMode, _ slot: SecretSlot, _ storage: CredentialStorageMode) -> String?
public typealias ASRSecretPresenceResolver = @Sendable (_ mode: ASREngineMode, _ slot: SecretSlot, _ storage: CredentialStorageMode) -> Bool

public struct ResolvedCloudCredentials: Sendable {
    public let primary: String?
    public let secondary: String?
    public let hasPrimary: Bool
    public let hasSecondary: Bool
    public let sourceLabel: String
    public let missingHint: String

    public init(
        primary: String? = nil,
        secondary: String? = nil,
        hasPrimary: Bool? = nil,
        hasSecondary: Bool? = nil,
        sourceLabel: String = "未配置",
        missingHint: String = "请在「识别与润色」中粘贴 API Key"
    ) {
        let p = primary?.trimmingCharacters(in: .whitespacesAndNewlines)
        let s = secondary?.trimmingCharacters(in: .whitespacesAndNewlines)
        let cleanP = (p?.isEmpty == false) ? p : nil
        let cleanS = (s?.isEmpty == false) ? s : nil
        self.primary = cleanP
        self.secondary = cleanS
        self.hasPrimary = hasPrimary ?? (cleanP != nil)
        self.hasSecondary = hasSecondary ?? (cleanS != nil)
        self.sourceLabel = sourceLabel
        self.missingHint = missingHint
    }
}

public enum ASRError: LocalizedError, Equatable {
    case invalidEndpoint(String)
    case nonLoopbackLocalEndpoint(String)
    case missingAudioFile(String)
    case audioTooLarge(Int, Int)
    case emptyTranscript
    case externalUploadDisabled
    case missingAPIKeyEnv(String)
    case missingAPIKey(provider: String, hint: String)
    case serviceUnavailable(String)
    case timeout(Double)
    case serverError(Int, String)
    case invalidResponse

    public var errorDescription: String? {
        switch self {
        case .invalidEndpoint:
            return "识别接口地址无效，请恢复默认接口或检查自定义地址"
        case .nonLoopbackLocalEndpoint(let host):
            return "本地模式仅允许访问回环地址（127.0.0.1 / localhost），已拒绝：\(host)"
        case .missingAudioFile(let path):
            return "找不到音频文件：\(path)"
        case .audioTooLarge(let actualMB, let maxMB):
            return "音频文件过大（约 \(actualMB) MB，单次上限 \(maxMB) MB），请分段后再转写"
        case .emptyTranscript:
            return "未检测到清晰语音，请靠近麦克风重试"
        case .externalUploadDisabled:
            return "安全保护已生效：尚未开启向该在线服务发送音频的授权"
        case .missingAPIKeyEnv(let name):
            return "未在环境变量中找到 API Key：\(name)（本应用不保存明文密钥）"
        case .missingAPIKey(let provider, let hint):
            return "尚未配置「\(provider)」的 API Key：\(hint)"
        case .serviceUnavailable(let detail):
            return "识别服务不可用：\(detail)"
        case .timeout(let sec):
            return "识别请求超时（超过 \(Int(sec)) 秒），录音已暂存可重试"
        case .serverError(let code, let body):
            return "识别服务返回错误（状态 \(code)）：\(body)"
        case .invalidResponse:
            return "识别服务返回了无法解析的响应"
        }
    }
}

public protocol ASRTranscribing: Sendable {
    var displayName: String { get }
    var engineLocation: EngineLocation { get }
    func checkHealth() async -> EngineHealth
    func transcribe(audioFileURL: URL, contextHints: [String], language: String?) async throws -> ASRResult
}

/// Read-only HTTP client for the existing loopback Qwen3-ASR 0.6B service (default 127.0.0.1:8412).
/// Never modifies the server or sends audio outside localhost.
public final class LocalQwenASRClient: ASRTranscribing {
    public let baseURLString: String
    public let timeoutSeconds: Double
    private let session: URLSession

    public var displayName: String { "本机 Qwen3-ASR 0.6B" }
    public var engineLocation: EngineLocation { .local }

    public init(baseURLString: String = "http://127.0.0.1:8412", timeoutSeconds: Double = 25, session: URLSession = .shared) {
        self.baseURLString = baseURLString.trimmingCharacters(in: .whitespacesAndNewlines)
        self.timeoutSeconds = max(3, timeoutSeconds)
        self.session = session
    }

    private func validatedBaseURL() throws -> URL {
        guard let url = URL(string: baseURLString), let host = url.host?.lowercased() else {
            throw ASRError.invalidEndpoint(baseURLString)
        }
        guard EngineEndpoint.loopback(url) else {
            throw ASRError.nonLoopbackLocalEndpoint(host)
        }
        guard EngineEndpoint.allowed(url), url.query == nil, url.fragment == nil else { throw ASRError.invalidEndpoint(baseURLString) }
        return url
    }

    public func checkHealth() async -> EngineHealth {
        let start = Date()
        do {
            let base = try validatedBaseURL()
            let healthURL = base.appendingPathComponent("health")
            var req = URLRequest(url: healthURL)
            req.timeoutInterval = min(5, timeoutSeconds)
            let (data, response) = try await session.data(for: req, delegate: NoRedirectDelegate())
            guard let http = response as? HTTPURLResponse else {
                return EngineHealth(isHealthy: false, location: .local, title: "连接异常", detail: "非 HTTP 响应")
            }
            let latency = Int(Date().timeIntervalSince(start) * 1000)
            if http.statusCode == 200 {
                if let obj = try? JSONSerialization.jsonObject(with: data) as? [String: Any],
                   let ok = obj["ok"] as? Bool, ok {
                    let modelPath = (obj["model"] as? String) ?? "Qwen3-ASR-0.6B"
                    let modelName = URL(fileURLWithPath: modelPath).lastPathComponent
                    return EngineHealth(
                        isHealthy: true,
                        location: .local,
                        title: "本机已就绪",
                        detail: "\(modelName) · \(base.host ?? "127.0.0.1"):\(base.port ?? 8412)",
                        latencyMs: latency
                    )
                }
                return EngineHealth(isHealthy: false, location: .local, title: "服务未就绪", detail: "健康检查未返回 ok=true", latencyMs: latency)
            }
            return EngineHealth(isHealthy: false, location: .local, title: "服务异常", detail: "HTTP \(http.statusCode)", latencyMs: latency)
        } catch let err as URLError {
            if err.code == .cannotConnectToHost || err.code == .cannotFindHost {
                return EngineHealth(isHealthy: false, location: .local, title: "服务未启动", detail: "无法连接 \(baseURLString)")
            }
            return EngineHealth(isHealthy: false, location: .local, title: "未连接", detail: err.localizedDescription)
        } catch {
            return EngineHealth(isHealthy: false, location: .local, title: "未连接", detail: error.localizedDescription)
        }
    }

    public func transcribe(audioFileURL: URL, contextHints: [String], language: String?) async throws -> ASRResult {
        let path = audioFileURL.standardizedFileURL.path
        guard FileManager.default.fileExists(atPath: path) else {
            throw ASRError.missingAudioFile(path)
        }

        let base = try validatedBaseURL()
        let url = base.appendingPathComponent("transcribe")
        var req = URLRequest(url: url)
        req.httpMethod = "POST"
        req.timeoutInterval = timeoutSeconds
        req.setValue("application/json", forHTTPHeaderField: "Content-Type")

        let payload: [String: String] = ["path": path]
        req.httpBody = try JSONSerialization.data(withJSONObject: payload)

        let start = Date()
        let data: Data
        let response: URLResponse
        do {
            (data, response) = try await session.data(for: req, delegate: NoRedirectDelegate())
        } catch let err as URLError {
            if err.code == .timedOut {
                throw ASRError.timeout(timeoutSeconds)
            }
            if err.code == .cannotConnectToHost || err.code == .networkConnectionLost || err.code == .cannotFindHost {
                throw ASRError.serviceUnavailable("无法连接 \(baseURLString)，请确认本机 Qwen3-ASR 服务正在运行")
            }
            throw err
        }
        let latency = Int(Date().timeIntervalSince(start) * 1000)

        guard let http = response as? HTTPURLResponse else {
            throw ASRError.invalidResponse
        }

        let body = String(data: data, encoding: .utf8)?.trimmingCharacters(in: .whitespacesAndNewlines) ?? ""
        if http.statusCode == 200 {
            guard !body.isEmpty else { throw ASRError.emptyTranscript }
            return ASRResult(text: body, latencyMs: latency, engineLabel: displayName, location: .local)
        }

        if body.lowercased().contains("empty transcript") {
            throw ASRError.emptyTranscript
        }
        throw ASRError.serverError(http.statusCode, body.isEmpty ? "无响应内容" : body)
    }
}

/// Guarded OpenAI-compatible audio transcription client (OpenAI, Groq, or custom compatible server).
/// Blocks external uploads unless explicitly consented and never sends API keys over plaintext loopback HTTP.
public final class OpenAICompatibleASRClient: ASRTranscribing {
    public let endpoint: String
    public let model: String
    public let apiKeyEnvVar: String
    public let allowExternalUpload: Bool
    public let timeoutSeconds: Double
    public let providerTitle: String
    public let defaultLanguage: String?
    private let fixedProvider: ASREngineMode?
    public let allowLoopbackWithoutKey: Bool
    private let credentials: ResolvedCloudCredentials?
    private let session: URLSession

    public var displayName: String {
        model.isEmpty ? providerTitle : "\(providerTitle) (\(model))"
    }
    public var engineLocation: EngineLocation {
        if allowLoopbackWithoutKey, let url = URL(string: endpoint), EngineEndpoint.loopback(url) {
            return .local
        }
        return .cloud
    }

    public init(
        endpoint: String,
        model: String,
        apiKeyEnvVar: String,
        allowExternalUpload: Bool,
        timeoutSeconds: Double = 25,
        session: URLSession = .shared,
        providerTitle: String = "在线 ASR",
        defaultLanguage: String? = nil,
        credentials: ResolvedCloudCredentials? = nil,
        allowLoopbackWithoutKey: Bool = false,
        fixedProvider: ASREngineMode? = nil
    ) {
        self.endpoint = endpoint.trimmingCharacters(in: .whitespacesAndNewlines)
        self.model = model.trimmingCharacters(in: .whitespacesAndNewlines)
        self.apiKeyEnvVar = apiKeyEnvVar.trimmingCharacters(in: .whitespacesAndNewlines)
        self.allowExternalUpload = allowExternalUpload
        self.timeoutSeconds = max(5, timeoutSeconds)
        self.session = session
        self.providerTitle = providerTitle
        let lang = defaultLanguage?.trimmingCharacters(in: .whitespacesAndNewlines)
        self.defaultLanguage = (lang?.isEmpty == false) ? lang : nil
        self.credentials = credentials
        self.allowLoopbackWithoutKey = allowLoopbackWithoutKey
        self.fixedProvider = fixedProvider
    }

    private func resolveKey() -> (key: String, hasKey: Bool, source: String, hint: String, legacyEnv: Bool) {
        if let credentials {
            return (credentials.primary ?? "", credentials.hasPrimary, credentials.sourceLabel, credentials.missingHint, false)
        }
        let val = ProcessInfo.processInfo.environment[apiKeyEnvVar]?.trimmingCharacters(in: .whitespacesAndNewlines) ?? ""
        return (val, !val.isEmpty, "环境变量 \(apiKeyEnvVar)", "未检测到环境变量 \(apiKeyEnvVar)", true)
    }

    public func checkHealth() async -> EngineHealth {
        guard (fixedProvider ?? .openAICompatibleCloud).acceptsEndpoint(endpoint), let url = URL(string: endpoint),
              (allowLoopbackWithoutKey || (!EngineEndpoint.loopback(url) && url.scheme?.lowercased() == "https")) else {
            let hint = allowLoopbackWithoutKey ? "请使用 HTTPS 接口地址（或回环 127.0.0.1）" : "请使用 HTTPS 接口地址"
            return EngineHealth(isHealthy: false, location: engineLocation, title: "地址无效", detail: hint)
        }
        if EngineEndpoint.loopback(url) && allowLoopbackWithoutKey {
            return EngineHealth(isHealthy: true, location: .local, title: "本机兼容待调用", detail: "\(url.host ?? "127.0.0.1") · \(model)")
        }
        guard allowExternalUpload else {
            return EngineHealth(isHealthy: false, location: .cloud, title: "外发已锁定", detail: "请开启「允许向 \(providerTitle) 上传音频」")
        }
        let resolved = resolveKey()
        if resolved.hasKey {
            return EngineHealth(isHealthy: true, location: .cloud, title: "云端待调用", detail: "\(resolved.source) · \(model)")
        }
        return EngineHealth(isHealthy: false, location: .cloud, title: "缺少密钥", detail: resolved.hint)
    }

    public func transcribe(audioFileURL: URL, contextHints: [String], language: String?) async throws -> ASRResult {
        guard (fixedProvider ?? .openAICompatibleCloud).acceptsEndpoint(endpoint), let url = URL(string: endpoint),
              (allowLoopbackWithoutKey || (!EngineEndpoint.loopback(url) && url.scheme?.lowercased() == "https")) else {
            if !allowExternalUpload {
                throw ASRError.externalUploadDisabled
            }
            throw ASRError.invalidEndpoint(endpoint)
        }
        let isLoopback = allowLoopbackWithoutKey && EngineEndpoint.loopback(url)
        if !isLoopback && !allowExternalUpload {
            throw ASRError.externalUploadDisabled
        }

        var key = ""
        if !isLoopback {
            let resolved = resolveKey()
            guard !resolved.key.isEmpty else {
                if resolved.legacyEnv { throw ASRError.missingAPIKeyEnv(apiKeyEnvVar) }
                throw ASRError.missingAPIKey(provider: providerTitle, hint: resolved.hint)
            }
            key = resolved.key
        }

        let audioData = try CloudASRSupport.readAudioData(at: audioFileURL)
        let (mime, format) = CloudASRSupport.mimeType(for: audioFileURL)
        let safeFilename = "audio." + format
        let boundary = "Boundary-\(UUID().uuidString)"
        var body = Data()

        func appendField(_ name: String, _ value: String) {
            body.append("--\(boundary)\r\n".data(using: .utf8)!)
            body.append("Content-Disposition: form-data; name=\"\(name)\"\r\n\r\n".data(using: .utf8)!)
            body.append("\(value)\r\n".data(using: .utf8)!)
        }

        appendField("model", model)
        let effectiveLang = (language?.isEmpty == false) ? language : defaultLanguage
        if let effectiveLang, !effectiveLang.isEmpty { appendField("language", effectiveLang) }
        if !contextHints.isEmpty {
            appendField("prompt", "常用词条：" + contextHints.prefix(30).joined(separator: "、"))
        }

        body.append("--\(boundary)\r\n".data(using: .utf8)!)
        body.append("Content-Disposition: form-data; name=\"file\"; filename=\"\(safeFilename)\"\r\n".data(using: .utf8)!)
        body.append("Content-Type: \(mime)\r\n\r\n".data(using: .utf8)!)
        body.append(audioData)
        body.append("\r\n--\(boundary)--\r\n".data(using: .utf8)!)

        var req = URLRequest(url: url)
        req.httpMethod = "POST"
        req.timeoutInterval = timeoutSeconds
        if !key.isEmpty {
            req.setValue("Bearer \(key)", forHTTPHeaderField: "Authorization")
        }
        req.setValue("multipart/form-data; boundary=\(boundary)", forHTTPHeaderField: "Content-Type")
        req.httpBody = body

        let (data, _, latency) = try await CloudASRSupport.perform(req, session: session, timeoutSeconds: timeoutSeconds, secrets: [key])
        if let obj = try? JSONSerialization.jsonObject(with: data) as? [String: Any],
           let text = obj["text"] as? String {
            let clean = text.trimmingCharacters(in: .whitespacesAndNewlines)
            guard !clean.isEmpty else { throw ASRError.emptyTranscript }
            return ASRResult(text: clean, latencyMs: latency, engineLabel: displayName, location: isLoopback ? .local : .cloud)
        }
        throw ASRError.invalidResponse
    }
}
