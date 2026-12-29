import XCTest
@testable import QingYuCore

/// A relay on this computer that wants a key, like many people run in front of several online models.
private final class Relay: URLProtocol, @unchecked Sendable {
    private static let lock = NSLock()
    nonisolated(unsafe) private static var log: [String?] = []
    static var keys: [String?] { lock.withLock { log } }
    static func forget() { lock.withLock { log = [] } }

    override class func canInit(with request: URLRequest) -> Bool { true }
    override class func canonicalRequest(for request: URLRequest) -> URLRequest { request }
    override func stopLoading() {}
    override func startLoading() {
        let key = request.value(forHTTPHeaderField: "Authorization")
        Self.lock.withLock { Self.log.append(key) }
        let (status, body) = switch (request.url!.path, key) {
        case ("/v1/chat/completions", "Bearer sk-relay"): (200, #"{"choices":[{"message":{"content":"我们四点见。"}}]}"#)
        case ("/v1/chat/completions", _): (401, #"{"error":"missing key"}"#)
        case ("/unknown/v1/chat/completions", _): (404, #"{"error":{"message":"The model `x` does not exist"}}"#)
        case ("/post/v1/chat/completions", _): (405, "Method Not Allowed")
        default: (404, "404 page not found")
        }
        let head = HTTPURLResponse(url: request.url!, statusCode: status, httpVersion: nil, headerFields: nil)!
        client?.urlProtocol(self, didReceive: head, cacheStoragePolicy: .notAllowed)
        client?.urlProtocol(self, didLoad: Data(body.utf8))
        client?.urlProtocolDidFinishLoading(self)
    }
}

final class LocalRelayTests: XCTestCase {
    func testABaseAddressBecomesTheChatAddress() {
        for (typed, sent) in [
            ("http://127.0.0.1:3425/v1", "http://127.0.0.1:3425/v1/chat/completions"),
            (" http://127.0.0.1:3425/v1/ ", "http://127.0.0.1:3425/v1/chat/completions"),
            ("http://localhost:3425", "http://localhost:3425/v1/chat/completions"),
            ("http://[::1]:3425/", "http://[::1]:3425/v1/chat/completions"),
            ("https://openrouter.ai/api/v1", "https://openrouter.ai/api/v1/chat/completions"),
            ("https://ark.cn-beijing.volces.com/api/v3", "https://ark.cn-beijing.volces.com/api/v3/chat/completions"),
            ("https://generativelanguage.googleapis.com/v1beta/openai/", "https://generativelanguage.googleapis.com/v1beta/openai/chat/completions"),
            ("https://api.example.com/v1/chat/completions", "https://api.example.com/v1/chat/completions"),
            ("https://my.example.com/polish", "https://my.example.com/polish"),
            ("https://my.example.com/voice", "https://my.example.com/voice"),
            ("", ""),
            ("127.0.0.1:3425/v1", "127.0.0.1:3425/v1"),
        ] {
            XCTAssertEqual(EngineEndpoint.chatCompletions(typed), sent, typed)
        }
        for preset in RewritePresetCatalog.shared.presets {
            XCTAssertEqual(EngineEndpoint.chatCompletions(preset.endpoint), preset.endpoint, preset.id)
        }
    }

    @MainActor func testALocalRelayGetsItsOwnKeyAndNeverAnotherOne() async throws {
        let folder = FileManager.default.temporaryDirectory.appendingPathComponent("qingyu-relay-\(UUID().uuidString)")
        defer { try? FileManager.default.removeItem(at: folder) }
        let web = URLSessionConfiguration.ephemeral
        web.protocolClasses = [Relay.self]
        let session = URLSession(configuration: web)
        let store = LexiconStore(dataDirectory: folder, seedIfEmpty: false)
        let address = "http://127.0.0.1:3425/v1"
        // "custom" is where an older build may have left the key of an online service.
        let pipeline = DictationPipeline(store: store, llmSecretResolver: { account, _ in
            ["custom": "sk-online", "custom|http://127.0.0.1:3425/v1": "sk-relay"][account]
        })
        func set(_ change: (inout RewriteProviderConfig) -> Void) {
            var cfg = store.settings.rewriteConfig(for: "custom")
            change(&cfg)
            store.settings.setRewriteConfig(cfg, for: "custom")
        }
        func test(_ key: String?) async -> RewriteTestOutcome {
            await OpenAICompatibleRewriter(preset: RewritePresetCatalog.shared.customPreset, config: store.settings.rewriteConfig(for: "custom"),
                                           apiKey: key, session: session).testConnection()
        }
        store.settings.selectRewritePreset("custom")
        set { $0.endpoint = address; $0.model = "openai/gpt-6-luna" }
        XCTAssertTrue(pipeline.isRewriteConfigured(), "a key is optional here")
        XCTAssertNil(pipeline.resolveLLMCredentials(metadataOnly: true).apiKey)

        Relay.forget()
        let refused = await test(nil)
        XCTAssertEqual(refused.errorMessage?.contains("API Key"), true)
        XCTAssertEqual(refused.errorMessage?.contains("无效"), false, "there was no key to be wrong")
        XCTAssertEqual(Relay.keys, [nil])
        let key = pipeline.resolveLLMCredentials().apiKey
        XCTAssertEqual(key, "sk-relay")
        let accepted = await test(key)
        XCTAssertTrue(accepted.ok, accepted.errorMessage ?? "")

        for (path, says) in [("/unknown/v1", "openai/gpt-6-luna"), ("/post/v1", "http://127.0.0.1:3425/post/v1/chat/completions"),
                             ("/polish", "http://127.0.0.1:3425/polish")] {
            set { $0.endpoint = "http://127.0.0.1:3425" + path }
            XCTAssertNil(pipeline.resolveLLMCredentials().apiKey, "a key belongs to one address")
            let outcome = await test(nil)
            XCTAssertEqual(outcome.errorMessage?.contains(says), true, outcome.errorMessage ?? "")
        }

        // A variable that belongs to an online service stays out too; one of the user's own is read.
        set { $0.credentialMode = .environment; $0.apiKeyEnvVar = "OPENAI_API_KEY" }
        XCTAssertEqual(store.settings.rewriteConfig(for: "custom").keyVariable, "")
        set { $0.apiKeyEnvVar = "PATH" }
        XCTAssertEqual(pipeline.resolveLLMCredentials().apiKey, ProcessInfo.processInfo.environment["PATH"])
    }
}
