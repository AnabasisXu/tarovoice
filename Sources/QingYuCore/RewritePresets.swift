import Foundation

public enum JSONValue: Codable, Equatable, Sendable {
    case string(String)
    case number(Double)
    case int(Int)
    case bool(Bool)
    case array([JSONValue])
    case object([String: JSONValue])
    case null

    public init(from decoder: Decoder) throws {
        let c = try decoder.singleValueContainer()
        if c.decodeNil() {
            self = .null
        } else if let b = try? c.decode(Bool.self) {
            self = .bool(b)
        } else if let i = try? c.decode(Int.self) {
            self = .int(i)
        } else if let d = try? c.decode(Double.self) {
            self = .number(d)
        } else if let s = try? c.decode(String.self) {
            self = .string(s)
        } else if let arr = try? c.decode([JSONValue].self) {
            self = .array(arr)
        } else if let obj = try? c.decode([String: JSONValue].self) {
            self = .object(obj)
        } else {
            throw DecodingError.dataCorruptedError(in: c, debugDescription: "Unsupported JSON value")
        }
    }

    public func encode(to encoder: Encoder) throws {
        var c = encoder.singleValueContainer()
        switch self {
        case .string(let s): try c.encode(s)
        case .int(let i): try c.encode(i)
        case .number(let d): try c.encode(d)
        case .bool(let b): try c.encode(b)
        case .array(let a): try c.encode(a)
        case .object(let o): try c.encode(o)
        case .null: try c.encodeNil()
        }
    }

    public func toFoundation() -> Any {
        switch self {
        case .string(let s): return s
        case .int(let i): return i
        case .number(let d): return d
        case .bool(let b): return b
        case .array(let a): return a.map { $0.toFoundation() }
        case .object(let o): return o.mapValues { $0.toFoundation() }
        case .null: return NSNull()
        }
    }
}

public enum RewritePresetGroup: String, Codable, Equatable, Sendable {
    case online
    case local
    case custom
}

public struct RewriteProbeSpec: Codable, Equatable, Sendable {
    public let ports: [Int]
    public let modelsPath: String
    public let modelsFormat: String
    public let keepAlivePath: String?
    public let keepAlive: String?
}

public struct RewritePreset: Codable, Equatable, Identifiable, Sendable {
    public let id: String
    public let group: RewritePresetGroup
    public let title: String
    public let shortTitle: String
    public let subtitle: String
    public let isLocal: Bool
    public let endpoint: String
    public let defaultModel: String
    public let suggestedModels: [String]
    public let modelNote: String?
    public let envVar: String
    public let reusableASRMode: String?
    public let consoleURL: String?
    public let consoleLabel: String?
    public let bodyPatch: [String: JSONValue]
    public let modelOverrides: [String: [String: JSONValue]]
    public let probe: RewriteProbeSpec?

    public var reusableASR: ASREngineMode? {
        guard let raw = reusableASRMode else { return nil }
        return ASREngineMode(rawValue: raw)
    }

    public var defaultConfig: RewriteProviderConfig {
        RewriteProviderConfig(
            endpoint: endpoint,
            model: defaultModel,
            credentialMode: isLocal ? .environment : .keychain,
            apiKeyEnvVar: envVar,
            reuseASRKey: false,
            extraBodyJSON: "",
            disableThinking: true
        )
    }

    /// Returns the effective disable-thinking request body patch for `model`.
    public func resolvedBodyPatch(for model: String) -> [String: JSONValue] {
        let trimmed = model.trimmingCharacters(in: .whitespacesAndNewlines).lowercased()
        if !trimmed.isEmpty {
            if let exact = modelOverrides[trimmed] {
                return exact
            }
            // Longest prefix match (e.g. dated variants like gemini-3.8-flash-001).
            let matches = modelOverrides
                .filter { trimmed.hasPrefix($0.key.lowercased()) }
                .sorted { $0.key.count > $1.key.count }
            if let best = matches.first {
                return best.value
            }
        }
        return bodyPatch
    }

    public var localizedTitle: String { uiText(InterfaceMessage(stringLiteral: title)) }
    public var localizedShortTitle: String { uiText(InterfaceMessage(stringLiteral: shortTitle)) }
    public var localizedSubtitle: String { uiText(InterfaceMessage(stringLiteral: subtitle)) }
    public var localizedModelNote: String? { modelNote.map { uiText(InterfaceMessage(stringLiteral: $0)) } }
    public var localizedConsoleLabel: String? { consoleLabel.map { uiText(InterfaceMessage(stringLiteral: $0)) } }
}

public struct RewriteTestSample: Codable, Equatable, Sendable {
    public let scene: String
    public let input: String
    public let expectedHint: String

    public var sceneMode: SceneMode {
        SceneMode(rawValue: scene) ?? .general
    }
}

public struct RewritePresetCatalog: Codable, Equatable, Sendable {
    public let version: Int
    public let testSample: RewriteTestSample
    public let presets: [RewritePreset]

    public static let shared: RewritePresetCatalog = {
        let data = Data(RewritePresetsData.json.utf8)
        guard let decoded = try? JSONDecoder().decode(RewritePresetCatalog.self, from: data) else {
            preconditionFailure("Embedded rewrite-presets.json is invalid")
        }
        return decoded
    }()

    public var onlinePresets: [RewritePreset] {
        presets.filter { $0.group == .online }
    }

    public var localPresets: [RewritePreset] {
        presets.filter { $0.group == .local }
    }

    public var customPreset: RewritePreset {
        presets.first { $0.id == "custom" } ?? presets[0]
    }

    public func preset(id: String) -> RewritePreset {
        presets.first { $0.id == id } ?? customPreset
    }

    public func matchPreset(forEndpoint endpoint: String) -> RewritePreset? {
        let trimmed = endpoint.trimmingCharacters(in: .whitespacesAndNewlines).lowercased()
        guard !trimmed.isEmpty else { return nil }
        return presets.first { !$0.endpoint.isEmpty && $0.endpoint.lowercased() == trimmed }
    }
}

/// Per-preset non-secret configuration for AI text polishing.
public struct RewriteProviderConfig: Codable, Equatable, Sendable {
    // Original accounts were keyed only by provider. Keep them available at their original address.
    public var legacyEndpoint: String?
    public func account(_ id: String) -> String {
        let address = endpoint.trimmingCharacters(in: .whitespacesAndNewlines)
        let effective = address.isEmpty ? RewritePresetCatalog.shared.preset(id: id).endpoint : address
        // A key saved for an online service must never reach a server on this computer.
        if URL(string: effective).map(EngineEndpoint.loopback) == true { return id + "|" + effective }
        return legacyEndpoint == nil || legacyEndpoint == effective ? id : id + "|" + effective
    }
    public var endpoint: String
    public var model: String
    public var credentialMode: CredentialStorageMode
    public var apiKeyEnvVar: String
    public var reuseASRKey: Bool
    public var extraBodyJSON: String
    public var disableThinking: Bool

    public init(
        endpoint: String = "",
        model: String = "",
        credentialMode: CredentialStorageMode = .keychain,
        apiKeyEnvVar: String = "",
        reuseASRKey: Bool = false,
        extraBodyJSON: String = "",
        disableThinking: Bool = true
    ) {
        self.endpoint = endpoint
        self.model = model
        self.credentialMode = credentialMode
        self.apiKeyEnvVar = apiKeyEnvVar
        self.reuseASRKey = reuseASRKey
        self.extraBodyJSON = extraBodyJSON
        self.disableThinking = disableThinking
    }

    public init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        legacyEndpoint = try? c.decodeIfPresent(String.self, forKey: .legacyEndpoint)
        endpoint = (try? c.decodeIfPresent(String.self, forKey: .endpoint)) ?? ""
        model = (try? c.decodeIfPresent(String.self, forKey: .model)) ?? ""
        credentialMode = (try? c.decodeIfPresent(CredentialStorageMode.self, forKey: .credentialMode)) ?? .keychain
        apiKeyEnvVar = (try? c.decodeIfPresent(String.self, forKey: .apiKeyEnvVar)) ?? ""
        reuseASRKey = (try? c.decodeIfPresent(Bool.self, forKey: .reuseASRKey)) ?? false
        extraBodyJSON = (try? c.decodeIfPresent(String.self, forKey: .extraBodyJSON)) ?? ""
        disableThinking = (try? c.decodeIfPresent(Bool.self, forKey: .disableThinking)) ?? true
    }

    /// The variable that holds the key. One that belongs to an online service is not read for a server on this computer.
    public var keyVariable: String {
        let name = apiKeyEnvVar.trimmingCharacters(in: .whitespacesAndNewlines)
        return isLoopbackEndpoint && RewritePresetCatalog.shared.presets.contains { $0.envVar == name } ? "" : name
    }

    public var isLoopbackEndpoint: Bool {
        guard let url = URL(string: endpoint.trimmingCharacters(in: .whitespacesAndNewlines)) else {
            return false
        }
        return EngineEndpoint.loopback(url)
    }
}

public enum RewriteTriggerMode: String, Codable, CaseIterable, Identifiable, Sendable {
    case always
    case chars
    case duration

    public var id: String { rawValue }
}

public enum RewriteIntensity: String, Codable, CaseIterable, Identifiable, Sendable {
    case light
    case natural
    case concise

    public var id: String { rawValue }

    public var title: String {
        switch self {
        case .light: return uiText("轻度保真")
        case .natural: return uiText("自然润色")
        case .concise: return uiText("精炼总结")
        }
    }

    public var badge: String {
        switch self {
        case .light: return uiText("原汁原味")
        case .natural: return uiText("推荐默认")
        case .concise: return uiText("大幅压短")
        }
    }

    public var summary: String {
        switch self {
        case .light: return uiText("仅去口水词、修改口与英文拼写，几乎不删减原句。")
        case .natural: return uiText("去掉绕弯和重复，顺成利落书面语，有层次时自动分段。")
        case .concise: return uiText("合并啰嗦铺垫与发散表述，直接提炼核心结论和分点待办。")
        }
    }
}

public enum RewriteToneStyle: String, Codable, CaseIterable, Identifiable, Sendable {
    case none
    case warm
    case counseling
    case poetic
    case cold
    case strict
    case romantic
    case humorous

    public var id: String { rawValue }

    public var title: String {
        switch self {
        case .none: return uiText("默认（无风格）")
        case .warm: return uiText("温暖亲和")
        case .counseling: return uiText("心理咨询")
        case .poetic: return uiText("诗情画意")
        case .cold: return uiText("高冷克制")
        case .strict: return uiText("严谨专业")
        case .romantic: return uiText("浪漫情话")
        case .humorous: return uiText("幽默风趣")
        }
    }

    public var shortTitle: String {
        switch self {
        case .none: return uiText("默认")
        default: return title
        }
    }

    public var samplePreview: String? {
        switch self {
        case .none, .counseling: // Counseling has a full before/after example for each intensity.
            return nil
        case .warm:
            return uiText("「今晚早点睡」 → 「忙了一天辛苦啦，今晚早点歇息，好好睡一觉。」")
        case .poetic:
            return uiText("「今晚早点睡」 → 「今夜清辉正好，愿你卸下疲惫，早些安眠。」")
        case .cold:
            return uiText("「今晚早点睡」 → 「早点休息。」")
        case .strict:
            return uiText("「今晚早点睡」 → 「建议您今晚尽早休息，保证充足睡眠。」")
        case .romantic:
            return uiText("「今晚早点睡」 → 「夜深了，早点睡吧，愿你在梦里也能被温柔拥抱。」")
        case .humorous:
            return uiText("「今晚早点睡」 → 「电量告急，请速速躺平充电，今晚早点睡！」")
        }
    }

    public var promptGuidance: String? {
        switch self {
        case .none:
            return nil
        case .warm:
            return "语气风格：温暖亲和——必须明显改写为温和体贴、真诚带人情味的口吻（可自然加入轻柔关怀语），同时严格保留核心事实、数字、时间与否定含义。"
        case .counseling:
            return "语气风格：心理咨询——以人本关怀和情绪聚焦（EFT）为基调，真诚、接纳、不评判。用自然的口语贴近原话已有的感受与需要，尊重说话人的节奏，保留人称、犹豫和界限。只润色原话，不代答，不揣测、诊断或擅加建议。"
        case .poetic:
            return "语气风格：诗情画意——必须明显改写为雅致凝练、富有画面感与古典/现代诗意的表达，同时严格保留核心事实、数字、时间与否定含义（如用「勿/莫/别」保留否定）。"
        case .cold:
            return "语气风格：高冷克制——必须明显压缩客套与寒暄，改写为简短利落、冷静克制、直奔重点的口吻，同时保留核心事实、数字、时间与否定含义。"
        case .strict:
            return "语气风格：严谨专业——必须明显改写为正式严谨、得体规范、条理清晰的职场/商务书面表达，同时严格保留核心事实、数字、时间与否定含义。"
        case .romantic:
            return "语气风格：浪漫情话——必须明显改写为深情温柔、细腻浪漫、带爱意与牵挂感而不油腻的情话口吻，同时严格保留核心事实、数字、时间与否定含义。"
        case .humorous:
            return "语气风格：幽默风趣——必须明显改写为轻松俏皮、生动带机灵梗或善意调侃感的口吻，同时严格保留核心事实、数字、时间与否定含义。"
        }
    }

    public var fewShotExample: (input: String, output: String)? {
        switch self {
        case .none:
            return nil
        case .warm:
            return ("明天下午三点开会，记得带资料，别迟到了。", "明天下午三点开会哦，记得带上资料，路上注意时间别迟到啦。")
        case .counseling:
            return ("我其实挺想跟你亲近的，可我又有点怕你会推开我。", "我很想靠近你，可心里也有点怕，怕你会推开我。")
        case .poetic:
            return ("明天下午三点开会，记得带资料，别迟到了。", "明日午后三时共议要事，请携卷宗同行，切莫迟到。")
        case .cold:
            return ("那个不好意思，明天下午三点开会，麻烦记得带资料，别迟到了。", "明天下午三点开会，带好资料，别迟到。")
        case .strict:
            return ("咱们明天下午三点开个会，记得带资料，别迟到了。", "请于明日下午三点准时参会，务必携带相关资料，切勿迟到。")
        case .romantic:
            return ("明天下午三点开会，记得带资料，别迟到了。", "明天下午三点开会可别迟到哦，记得带好资料，一想到能见到你连开会都变期待了。")
        case .humorous:
            return ("明天下午三点开会，记得带资料，别迟到了。", "明天下午三点开会大点名，记得抱紧资料，可别迟到被抓包啦！")
        }
    }
}

public enum RewriteThresholdPreset: Int, CaseIterable, Identifiable, Sendable {
    case short = 40
    case standard = 60
    case long = 100

    public var id: Int { rawValue }

    public var title: String {
        switch self {
        case .short: return uiText("短 · 40 字（约 10 秒）")
        case .standard: return uiText("标准 · 60 字（约 15 秒）")
        case .long: return uiText("长 · 100 字（约 25 秒）")
        }
    }

    public var shortTitle: String {
        switch self {
        case .short: return uiText("40 字")
        case .standard: return uiText("60 字")
        case .long: return uiText("100 字")
        }
    }

    public static func nearest(to count: Int) -> RewriteThresholdPreset {
        if count <= 50 { return .short }
        if count <= 80 { return .standard }
        return .long
    }
}

public typealias LLMSecretResolver = @Sendable (String, CredentialStorageMode) -> String?
public typealias LLMSecretPresenceResolver = @Sendable (String, CredentialStorageMode) -> Bool

public struct ResolvedLLMCredentials: Equatable, Sendable {
    public let apiKey: String?
    public let hasKey: Bool
    public let sourceLabel: String
    public let missingHint: String

    public init(apiKey: String? = nil, hasKey: Bool? = nil, sourceLabel: String = "", missingHint: String = "") {
        let trimmed = apiKey?.trimmingCharacters(in: .whitespacesAndNewlines)
        let nonEmpty = (trimmed?.isEmpty == false) ? trimmed : nil
        self.apiKey = nonEmpty
        self.hasKey = hasKey ?? (nonEmpty != nil)
        self.sourceLabel = sourceLabel
        self.missingHint = missingHint
    }
}

public struct RewriteTestOutcome: Equatable, Sendable {
    public let ok: Bool
    public let model: String
    public let latencyMs: Int
    public let sampleInput: String
    public let sampleOutput: String
    public let thinkingDetected: Bool
    public let thinkingPatchDropped: Bool
    public let qualityNote: String?
    public let errorMessage: String?
    public let intensity: RewriteIntensity
    public let toneStyle: RewriteToneStyle

    public init(
        ok: Bool,
        model: String = "",
        latencyMs: Int,
        sampleInput: String,
        sampleOutput: String = "",
        thinkingDetected: Bool = false,
        thinkingPatchDropped: Bool = false,
        qualityNote: String? = nil,
        errorMessage: String? = nil,
        intensity: RewriteIntensity = .natural,
        toneStyle: RewriteToneStyle = .none
    ) {
        self.ok = ok
        self.model = model
        self.latencyMs = latencyMs
        self.sampleInput = sampleInput
        self.sampleOutput = sampleOutput
        self.thinkingDetected = thinkingDetected
        self.thinkingPatchDropped = thinkingPatchDropped
        self.qualityNote = qualityNote
        self.errorMessage = errorMessage
        self.intensity = intensity
        self.toneStyle = toneStyle
    }
}

public struct LocalLLMProbeResult: Equatable, Sendable {
    public let reachable: Bool
    public let endpoint: String?
    public let models: [String]
    public let detail: String

    public init(reachable: Bool, endpoint: String? = nil, models: [String] = [], detail: String) {
        self.reachable = reachable
        self.endpoint = endpoint
        self.models = models
        self.detail = detail
    }
}
