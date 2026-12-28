import Foundation

enum CloudASRSupport {
    static let maxAudioBytes = 25 * 1024 * 1024

    static func mimeType(for url: URL) -> (mime: String, format: String) {
        switch url.pathExtension.lowercased() {
        case "wav", "wave": return ("audio/wav", "wav")
        case "mp3": return ("audio/mpeg", "mp3")
        case "m4a", "mp4": return ("audio/mp4", "m4a")
        case "flac": return ("audio/flac", "flac")
        case "ogg", "opus": return ("audio/ogg", "ogg")
        case "webm": return ("audio/webm", "webm")
        case "aac": return ("audio/aac", "aac")
        default: return ("audio/wav", "wav")
        }
    }

    static func readAudioData(at url: URL) throws -> Data {
        guard url.isFileURL else { throw ASRError.invalidResponse }
        let path = url.standardizedFileURL.path
        guard FileManager.default.fileExists(atPath: path) else {
            throw ASRError.missingAudioFile(path)
        }
        if let attrs = try? FileManager.default.attributesOfItem(atPath: path),
           let size = (attrs[.size] as? NSNumber)?.intValue,
           size > maxAudioBytes {
            throw ASRError.audioTooLarge(max(1, size / (1024 * 1024)), maxAudioBytes / (1024 * 1024))
        }
        let data = try Data(contentsOf: url)
        if data.count > maxAudioBytes {
            throw ASRError.audioTooLarge(max(1, data.count / (1024 * 1024)), maxAudioBytes / (1024 * 1024))
        }
        return data
    }

    static func validatedHTTPSURL(_ raw: String, for mode: ASREngineMode) throws -> URL {
        let trimmed = raw.trimmingCharacters(in: .whitespacesAndNewlines)
        guard mode.acceptsEndpoint(trimmed), let url = URL(string: trimmed),
              EngineEndpoint.allowed(url),
              url.scheme?.lowercased() == "https",
              !EngineEndpoint.loopback(url) else {
            throw ASRError.invalidEndpoint(trimmed)
        }
        return url
    }

    static func sanitizeErrorText(_ raw: String, secrets: [String]) -> String {
        var text = raw
        for secret in secrets.sorted(by: { $0.count > $1.count }) where !secret.isEmpty {
            text = text.replacingOccurrences(of: secret, with: "[REDACTED]")
        }
        let collapsed = text
            .replacingOccurrences(of: "\r", with: " ")
            .replacingOccurrences(of: "\n", with: " ")
            .split(whereSeparator: { $0.isWhitespace })
            .joined(separator: " ")
        if collapsed.count <= 240 { return collapsed }
        return String(collapsed.prefix(240)) + "…"
    }

    static func perform(
        _ request: URLRequest,
        session: URLSession,
        timeoutSeconds: Double,
        secrets: [String]
    ) async throws -> (Data, HTTPURLResponse, Int) {
        let start = Date()
        let data: Data
        let response: URLResponse
        do {
            (data, response) = try await session.data(for: request, within: timeoutSeconds)
        } catch let err as URLError {
            if err.code == .timedOut { throw ASRError.timeout(timeoutSeconds) }
            throw ASRError.serviceUnavailable(sanitizeErrorText(err.localizedDescription, secrets: secrets))
        }
        let latency = Int(Date().timeIntervalSince(start) * 1000)
        guard let http = response as? HTTPURLResponse else {
            throw ASRError.invalidResponse
        }
        guard (200...299).contains(http.statusCode) else {
            let raw = String(data: data, encoding: .utf8) ?? ""
            throw ASRError.serverError(http.statusCode, sanitizeErrorText(raw.isEmpty ? uiText("无响应内容") : raw, secrets: secrets))
        }
        return (data, http, latency)
    }

    /// Reads basic RIFF/WAVE PCM16 metadata if present.
    static func parseWAVPCM16(_ data: Data) -> (sampleRate: Int, channels: Int)? {
        guard data.count >= 44 else { return nil }
        let riff = String(decoding: data[0..<4], as: Unicode.ASCII.self)
        let wave = String(decoding: data[8..<12], as: Unicode.ASCII.self)
        let fmt = String(decoding: data[12..<16], as: Unicode.ASCII.self)
        guard riff == "RIFF", wave == "WAVE", fmt == "fmt " else { return nil }
        let audioFormat = Int(data[20]) | (Int(data[21]) << 8)
        let channels = Int(data[22]) | (Int(data[23]) << 8)
        let sampleRate = Int(data[24]) | (Int(data[25]) << 8) | (Int(data[26]) << 16) | (Int(data[27]) << 24)
        let bitsPerSample = Int(data[34]) | (Int(data[35]) << 8)
        guard audioFormat == 1, bitsPerSample == 16, sampleRate >= 8000, sampleRate <= 48000, channels >= 1 else {
            return nil
        }
        return (sampleRate, channels)
    }
}

/// Qwen3-ASR uses Chat Completions. Qwen-Audio ASR uses the native DashScope HTTP API.
public final class AliyunQwenASRClient: ASRTranscribing {
    public let endpoint: String
    public let model: String
    public let defaultLanguage: String
    public let enableITN: Bool
    public let allowExternalUpload: Bool
    public let timeoutSeconds: Double
    private let credentials: ResolvedCloudCredentials
    private let session: URLSession

    public var displayName: String { uiText("阿里千问 (\(model))") }
    public var engineLocation: EngineLocation { .cloud }

    public init(
        endpoint: String,
        model: String = "qwen3-asr-flash",
        language: String = "",
        enableITN: Bool = true,
        credentials: ResolvedCloudCredentials,
        allowExternalUpload: Bool,
        timeoutSeconds: Double = 25,
        session: URLSession = .shared
    ) {
        self.endpoint = endpoint.trimmingCharacters(in: .whitespacesAndNewlines)
        self.model = model.trimmingCharacters(in: .whitespacesAndNewlines)
        self.defaultLanguage = language.trimmingCharacters(in: .whitespacesAndNewlines)
        self.enableITN = enableITN
        self.credentials = credentials
        self.allowExternalUpload = allowExternalUpload
        self.timeoutSeconds = max(5, timeoutSeconds)
        self.session = session
    }

    public static func usesNativeAPI(_ model: String) -> Bool {
        model.hasPrefix("qwen-audio-3.1-asr-flash") || model.hasPrefix("qwen-audio-3.0-asr-flash")
    }

    public static func requestURL(endpoint: String, model: String) throws -> URL {
        let base = try CloudASRSupport.validatedHTTPSURL(endpoint, for: .aliyunQwen)
        guard usesNativeAPI(model) else { return base }
        var parts = URLComponents(url: base, resolvingAgainstBaseURL: false)
        parts?.path = "/api/v1/services/aigc/multimodal-generation/generation"
        guard let url = parts?.url else { throw ASRError.invalidEndpoint(endpoint) }
        return url
    }

    public func checkHealth() async -> EngineHealth {
        guard (try? CloudASRSupport.validatedHTTPSURL(endpoint, for: .aliyunQwen)) != nil else {
            return EngineHealth(isHealthy: false, location: .cloud, title: uiText("地址无效"), detail: uiText("请使用阿里云百炼 HTTPS 接口地址"))
        }
        guard allowExternalUpload else {
            return EngineHealth(isHealthy: false, location: .cloud, title: uiText("外发已锁定"), detail: uiText("请开启「允许向阿里千问上传音频」"))
        }
        guard credentials.hasPrimary else {
            return EngineHealth(isHealthy: false, location: .cloud, title: uiText("缺少密钥"), detail: credentials.missingHint)
        }
        return EngineHealth(isHealthy: true, location: .cloud, title: uiText("云端待调用"), detail: "\(credentials.sourceLabel) · \(model)")
    }

    public func transcribe(audioFileURL: URL, contextHints: [String], language: String?) async throws -> ASRResult {
        guard allowExternalUpload else { throw ASRError.externalUploadDisabled }
        let url = try Self.requestURL(endpoint: endpoint, model: model)
        guard let key = credentials.primary else {
            throw ASRError.missingAPIKey(provider: uiText("阿里千问"), hint: credentials.missingHint)
        }
        let audioData = try CloudASRSupport.readAudioData(at: audioFileURL)
        let (mime, format) = CloudASRSupport.mimeType(for: audioFileURL)
        let dataURI = "data:\(mime);base64,\(audioData.base64EncodedString())"
        let lang = (language?.isEmpty == false) ? language! : defaultLanguage
        let native = Self.usesNativeAPI(model)
        var messages: [[String: Any]] = []
        if !contextHints.isEmpty {
            let hints = contextHints.prefix(40).joined(separator: " ")
            if native {
                messages.append(["role": "user", "content": [["type": "input_text", "text": hints]]])
            } else {
                messages.append(["role": "system", "content": hints])
            }
        }
        messages.append([
            "role": "user",
            "content": [["type": "input_audio", "input_audio": ["data": dataURI]]]
        ])
        let bodyObj: [String: Any]
        if native {
            var parameters: [String: Any] = ["format": format]
            if let wav = CloudASRSupport.parseWAVPCM16(audioData) {
                parameters["sample_rate"] = String(wav.sampleRate)
            }
            if !lang.isEmpty { parameters["language_hints"] = [lang] }
            bodyObj = ["model": model, "input": ["messages": messages], "parameters": parameters]
        } else {
            var options: [String: Any] = ["enable_itn": enableITN]
            if !lang.isEmpty { options["language"] = lang }
            bodyObj = ["model": model, "messages": messages, "stream": false, "asr_options": options]
        }

        var req = URLRequest(url: url)
        req.httpMethod = "POST"
        req.timeoutInterval = timeoutSeconds
        req.setValue("Bearer \(key)", forHTTPHeaderField: "Authorization")
        req.setValue("application/json", forHTTPHeaderField: "Content-Type")
        req.httpBody = try JSONSerialization.data(withJSONObject: bodyObj)

        let (data, _, latency) = try await CloudASRSupport.perform(req, session: session, timeoutSeconds: timeoutSeconds, secrets: [key])
        if native {
            guard let root = try JSONSerialization.jsonObject(with: data) as? [String: Any],
                  let output = root["output"] as? [String: Any] else { throw ASRError.invalidResponse }
            let segments = output["sentences"] as? [[String: Any]]
            let sentence = output["sentence"] as? [String: Any]
            let combined = segments?.compactMap { $0["text"] as? String }.joined() ?? ""
            let raw = combined.isEmpty ? (sentence?["text"] as? String ?? "") : combined
            let clean = raw.trimmingCharacters(in: .whitespacesAndNewlines)
            guard !clean.isEmpty else { throw ASRError.emptyTranscript }
            return ASRResult(text: clean, latencyMs: latency, engineLabel: displayName, location: .cloud)
        }
        if let json = try? JSONSerialization.jsonObject(with: data) as? [String: Any],
           let choices = json["choices"] as? [[String: Any]],
           let message = choices.first?["message"] as? [String: Any] {
            var extracted = ""
            if let str = message["content"] as? String {
                extracted = str
            } else if let parts = message["content"] as? [[String: Any]] {
                extracted = parts.compactMap { $0["text"] as? String }.joined()
            }
            let clean = extracted.trimmingCharacters(in: .whitespacesAndNewlines)
            guard !clean.isEmpty else { throw ASRError.emptyTranscript }
            return ASRResult(text: clean, latencyMs: latency, engineLabel: displayName, location: .cloud)
        }
        throw ASRError.invalidResponse
    }
}

/// Volcengine / ByteDance Doubao ASR v3 Flash (`recognize/flash`).
/// Supports both new-console single `X-Api-Key` and legacy `X-Api-App-Key` + `X-Api-Access-Key`.
public final class VolcengineDoubaoASRClient: ASRTranscribing {
    public let endpoint: String
    public let resourceID: String
    public let authMode: VolcengineAuthMode
    public let enableITN: Bool
    public let enableDDC: Bool
    public let allowExternalUpload: Bool
    public let timeoutSeconds: Double
    public let defaultLanguage: String
    private let credentials: ResolvedCloudCredentials
    private let session: URLSession

    public var displayName: String { uiText("火山豆包 (\(resourceID))") }
    public var engineLocation: EngineLocation { .cloud }

    public init(
        endpoint: String,
        resourceID: String = "volc.bigasr.auc_turbo",
        authMode: VolcengineAuthMode = .apiKey,
        enableITN: Bool = true,
        enableDDC: Bool = false,
        language: String = "",
        credentials: ResolvedCloudCredentials,
        allowExternalUpload: Bool,
        timeoutSeconds: Double = 25,
        session: URLSession = .shared
    ) {
        self.endpoint = endpoint.trimmingCharacters(in: .whitespacesAndNewlines)
        let rid = resourceID.trimmingCharacters(in: .whitespacesAndNewlines)
        self.resourceID = rid.isEmpty ? "volc.bigasr.auc_turbo" : rid
        self.authMode = authMode
        self.enableITN = enableITN
        self.enableDDC = enableDDC
        self.defaultLanguage = language.trimmingCharacters(in: .whitespacesAndNewlines)
        self.credentials = credentials
        self.allowExternalUpload = allowExternalUpload
        self.timeoutSeconds = max(5, timeoutSeconds)
        self.session = session
    }

    private func hasRequiredKeys() -> Bool {
        switch authMode {
        case .apiKey: return credentials.hasPrimary
        case .appKeyPair: return credentials.hasPrimary && credentials.hasSecondary
        }
    }

    public func checkHealth() async -> EngineHealth {
        guard (try? CloudASRSupport.validatedHTTPSURL(endpoint, for: .volcengineDoubao)) != nil else {
            return EngineHealth(isHealthy: false, location: .cloud, title: uiText("地址无效"), detail: uiText("请使用火山引擎 HTTPS 接口地址"))
        }
        guard allowExternalUpload else {
            return EngineHealth(isHealthy: false, location: .cloud, title: uiText("外发已锁定"), detail: uiText("请开启「允许向火山豆包上传音频」"))
        }
        guard hasRequiredKeys() else {
            let msg = authMode == .appKeyPair ? uiText("需同时填写 App ID 与 Access Token") : credentials.missingHint
            return EngineHealth(isHealthy: false, location: .cloud, title: uiText("缺少密钥"), detail: msg)
        }
        return EngineHealth(isHealthy: true, location: .cloud, title: uiText("云端待调用"), detail: "\(credentials.sourceLabel) · \(resourceID)")
    }

    public func transcribe(audioFileURL: URL, contextHints: [String], language: String?) async throws -> ASRResult {
        guard allowExternalUpload else { throw ASRError.externalUploadDisabled }
        let url = try CloudASRSupport.validatedHTTPSURL(endpoint, for: .volcengineDoubao)
        let secrets = [credentials.primary, credentials.secondary].compactMap { $0 }
        guard hasRequiredKeys(), let primary = credentials.primary else {
            let hint = authMode == .appKeyPair ? uiText("请填写 App ID 与 Access Token") : credentials.missingHint
            throw ASRError.missingAPIKey(provider: uiText("火山豆包"), hint: hint)
        }
        let audioData = try CloudASRSupport.readAudioData(at: audioFileURL)
        let (_, format) = CloudASRSupport.mimeType(for: audioFileURL)

        var audio = ["format": format, "data": audioData.base64EncodedString()]
        let lang = (language?.isEmpty == false) ? language! : defaultLanguage
        if !lang.isEmpty {
            let codes = ["zh": "zh-CN", "en": "en-US", "ja": "ja-JP", "ko": "ko-KR",
                         "fr": "fr-FR", "de": "de-DE", "es": "es-MX", "pt": "pt-BR"]
            audio["language"] = codes[lang.lowercased()] ?? lang
        }
        var requestObj: [String: Any] = [
            "model_name": "bigmodel",
            "enable_itn": enableITN,
            "enable_punc": true
        ]
        if enableDDC {
            requestObj["enable_ddc"] = true
        }
        let bodyObj: [String: Any] = [
            "user": ["uid": "qingyu-user"],
            "audio": audio,
            "request": requestObj
        ]

        var req = URLRequest(url: url)
        req.httpMethod = "POST"
        req.timeoutInterval = timeoutSeconds
        req.setValue("application/json", forHTTPHeaderField: "Content-Type")
        req.setValue(resourceID, forHTTPHeaderField: "X-Api-Resource-Id")
        req.setValue(UUID().uuidString, forHTTPHeaderField: "X-Api-Request-Id")
        req.setValue("-1", forHTTPHeaderField: "X-Api-Sequence")
        switch authMode {
        case .apiKey:
            req.setValue(primary, forHTTPHeaderField: "X-Api-Key")
        case .appKeyPair:
            guard let appID = credentials.secondary else {
                throw ASRError.missingAPIKey(provider: uiText("火山豆包"), hint: uiText("请填写 App ID"))
            }
            req.setValue(appID, forHTTPHeaderField: "X-Api-App-Key")
            req.setValue(primary, forHTTPHeaderField: "X-Api-Access-Key")
        }
        req.httpBody = try JSONSerialization.data(withJSONObject: bodyObj)

        let (data, http, latency) = try await CloudASRSupport.perform(req, session: session, timeoutSeconds: timeoutSeconds, secrets: secrets)
        guard let statusCode = http.value(forHTTPHeaderField: "X-Api-Status-Code"),
              !statusCode.isEmpty else { throw ASRError.invalidResponse }
        if statusCode == "20000003" { throw ASRError.emptyTranscript } // Documented as silent audio.
        if statusCode != "20000000" {
            let apiMsg = http.value(forHTTPHeaderField: "X-Api-Message") ?? (String(data: data, encoding: .utf8) ?? "")
            let numeric = Int(statusCode) ?? http.statusCode
            throw ASRError.serverError(numeric, CloudASRSupport.sanitizeErrorText(apiMsg.isEmpty ? "X-Api-Status-Code \(statusCode)" : apiMsg, secrets: secrets))
        }

        if let json = try? JSONSerialization.jsonObject(with: data) as? [String: Any],
           let result = json["result"] as? [String: Any] {
            var extracted = (result["text"] as? String) ?? ""
            if extracted.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty,
               let utterances = result["utterances"] as? [[String: Any]] {
                extracted = utterances.compactMap { $0["text"] as? String }.joined()
            }
            let clean = extracted.trimmingCharacters(in: .whitespacesAndNewlines)
            guard !clean.isEmpty else { throw ASRError.emptyTranscript }
            return ASRResult(text: clean, latencyMs: latency, engineLabel: displayName, location: .cloud)
        }
        throw ASRError.invalidResponse
    }
}

/// Google Gemini Audio transcription via `generateContent` using `x-goog-api-key` header (never in URL query).
public final class GoogleGeminiASRClient: ASRTranscribing {
    public let endpointTemplate: String
    public let model: String
    public let allowExternalUpload: Bool
    public let timeoutSeconds: Double
    public let defaultLanguage: String
    private let credentials: ResolvedCloudCredentials
    private let session: URLSession

    public var displayName: String { "Google Gemini (\(model))" }
    public var engineLocation: EngineLocation { .cloud }

    public init(
        endpointTemplate: String,
        model: String = "gemini-3.5-flash-lite",
        language: String = "",
        credentials: ResolvedCloudCredentials,
        allowExternalUpload: Bool,
        timeoutSeconds: Double = 25,
        session: URLSession = .shared
    ) {
        self.endpointTemplate = endpointTemplate.trimmingCharacters(in: .whitespacesAndNewlines)
        self.model = model.trimmingCharacters(in: .whitespacesAndNewlines)
        self.defaultLanguage = language.trimmingCharacters(in: .whitespacesAndNewlines)
        self.credentials = credentials
        self.allowExternalUpload = allowExternalUpload
        self.timeoutSeconds = max(5, timeoutSeconds)
        self.session = session
    }

    private func resolvedURL() throws -> URL {
        guard ASREngineMode.googleGemini.acceptsEndpoint(endpointTemplate),
              !model.isEmpty, !model.contains(".."),
              model.allSatisfy({ $0.isASCII && ($0.isLetter || $0.isNumber || "-_.".contains($0)) }),
              let url = URL(string: endpointTemplate.replacingOccurrences(of: "{model}", with: model)) else {
            throw ASRError.invalidEndpoint("Gemini")
        }
        return url
    }

    public func checkHealth() async -> EngineHealth {
        guard (try? resolvedURL()) != nil else {
            return EngineHealth(isHealthy: false, location: .cloud, title: uiText("地址或模型无效"), detail: uiText("请检查 HTTPS 地址与 Gemini 模型名"))
        }
        guard allowExternalUpload else {
            return EngineHealth(isHealthy: false, location: .cloud, title: uiText("外发已锁定"), detail: uiText("请开启「允许向 Google Gemini 上传音频」"))
        }
        guard credentials.hasPrimary else {
            return EngineHealth(isHealthy: false, location: .cloud, title: uiText("缺少密钥"), detail: credentials.missingHint)
        }
        return EngineHealth(isHealthy: true, location: .cloud, title: uiText("云端待调用"), detail: "\(credentials.sourceLabel) · \(model)")
    }

    public func transcribe(audioFileURL: URL, contextHints: [String], language: String?) async throws -> ASRResult {
        guard allowExternalUpload else { throw ASRError.externalUploadDisabled }
        let url = try resolvedURL()
        guard let key = credentials.primary else {
            throw ASRError.missingAPIKey(provider: "Google Gemini", hint: credentials.missingHint)
        }
        let audioData = try CloudASRSupport.readAudioData(at: audioFileURL)
        let (mime, _) = CloudASRSupport.mimeType(for: audioFileURL)

        var prompt = "按音频原语种逐字转写，混合语言也保持原样，不翻译。保留专有名词，不回答问题，不扩写或添加解释，只输出转写后的纯文本。"
        let lang = (language?.isEmpty == false) ? language! : defaultLanguage
        if !lang.isEmpty { prompt += "\n主要语种提示：\(lang)。" }
        if !contextHints.isEmpty {
            prompt += "\n可能出现的专有名词（仅供参考）：" + contextHints.prefix(40).joined(separator: "、")
        }

        let bodyObj: [String: Any] = [
            "contents": [[
                "parts": [
                    ["text": prompt],
                    ["inline_data": [
                        "mime_type": mime,
                        "data": audioData.base64EncodedString()
                    ]]
                ]
            ]],
            "generationConfig": [
                "temperature": 0.0
            ]
        ]

        var req = URLRequest(url: url)
        req.httpMethod = "POST"
        req.timeoutInterval = timeoutSeconds
        req.setValue("application/json", forHTTPHeaderField: "Content-Type")
        req.setValue(key, forHTTPHeaderField: "x-goog-api-key")
        req.httpBody = try JSONSerialization.data(withJSONObject: bodyObj)

        let (data, _, latency) = try await CloudASRSupport.perform(req, session: session, timeoutSeconds: timeoutSeconds, secrets: [key])
        if let json = try? JSONSerialization.jsonObject(with: data) as? [String: Any],
           let candidates = json["candidates"] as? [[String: Any]],
           let content = candidates.first?["content"] as? [String: Any],
           let parts = content["parts"] as? [[String: Any]] {
            let text = parts.filter { ($0["thought"] as? Bool) != true }
                .compactMap { $0["text"] as? String }.joined().trimmingCharacters(in: .whitespacesAndNewlines)
            guard !text.isEmpty else { throw ASRError.emptyTranscript }
            return ASRResult(text: text, latencyMs: latency, engineLabel: displayName, location: .cloud)
        }
        throw ASRError.invalidResponse
    }
}

/// Google Cloud Speech-to-Text v1 (`speech:recognize`) using `x-goog-api-key` header.
public final class GoogleCloudSTTASRClient: ASRTranscribing {
    public let endpoint: String
    public let model: String
    public let defaultLanguage: String
    public let allowExternalUpload: Bool
    public let timeoutSeconds: Double
    private let credentials: ResolvedCloudCredentials
    private let session: URLSession

    public var displayName: String { "Google Cloud STT" }
    public var engineLocation: EngineLocation { .cloud }

    public init(
        endpoint: String,
        model: String = "default",
        language: String = "cmn-Hans-CN",
        credentials: ResolvedCloudCredentials,
        allowExternalUpload: Bool,
        timeoutSeconds: Double = 25,
        session: URLSession = .shared
    ) {
        self.endpoint = endpoint.trimmingCharacters(in: .whitespacesAndNewlines)
        let m = model.trimmingCharacters(in: .whitespacesAndNewlines)
        self.model = m.isEmpty ? "default" : m
        let l = language.trimmingCharacters(in: .whitespacesAndNewlines)
        self.defaultLanguage = l.isEmpty ? "cmn-Hans-CN" : l
        self.credentials = credentials
        self.allowExternalUpload = allowExternalUpload
        self.timeoutSeconds = max(5, timeoutSeconds)
        self.session = session
    }

    public func checkHealth() async -> EngineHealth {
        guard let url = try? CloudASRSupport.validatedHTTPSURL(endpoint, for: .googleCloudSTT),
              !(url.query?.lowercased().contains("key=") ?? false) else {
            return EngineHealth(isHealthy: false, location: .cloud, title: uiText("地址无效"), detail: uiText("请使用 Google Cloud Speech HTTPS 地址（勿在 URL 中附带 key）"))
        }
        guard allowExternalUpload else {
            return EngineHealth(isHealthy: false, location: .cloud, title: uiText("外发已锁定"), detail: uiText("请开启「允许向 Google STT 上传音频」"))
        }
        guard credentials.hasPrimary else {
            return EngineHealth(isHealthy: false, location: .cloud, title: uiText("缺少密钥"), detail: credentials.missingHint)
        }
        return EngineHealth(isHealthy: true, location: .cloud, title: uiText("云端待调用"), detail: "\(credentials.sourceLabel) · \(defaultLanguage)")
    }

    public func transcribe(audioFileURL: URL, contextHints: [String], language: String?) async throws -> ASRResult {
        guard allowExternalUpload else { throw ASRError.externalUploadDisabled }
        let url = try CloudASRSupport.validatedHTTPSURL(endpoint, for: .googleCloudSTT)
        guard let key = credentials.primary else {
            throw ASRError.missingAPIKey(provider: "Google Cloud STT", hint: credentials.missingHint)
        }
        if let query = url.query?.lowercased(), query.contains("key=") {
            throw ASRError.invalidEndpoint(uiText("不允许在 URL 查询参数中传递 key"))
        }
        let audioData = try CloudASRSupport.readAudioData(at: audioFileURL)
        let lang = (language?.isEmpty == false) ? language! : defaultLanguage

        var config: [String: Any] = [
            "languageCode": lang,
            "enableAutomaticPunctuation": true
        ]
        if lang.lowercased() == "cmn-hans-cn" {
            config["alternativeLanguageCodes"] = ["en-US", "ja-JP"]
        } else if !lang.lowercased().hasPrefix("en") {
            config["alternativeLanguageCodes"] = ["en-US"]
        }
        if model != "default" {
            config["model"] = model
        }
        if let wav = CloudASRSupport.parseWAVPCM16(audioData) {
            config["encoding"] = "LINEAR16"
            config["sampleRateHertz"] = wav.sampleRate
            if wav.channels > 1 { config["audioChannelCount"] = wav.channels }
        } else {
            switch audioFileURL.pathExtension.lowercased() {
            case "flac": config["encoding"] = "FLAC"
            case "ogg", "opus": config["encoding"] = "OGG_OPUS"
            case "mp3": config["encoding"] = "MP3"
            default: config["encoding"] = "ENCODING_UNSPECIFIED"
            }
        }
        if !contextHints.isEmpty {
            config["speechContexts"] = [["phrases": Array(contextHints.prefix(50))]]
        }

        let bodyObj: [String: Any] = [
            "config": config,
            "audio": ["content": audioData.base64EncodedString()]
        ]

        var req = URLRequest(url: url)
        req.httpMethod = "POST"
        req.timeoutInterval = timeoutSeconds
        req.setValue("application/json", forHTTPHeaderField: "Content-Type")
        req.setValue(key, forHTTPHeaderField: "x-goog-api-key")
        req.httpBody = try JSONSerialization.data(withJSONObject: bodyObj)

        let (data, _, latency) = try await CloudASRSupport.perform(req, session: session, timeoutSeconds: timeoutSeconds, secrets: [key])
        if let json = try? JSONSerialization.jsonObject(with: data) as? [String: Any] {
            let results = (json["results"] as? [[String: Any]]) ?? []
            let joined = results.compactMap { res -> String? in
                let alts = res["alternatives"] as? [[String: Any]]
                return alts?.first?["transcript"] as? String
            }.joined().trimmingCharacters(in: .whitespacesAndNewlines)
            guard !joined.isEmpty else { throw ASRError.emptyTranscript }
            return ASRResult(text: joined, latencyMs: latency, engineLabel: displayName, location: .cloud)
        }
        throw ASRError.invalidResponse
    }
}

/// Deepgram pre-recorded audio transcription (`/v1/listen`) using raw binary body & `Authorization: Token <key>`.
public final class DeepgramASRClient: ASRTranscribing {
    public let endpoint: String
    public let model: String
    public let defaultLanguage: String
    public let smartFormat: Bool
    public let allowExternalUpload: Bool
    public let timeoutSeconds: Double
    private let prefersSimplified: Bool
    private let credentials: ResolvedCloudCredentials
    private let session: URLSession

    public var displayName: String { "Deepgram (\(model))" }
    public var engineLocation: EngineLocation { .cloud }

    public init(
        endpoint: String,
        model: String = "nova-3",
        language: String = "multi",
        smartFormat: Bool = true,
        prefersSimplified: Bool = InterfaceLocalization.prefersSimplifiedChinese(),
        credentials: ResolvedCloudCredentials,
        allowExternalUpload: Bool,
        timeoutSeconds: Double = 25,
        session: URLSession = .shared
    ) {
        self.endpoint = endpoint.trimmingCharacters(in: .whitespacesAndNewlines)
        let m = model.trimmingCharacters(in: .whitespacesAndNewlines)
        self.model = m.isEmpty ? "nova-3" : m
        let l = language.trimmingCharacters(in: .whitespacesAndNewlines)
        self.defaultLanguage = l.isEmpty ? "multi" : l
        self.smartFormat = smartFormat
        self.prefersSimplified = prefersSimplified
        self.credentials = credentials
        self.allowExternalUpload = allowExternalUpload
        self.timeoutSeconds = max(5, timeoutSeconds)
        self.session = session
    }

    func resolvedURL(language: String?, hinted: Bool = true) throws -> URL {
        let base = try CloudASRSupport.validatedHTTPSURL(endpoint, for: .deepgram)
        guard var comps = URLComponents(url: base, resolvingAgainstBaseURL: false) else {
            throw ASRError.invalidEndpoint(endpoint)
        }
        var items = comps.queryItems ?? []
        let existing = Set(items.map(\.name))
        if !existing.contains("model") && !model.isEmpty {
            items.append(URLQueryItem(name: "model", value: model))
        }
        let lang = (language?.isEmpty == false) ? language! : defaultLanguage
        if !existing.contains("language") && !lang.isEmpty {
            items.append(URLQueryItem(name: "language", value: lang))
        }
        if !existing.contains("smart_format") && smartFormat {
            items.append(URLQueryItem(name: "smart_format", value: "true"))
        }
        // `multi` alone may write Mandarin in Traditional characters. A hint steers it without shutting out
        // other languages, which `language=zh-CN` would. Only the general Nova-3 model takes these hints.
        if hinted, prefersSimplified, !existing.contains("language_hint"),
           items.contains(where: { $0.name == "language" && $0.value?.lowercased() == "multi" }),
           items.contains(where: { $0.name == "model" && ["nova-3", "nova-3-general"].contains($0.value?.lowercased()) }) {
            items += ["zh-CN", "en"].map { URLQueryItem(name: "language_hint", value: $0) }
        }
        comps.queryItems = items.isEmpty ? nil : items
        guard let finalURL = comps.url, EngineEndpoint.allowed(finalURL) else {
            throw ASRError.invalidEndpoint(endpoint)
        }
        return finalURL
    }

    public func checkHealth() async -> EngineHealth {
        guard (try? resolvedURL(language: nil)) != nil else {
            return EngineHealth(isHealthy: false, location: .cloud, title: uiText("地址无效"), detail: uiText("请使用 Deepgram HTTPS 接口地址"))
        }
        guard allowExternalUpload else {
            return EngineHealth(isHealthy: false, location: .cloud, title: uiText("外发已锁定"), detail: uiText("请开启「允许向 Deepgram 上传音频」"))
        }
        guard credentials.hasPrimary else {
            return EngineHealth(isHealthy: false, location: .cloud, title: uiText("缺少密钥"), detail: credentials.missingHint)
        }
        return EngineHealth(isHealthy: true, location: .cloud, title: uiText("云端待调用"), detail: "\(credentials.sourceLabel) · \(model)")
    }

    public func transcribe(audioFileURL: URL, contextHints: [String], language: String?) async throws -> ASRResult {
        guard allowExternalUpload else { throw ASRError.externalUploadDisabled }
        let url = try resolvedURL(language: language)
        guard let key = credentials.primary else {
            throw ASRError.missingAPIKey(provider: "Deepgram", hint: credentials.missingHint)
        }
        let audioData = try CloudASRSupport.readAudioData(at: audioFileURL)
        let (mime, _) = CloudASRSupport.mimeType(for: audioFileURL)

        var req = URLRequest(url: url)
        req.httpMethod = "POST"
        req.timeoutInterval = timeoutSeconds
        req.setValue("Token \(key)", forHTTPHeaderField: "Authorization")
        req.setValue(mime, forHTTPHeaderField: "Content-Type")
        req.httpBody = audioData

        let (data, latency): (Data, Int)
        do {
            (data, _, latency) = try await CloudASRSupport.perform(req, session: session, timeoutSeconds: timeoutSeconds, secrets: [key])
        } catch ASRError.serverError(400, let message) {
            // A hint the service refuses must not cost the user the dictation.
            let plain = try resolvedURL(language: language, hinted: false)
            guard plain != url else { throw ASRError.serverError(400, message) }
            req.url = plain
            (data, _, latency) = try await CloudASRSupport.perform(req, session: session, timeoutSeconds: timeoutSeconds, secrets: [key])
        }
        if let json = try? JSONSerialization.jsonObject(with: data) as? [String: Any],
           let results = json["results"] as? [String: Any],
           let channels = results["channels"] as? [[String: Any]],
           let alternatives = channels.first?["alternatives"] as? [[String: Any]],
           let transcript = alternatives.first?["transcript"] as? String {
            let clean = transcript.trimmingCharacters(in: .whitespacesAndNewlines)
            guard !clean.isEmpty else { throw ASRError.emptyTranscript }
            return ASRResult(text: clean, latencyMs: latency, engineLabel: displayName, location: .cloud)
        }
        throw ASRError.invalidResponse
    }
}
