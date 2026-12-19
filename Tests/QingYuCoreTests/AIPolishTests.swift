import XCTest
import Darwin
@testable import QingYuCore

private struct QualityCaseFile: Decodable {
    struct CaseItem: Decodable {
        let id: String
        let original: String
        let replacement: String
        let expectPass: Bool
    }
    let cases: [CaseItem]
}

final class AIPolishTests: XCTestCase {
    private func repoRoot() -> URL {
        URL(fileURLWithPath: #filePath)
            .deletingLastPathComponent()
            .deletingLastPathComponent()
            .deletingLastPathComponent()
    }

    func testSharedPresetCatalogAndModelOverrides() {
        let catalog = RewritePresetCatalog.shared
        XCTAssertEqual(catalog.presets.count, 11)
        XCTAssertEqual(catalog.onlinePresets.count, 6)
        XCTAssertEqual(catalog.localPresets.count, 4)
        XCTAssertEqual(catalog.customPreset.id, "custom")

        let deepseek = catalog.preset(id: "deepseek")
        XCTAssertEqual(deepseek.defaultModel, "deepseek-flash")
        XCTAssertEqual(deepseek.resolvedBodyPatch(for: "deepseek-flash"), ["thinking": .object(["type": .string("disabled")])])

        let qwen = catalog.preset(id: "aliyunQwen")
        XCTAssertEqual(qwen.defaultModel, "qwen3.8-flash")
        XCTAssertEqual(qwen.suggestedModels, ["qwen3.8-flash", "qwen-flash", "qwen-plus"])
        XCTAssertTrue(qwen.modelNote?.contains("qwen-flash") == true)

        let gemini = catalog.preset(id: "googleGemini")
        XCTAssertEqual(gemini.reusableASR, .googleGemini)
        XCTAssertNotNil(gemini.modelNote)
        XCTAssertTrue(gemini.modelNote?.contains("gemini-3.5-flash-lite") == true)
        XCTAssertTrue(gemini.modelNote?.contains("gemini-4-helium") == true)
        XCTAssertEqual(gemini.resolvedBodyPatch(for: "gemini-3.5-flash-lite"), ["reasoning_effort": .string("minimal")])
        XCTAssertEqual(gemini.resolvedBodyPatch(for: "gemini-3.8-flash-001"), ["reasoning_effort": .string("low")])
        XCTAssertEqual(gemini.resolvedBodyPatch(for: "gemini-4-neon"), ["reasoning_effort": .string("low")])
        XCTAssertEqual(gemini.resolvedBodyPatch(for: "gemini-4-helium"), ["reasoning_effort": .string("low")])
        XCTAssertEqual(gemini.resolvedBodyPatch(for: "gemini-2.5-flash"), ["reasoning_effort": .string("minimal")])
        XCTAssertEqual(gemini.resolvedBodyPatch(for: "gemini-2.5-flash-lite"), ["reasoning_effort": .string("none")])

        let doubao = catalog.preset(id: "volcengineDoubao")
        XCTAssertNil(doubao.reusableASR)

        let llama = catalog.preset(id: "llamaCpp")
        XCTAssertEqual(llama.probe?.ports, [8080, 9931])

        let mlx = catalog.preset(id: "mlx")
        XCTAssertEqual(mlx.resolvedBodyPatch(for: "any"), ["chat_template_kwargs": .object(["enable_thinking": .bool(false)])])

        let openai = catalog.preset(id: "openai")
        XCTAssertEqual(openai.defaultModel, "gpt-5.6-luna")
        XCTAssertEqual(openai.resolvedBodyPatch(for: "gpt-5.6-luna"), ["reasoning_effort": .string("none")])

        let groq = catalog.preset(id: "groq")
        XCTAssertEqual(groq.defaultModel, "openai/gpt-oss-20b")
        XCTAssertEqual(groq.resolvedBodyPatch(for: "openai/gpt-oss-20b"), ["reasoning_effort": .string("low")])
    }

    func testSettingsLegacyMigrationAndPerPresetIsolation() throws {
        let legacyJSON = """
        {
          "rewriteMode": "openAICompatibleLLM",
          "allowExternalTextPolish": true,
          "remoteLLMEndpoint": "https://dashscope.aliyuncs.com/compatible-mode/v1/chat/completions",
          "remoteLLMModel": "qwen-turbo",
          "remoteLLMKeyEnvVar": "MY_QWEN_KEY"
        }
        """
        let migrated = try JSONDecoder().decode(AppSettings.self, from: Data(legacyJSON.utf8))
        XCTAssertTrue(migrated.aiPolishEnabled)
        XCTAssertEqual(migrated.rewritePresetID, "aliyunQwen")
        let qwenCfg = migrated.rewriteConfig(for: "aliyunQwen")
        XCTAssertEqual(qwenCfg.model, "qwen3.8-flash")
        XCTAssertEqual(qwenCfg.credentialMode, .environment)
        XCTAssertEqual(qwenCfg.apiKeyEnvVar, "MY_QWEN_KEY")

        // Clearing endpoint keeps it empty in rewriteConfig while effectiveRewriteEndpoint falls back to preset.
        var epSettings = AppSettings()
        var customDS = epSettings.rewriteConfig(for: "deepseek")
        customDS.endpoint = ""
        epSettings.setRewriteConfig(customDS, for: "deepseek")
        XCTAssertEqual(epSettings.rewriteConfig(for: "deepseek").endpoint, "")
        XCTAssertEqual(epSettings.effectiveRewriteEndpoint(for: "deepseek"), "https://api.deepseek.com/chat/completions")

        // Switching presets never wipes another preset's saved settings.
        var settings = AppSettings()
        var ds = settings.rewriteConfig(for: "deepseek")
        ds.model = "deepseek-v4-pro"
        ds.extraBodyJSON = "{\"top_p\": 0.8}"
        settings.setRewriteConfig(ds, for: "deepseek")

        settings.selectRewritePreset("googleGemini")
        var gm = settings.rewriteConfig(for: "googleGemini")
        gm.reuseASRKey = true
        settings.setRewriteConfig(gm, for: "googleGemini")

        settings.selectRewritePreset("deepseek")
        XCTAssertEqual(settings.rewriteConfig(for: "deepseek").model, "deepseek-v4-pro")
        XCTAssertEqual(settings.rewriteConfig(for: "deepseek").extraBodyJSON, "{\"top_p\": 0.8}")
        XCTAssertTrue(settings.rewriteConfig(for: "googleGemini").reuseASRKey)

        // Clamping + Doubao enableDDC round-trip.
        let clampJSON = """
        {
          "rewriteMinChars": 99999,
          "rewriteDirectTimeoutSeconds": 99.0,
          "cloudProviderConfigs": {
            "volcengineDoubao": {
              "endpoint": "https://openspeech.bytedance.com/api/v3/auc/bigmodel/recognize/flash",
              "model": "bigmodel",
              "enableDDC": true,
              "apiKeyEnvVar": "VOLC_ASR_API_KEY"
            }
          }
        }
        """
        let clamped = try JSONDecoder().decode(AppSettings.self, from: Data(clampJSON.utf8))
        XCTAssertEqual(clamped.rewriteMinChars, 1500)
        XCTAssertEqual(clamped.rewriteDirectTimeoutSeconds, 10.0)
        XCTAssertTrue(clamped.cloudConfig(for: .volcengineDoubao).enableDDC)
        XCTAssertFalse(AppSettings().cloudConfig(for: .volcengineDoubao).enableDDC)
    }

    func testQualityValidatorAgainstSharedEvalDataset() throws {
        let url = repoRoot().appendingPathComponent("eval/llm_polish_quality_cases.json")
        let file = try JSONDecoder().decode(QualityCaseFile.self, from: Data(contentsOf: url))
        XCTAssertGreaterThanOrEqual(file.cases.count, 35)
        for item in file.cases {
            let note = ChineseFormatter.llmRewriteQualityNote(from: item.original, to: item.replacement)
            if item.expectPass {
                XCTAssertNil(note, "Expected PASS for \(item.id), got: \(note ?? "")")
            } else {
                XCTAssertNotNil(note, "Expected REJECT for \(item.id), but passed")
            }
        }
    }

    func testFormatterDecouplesLLMAdoptionFromAutoApplyHighRisk() {
        let settings = AppSettings()
        XCTAssertFalse(settings.autoApplyHighRiskEdits)

        let raw = "那个，预算大概十五万左右，不然的话到时候讨论不完。"
        let good = "预算约 15 万元，否则届时讨论不完。"
        let out = ChineseFormatter.format(rawText: raw, scene: .general, settings: settings, entries: [], externalPolishedText: good)
        XCTAssertEqual(out.primaryStyle, .aiPolished)
        XCTAssertEqual(out.primaryText, good)
        XCTAssertTrue(out.candidates.contains { $0.style == .polished && $0.text != good })
        XCTAssertEqual(ChineseFormatter.recomputeText(rawText: raw, edits: out.edits, settings: settings, scene: .general), good)

        // Broken rewrite is downgraded to candidate, never applied as primary.
        let bad = "预算约 50 万元，否则届时讨论不完。"
        let rejected = ChineseFormatter.format(rawText: raw, scene: .general, settings: settings, entries: [], externalPolishedText: bad)
        XCTAssertNotEqual(rejected.primaryStyle, .aiPolished)
        XCTAssertNotEqual(rejected.primaryText, bad)
        XCTAssertTrue(rejected.candidates.contains { $0.style == .aiPolished && $0.text == bad })

        // Homophone edit layers cleanly on top of an accepted LLM rewrite.
        var edits = out.edits
        edits.append(TextEditItem(
            id: "homo-1",
            kind: .homophone,
            risk: .high,
            original: "讨论不完",
            replacement: "讨论完毕",
            reason: "同音词",
            applied: true
        ))
        XCTAssertEqual(
            ChineseFormatter.recomputeText(rawText: raw, edits: edits, settings: settings, scene: .general),
            "预算约 15 万元，否则届时讨论完毕。"
        )
    }

    func testPrepareForLLMKeepsFillersAndCapsMatchedTerms() {
        var entries: [LexiconEntry] = [
            LexiconEntry(term: "GitHub", aliases: ["git hub"]),
            LexiconEntry(term: "清语输入法", aliases: [])
        ]
        for i in 1...15 {
            entries.append(LexiconEntry(term: "术语\(i)"))
        }
        let raw = "嗯，把代码推到 git hub 上，不对，先测一下清语输入法，还有 " + (1...15).map { "术语\($0)" }.joined(separator: " ")
        let (prepared, terms) = ChineseFormatter.prepareForLLM(rawText: raw, entries: entries, settings: AppSettings(), maxTerms: 10)
        XCTAssertTrue(prepared.contains("嗯"))
        XCTAssertTrue(prepared.contains("不对"))
        XCTAssertTrue(prepared.contains("GitHub"))
        XCTAssertLessThanOrEqual(terms.count, 10)
        XCTAssertTrue(terms.contains("GitHub"))
    }

    func testPromptBuilderAndCleanModelOutput() throws {
        let msgs = RewritePromptBuilder.buildMessages(preparedText: "帮我查一下", scene: .chat, matchedTerms: ["GitHub"])
        XCTAssertEqual(msgs.count, 6) // system + 2 few-shot pairs + user
        XCTAssertEqual(msgs[0]["role"], "system")
        XCTAssertEqual(msgs[0]["content"], RewritePromptBuilder.systemPrompt)
        XCTAssertTrue(msgs[5]["content"]?.contains("<transcript>帮我查一下</transcript>") == true)
        XCTAssertTrue(msgs[5]["content"]?.contains("GitHub") == true)

        let c1 = RewritePromptBuilder.cleanModelOutput("<think>内部思考</think>\n整理后的文本")
        XCTAssertTrue(c1.strippedThink)
        XCTAssertEqual(c1.text, "整理后的文本")

        let c2 = RewritePromptBuilder.cleanModelOutput("<transcript>标签包裹</transcript>")
        XCTAssertFalse(c2.strippedThink)
        XCTAssertEqual(c2.text, "标签包裹")

        let preset = RewritePresetCatalog.shared.preset(id: "deepseek")
        var cfg = preset.defaultConfig
        cfg.extraBodyJSON = "{\"top_p\": 0.9, \"stream\": true}"
        let rewriter = OpenAICompatibleRewriter(preset: preset, config: cfg, apiKey: "sk-test")
        let built = try rewriter.buildRequestBody(preparedText: "你好", scene: .general, matchedTerms: [], includeThinkingPatch: true)
        XCTAssertTrue(built.appliedThinkingPatch)
        XCTAssertTrue(built.appliedTemperature)
        XCTAssertEqual(built.body["top_p"] as? Double, 0.9)
        XCTAssertEqual(built.body["stream"] as? Bool, false)
        let builtNoThink = try rewriter.buildRequestBody(preparedText: "你好", scene: .general, matchedTerms: [], includeThinkingPatch: false)
        XCTAssertFalse(builtNoThink.appliedThinkingPatch)
        XCTAssertNil(builtNoThink.body["thinking"])

        cfg.extraBodyJSON = "[1,2,3]"
        let badRewriter = OpenAICompatibleRewriter(preset: preset, config: cfg, apiKey: "sk-test")
        XCTAssertThrowsError(try badRewriter.buildRequestBody(preparedText: "你好", scene: .general, matchedTerms: [], includeThinkingPatch: true))
    }

    @MainActor
    func testPipelineThresholdKeyReuseAndCachedRebuild() async throws {
        let dir = FileManager.default.temporaryDirectory.appendingPathComponent("qingyu-ai-polish-\(UUID().uuidString)")
        defer { try? FileManager.default.removeItem(at: dir) }
        let store = LexiconStore(dataDirectory: dir)
        store.settings.selectRewritePreset("aliyunQwen")
        var cfg = store.settings.rewriteConfig(for: "aliyunQwen")
        cfg.reuseASRKey = true
        store.settings.setRewriteConfig(cfg, for: "aliyunQwen")
        store.settings.aiPolishEnabled = true
        store.settings.rewriteMinChars = 60

        let pipeline = DictationPipeline(
            store: store,
            secretResolver: { mode, _, _ in mode == .aliyunQwen ? "sk-reused" : nil },
            secretPresenceResolver: { mode, _, _ in mode == .aliyunQwen }
        )

        let creds = pipeline.resolveLLMCredentials(for: "aliyunQwen", metadataOnly: false)
        XCTAssertEqual(creds.apiKey, "sk-reused")
        XCTAssertTrue(pipeline.isRewriteConfigured(for: "aliyunQwen"))

        let shortText = String(repeating: "你", count: 30)
        let longText = String(repeating: "你", count: 65)
        let hugeText = String(repeating: "你", count: 1600)
        XCTAssertFalse(pipeline.shouldAutoPolish(rawText: shortText, scene: .general, activeBundleID: "com.tencent.xinWeChat"))
        XCTAssertTrue(pipeline.shouldAutoPolish(rawText: longText, scene: .general, activeBundleID: "com.tencent.xinWeChat"))
        XCTAssertFalse(pipeline.shouldAutoPolish(rawText: hugeText, scene: .general, activeBundleID: "com.tencent.xinWeChat"))
        XCTAssertFalse(pipeline.shouldAutoPolish(rawText: longText, scene: .coding, activeBundleID: "com.microsoft.VSCode"))
        XCTAssertFalse(pipeline.shouldAutoPolish(rawText: longText, scene: .general, activeBundleID: "com.apple.Terminal"))

        // rebuildSession preserves cachedLLMPolish without calling the network.
        let base = await pipeline.buildRuleSession(
            rawText: "嗯，我们明天下午三点开会讨论一下。",
            sceneOverride: .general,
            externalPolishedText: "我们明天下午 3 点开会讨论。",
            rewriteEngineLabel: "通义千问",
            llmLatencyMs: 420
        )
        let rebuilt = await pipeline.rebuildSession(base, forScene: .chat)
        XCTAssertEqual(rebuilt.id, base.id)
        XCTAssertEqual(rebuilt.cachedLLMPolish, "我们明天下午 3 点开会讨论。")
        XCTAssertEqual(rebuilt.llmLatencyMs, 420)
        XCTAssertEqual(rebuilt.scene, .chat)

        // Rejected polish is NOT re-applied when rebuilding for another scene.
        var rejectedBase = base
        rejectedBase.polishRejected = true
        let rebuiltRejected = await pipeline.rebuildSession(rejectedBase, forScene: .notes)
        XCTAssertTrue(rebuiltRejected.polishRejected)
        XCTAssertNil(rebuiltRejected.cachedLLMPolish)
        XCTAssertNotEqual(rebuiltRejected.primaryStyle, .aiPolished)

        // Duration trigger mode honors audioDurationMs with a 12-char silence floor and ~4 chars/s fallback.
        store.settings.rewriteTriggerMode = .duration
        store.settings.rewriteMinDurationSeconds = 10
        XCTAssertTrue(pipeline.shouldAutoPolish(rawText: String(repeating: "你", count: 15), scene: .general, activeBundleID: "com.tencent.xinWeChat", audioDurationMs: 10_500))
        XCTAssertFalse(pipeline.shouldAutoPolish(rawText: "好的", scene: .general, activeBundleID: "com.tencent.xinWeChat", audioDurationMs: 12_000))
        XCTAssertFalse(pipeline.shouldAutoPolish(rawText: String(repeating: "你", count: 30), scene: .general, activeBundleID: "com.tencent.xinWeChat", audioDurationMs: 5_000))
        XCTAssertTrue(pipeline.shouldAutoPolish(rawText: String(repeating: "你", count: 45), scene: .general, activeBundleID: "com.tencent.xinWeChat", audioDurationMs: 0))

        // Always trigger mode polishes short utterances (≥1 effective char) while still guarding empty, >1500 chars, coding, and private apps.
        store.settings.rewriteTriggerMode = .always
        XCTAssertTrue(pipeline.shouldAutoPolish(rawText: "好的", scene: .general, activeBundleID: "com.tencent.xinWeChat", audioDurationMs: 600))
        XCTAssertTrue(pipeline.shouldAutoPolish(rawText: "嗯，今天下雨吗", scene: .chat, activeBundleID: "com.tencent.xinWeChat", audioDurationMs: 0))
        XCTAssertFalse(pipeline.shouldAutoPolish(rawText: "", scene: .general, activeBundleID: "com.tencent.xinWeChat", audioDurationMs: 1_000))
        XCTAssertFalse(pipeline.shouldAutoPolish(rawText: "。。！？", scene: .general, activeBundleID: "com.tencent.xinWeChat", audioDurationMs: 1_000))
        XCTAssertFalse(pipeline.shouldAutoPolish(rawText: hugeText, scene: .general, activeBundleID: "com.tencent.xinWeChat", audioDurationMs: 0))
        XCTAssertFalse(pipeline.shouldAutoPolish(rawText: "好的", scene: .coding, activeBundleID: "com.microsoft.VSCode", audioDurationMs: 0))
        XCTAssertFalse(pipeline.shouldAutoPolish(rawText: "好的", scene: .general, activeBundleID: "com.apple.Terminal", audioDurationMs: 0))
        let encodedAlways = try JSONEncoder().encode(store.settings)
        let decodedAlways = try JSONDecoder().decode(AppSettings.self, from: encodedAlways)
        XCTAssertEqual(decodedAlways.rewriteTriggerMode, .always)
    }

    private final class RecordedBodies: @unchecked Sendable {
        private let lock = NSLock()
        private var items: [String] = []
        func append(_ body: String) { lock.withLock { items.append(body) } }
        var count: Int { lock.withLock { items.count } }
    }

    func testProgressive400RetryAndWallClockTimeout() async throws {
        let cache = ThinkingPatchDropCache()
        let bodies = RecordedBodies()
        let server = try LocalMockServer { body, fd in
            bodies.append(body)
            if body.contains("\"thinking\"") {
                let msg = "{\"error\":\"no thinking\"}"
                LocalMockServer.write(fd, "HTTP/1.1 400 Bad Request\r\nContent-Type: application/json\r\nContent-Length: \(msg.utf8.count)\r\nConnection: close\r\n\r\n\(msg)")
            } else if body.contains("\"temperature\"") {
                let msg = "{\"error\":\"no temperature\"}"
                LocalMockServer.write(fd, "HTTP/1.1 400 Bad Request\r\nContent-Type: application/json\r\nContent-Length: \(msg.utf8.count)\r\nConnection: close\r\n\r\n\(msg)")
            } else {
                let msg = "{\"choices\":[{\"finish_reason\":\"stop\",\"message\":{\"content\":\"整理完成\"}}]}"
                LocalMockServer.write(fd, "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: \(msg.utf8.count)\r\nConnection: close\r\n\r\n\(msg)")
            }
        }
        defer { server.stop() }
        let preset = RewritePresetCatalog.shared.preset(id: "deepseek")
        var cfg = preset.defaultConfig
        cfg.endpoint = server.url + "/v1/chat/completions"
        let rewriter = OpenAICompatibleRewriter(preset: preset, config: cfg, apiKey: "k", timeoutSeconds: 5, dropCache: cache)
        let res = try await rewriter.rewrite(preparedText: "你好", scene: .general, matchedTerms: [], activeBundleID: "app")
        XCTAssertEqual(res?.text, "整理完成")
        XCTAssertTrue(cache.shouldDrop(endpoint: cfg.endpoint, model: cfg.model))
        XCTAssertTrue(cache.shouldDropTemperature(endpoint: cfg.endpoint, model: cfg.model))
        let count1 = bodies.count
        XCTAssertEqual(count1, 3)

        // Subsequent call sends only 1 request with both dropped.
        _ = try await rewriter.rewrite(preparedText: "你好", scene: .general, matchedTerms: [], activeBundleID: "app")
        let count2 = bodies.count
        XCTAssertEqual(count2, 4)

        // When HTTP 400 specifically mentions `temperature`, drop temperature FIRST without dropping the thinking patch.
        let tempCache = ThinkingPatchDropCache()
        let tempOnly = try LocalMockServer { body, fd in
            if body.contains("\"temperature\"") {
                let msg = "{\"error\":\"unsupported parameter: temperature\"}"
                LocalMockServer.write(fd, "HTTP/1.1 400 Bad Request\r\nContent-Type: application/json\r\nContent-Length: \(msg.utf8.count)\r\nConnection: close\r\n\r\n\(msg)")
            } else {
                let msg = "{\"choices\":[{\"finish_reason\":\"stop\",\"message\":{\"content\":\"只去温度\"}}]}"
                LocalMockServer.write(fd, "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: \(msg.utf8.count)\r\nConnection: close\r\n\r\n\(msg)")
            }
        }
        defer { tempOnly.stop() }
        var toCfg = preset.defaultConfig
        toCfg.endpoint = tempOnly.url + "/v1/chat/completions"
        let toRW = OpenAICompatibleRewriter(preset: preset, config: toCfg, apiKey: "k", timeoutSeconds: 5, dropCache: tempCache)
        let toRes = try await toRW.rewrite(preparedText: "你好", scene: .general, matchedTerms: [], activeBundleID: "app")
        XCTAssertEqual(toRes?.text, "只去温度")
        XCTAssertTrue(tempCache.shouldDropTemperature(endpoint: toCfg.endpoint, model: toCfg.model))
        XCTAssertFalse(tempCache.shouldDrop(endpoint: toCfg.endpoint, model: toCfg.model))

        // HTTP 400 retry must share the remaining wall-clock budget instead of resetting the timeout (P2-13).
        let slow400 = try LocalMockServer { body, fd in
            usleep(280_000)
            let msg = body.contains("\"thinking\"") ? "{\"error\":\"no thinking\"}" : "{\"error\":\"no temp\"}"
            LocalMockServer.write(fd, "HTTP/1.1 400 Bad Request\r\nContent-Type: application/json\r\nContent-Length: \(msg.utf8.count)\r\nConnection: close\r\n\r\n\(msg)")
        }
        defer { slow400.stop() }
        var scfg = preset.defaultConfig
        scfg.endpoint = slow400.url + "/v1/chat/completions"
        let slowRW = OpenAICompatibleRewriter(preset: preset, config: scfg, apiKey: "k", timeoutSeconds: 0.45, dropCache: ThinkingPatchDropCache())
        let st0 = Date()
        do {
            _ = try await slowRW.rewrite(preparedText: "你好", scene: .general, matchedTerms: [], activeBundleID: "app", timeoutOverride: 0.45)
            XCTFail("Expected RewriteError.timeout")
        } catch let err as RewriteError {
            XCTAssertEqual(err, .timeout)
            XCTAssertLessThan(Date().timeIntervalSince(st0), 0.9)
        }

        // Trickling blank-line heartbeat response must still hit the total wall-clock timeout (P1-5).
        let trickle = try LocalMockServer { _, fd in
            LocalMockServer.write(fd, "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nTransfer-Encoding: chunked\r\nConnection: close\r\n\r\n")
            for _ in 0..<25 {
                if !LocalMockServer.write(fd, "1\r\n\n\r\n") { break }
                usleep(120_000)
            }
        }
        defer { trickle.stop() }
        var tcfg = RewritePresetCatalog.shared.customPreset.defaultConfig
        tcfg.endpoint = trickle.url + "/v1/chat/completions"
        tcfg.model = "m"
        let trickleRW = OpenAICompatibleRewriter(preset: RewritePresetCatalog.shared.customPreset, config: tcfg, apiKey: nil, timeoutSeconds: 0.45)
        let t0 = Date()
        do {
            _ = try await trickleRW.rewrite(preparedText: "你好", scene: .general, matchedTerms: [], activeBundleID: "app", timeoutOverride: 0.45)
            XCTFail("Expected RewriteError.timeout")
        } catch let err as RewriteError {
            XCTAssertEqual(err, .timeout)
            XCTAssertLessThan(Date().timeIntervalSince(t0), 1.6)
        }
    }
}

private final class LocalMockServer: @unchecked Sendable {
    private let listenFD: Int32
    private var stopped = false
    private let lock = NSLock()
    let port: UInt16
    var url: String { "http://127.0.0.1:\(port)" }

    init(handler: @escaping @Sendable (String, Int32) -> Void) throws {
        let fd = Darwin.socket(AF_INET, SOCK_STREAM, 0)
        precondition(fd >= 0)
        var yes: Int32 = 1
        setsockopt(fd, SOL_SOCKET, SO_REUSEADDR, &yes, socklen_t(MemoryLayout<Int32>.size))
        var addr = sockaddr_in()
        addr.sin_len = UInt8(MemoryLayout<sockaddr_in>.size)
        addr.sin_family = sa_family_t(AF_INET)
        addr.sin_addr.s_addr = inet_addr("127.0.0.1")
        addr.sin_port = 0
        let rc = withUnsafePointer(to: &addr) {
            $0.withMemoryRebound(to: sockaddr.self, capacity: 1) {
                Darwin.bind(fd, $0, socklen_t(MemoryLayout<sockaddr_in>.size))
            }
        }
        precondition(rc == 0)
        precondition(Darwin.listen(fd, 16) == 0)
        var bound = sockaddr_in()
        var len = socklen_t(MemoryLayout<sockaddr_in>.size)
        _ = withUnsafeMutablePointer(to: &bound) {
            $0.withMemoryRebound(to: sockaddr.self, capacity: 1) {
                getsockname(fd, $0, &len)
            }
        }
        self.listenFD = fd
        self.port = UInt16(bigEndian: bound.sin_port)
        Thread.detachNewThread { [weak self] in
            while true {
                var caddr = sockaddr_in()
                var clen = socklen_t(MemoryLayout<sockaddr_in>.size)
                let cfd = withUnsafeMutablePointer(to: &caddr) {
                    $0.withMemoryRebound(to: sockaddr.self, capacity: 1) {
                        Darwin.accept(fd, $0, &clen)
                    }
                }
                if cfd < 0 { break }
                var noSigPipe: Int32 = 1
                setsockopt(cfd, SOL_SOCKET, SO_NOSIGPIPE, &noSigPipe, socklen_t(MemoryLayout<Int32>.size))
                Thread.detachNewThread {
                    var data = Data()
                    var buf = [UInt8](repeating: 0, count: 8192)
                    let sep = Data("\r\n\r\n".utf8)
                    var expectedTotal: Int? = nil
                    while true {
                        let n = Darwin.recv(cfd, &buf, buf.count, 0)
                        if n <= 0 { break }
                        data.append(contentsOf: buf[0..<n])
                        if expectedTotal == nil, let r = data.range(of: sep) {
                            let hdr = String(decoding: data[..<r.lowerBound], as: UTF8.self)
                            var contentLen = 0
                            for line in hdr.components(separatedBy: "\r\n") {
                                if line.lowercased().hasPrefix("content-length:") {
                                    contentLen = Int(line.dropFirst("content-length:".count).trimmingCharacters(in: .whitespaces)) ?? 0
                                }
                            }
                            expectedTotal = r.upperBound + contentLen
                        }
                        if let total = expectedTotal, data.count >= total { break }
                    }
                    let body: String
                    if let r = data.range(of: sep) {
                        body = String(decoding: data[r.upperBound...], as: UTF8.self)
                    } else {
                        body = ""
                    }
                    handler(body, cfd)
                    Darwin.close(cfd)
                }
                if let self {
                    self.lock.lock(); let s = self.stopped; self.lock.unlock()
                    if s { break }
                } else { break }
            }
        }
    }

    @discardableResult
    static func write(_ fd: Int32, _ text: String) -> Bool {
        let bytes = Array(text.utf8)
        return bytes.withUnsafeBytes { ptr in
            guard let base = ptr.baseAddress else { return false }
            return Darwin.send(fd, base, bytes.count, 0) == bytes.count
        }
    }

    func stop() {
        lock.lock(); stopped = true; lock.unlock()
        Darwin.close(listenFD)
    }
}
