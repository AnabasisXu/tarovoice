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
        endpoint = (try? c.decodeIfPresent(String.self, forKey: .endpoint)) ?? ""
        model = (try? c.decodeIfPresent(String.self, forKey: .model)) ?? ""
        credentialMode = (try? c.decodeIfPresent(CredentialStorageMode.self, forKey: .credentialMode)) ?? .keychain
        apiKeyEnvVar = (try? c.decodeIfPresent(String.self, forKey: .apiKeyEnvVar)) ?? ""
        reuseASRKey = (try? c.decodeIfPresent(Bool.self, forKey: .reuseASRKey)) ?? false
        extraBodyJSON = (try? c.decodeIfPresent(String.self, forKey: .extraBodyJSON)) ?? ""
        disableThinking = (try? c.decodeIfPresent(Bool.self, forKey: .disableThinking)) ?? true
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

    public init(
        ok: Bool,
        model: String = "",
        latencyMs: Int,
        sampleInput: String,
        sampleOutput: String = "",
        thinkingDetected: Bool = false,
        thinkingPatchDropped: Bool = false,
        qualityNote: String? = nil,
        errorMessage: String? = nil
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
