import XCTest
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

        let gemini = catalog.preset(id: "googleGemini")
        XCTAssertEqual(gemini.reusableASR, .googleGemini)
        XCTAssertEqual(gemini.resolvedBodyPatch(for: "gemini-3.5-flash-lite"), ["reasoning_effort": .string("minimal")])
        XCTAssertEqual(gemini.resolvedBodyPatch(for: "gemini-3.8-flash-001"), ["reasoning_effort": .string("low")])
        XCTAssertEqual(gemini.resolvedBodyPatch(for: "gemini-2.5-flash"), ["reasoning_effort": .string("none")])

        let doubao = catalog.preset(id: "volcengineDoubao")
        XCTAssertNil(doubao.reusableASR)

        let llama = catalog.preset(id: "llamaCpp")
        XCTAssertEqual(llama.probe?.ports, [8080, 9931])

        let mlx = catalog.preset(id: "mlx")
        XCTAssertEqual(mlx.resolvedBodyPatch(for: "any"), ["chat_template_kwargs": .object(["enable_thinking": .bool(false)])])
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
        XCTAssertEqual(qwenCfg.model, "qwen-turbo")
        XCTAssertEqual(qwenCfg.credentialMode, .environment)
        XCTAssertEqual(qwenCfg.apiKeyEnvVar, "MY_QWEN_KEY")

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
        cfg.extraBodyJSON = "{\"top_p\": 0.9}"
        let rewriter = OpenAICompatibleRewriter(preset: preset, config: cfg, apiKey: "sk-test")
        let built = try rewriter.buildRequestBody(preparedText: "你好", scene: .general, matchedTerms: [], includeThinkingPatch: true)
        XCTAssertTrue(built.appliedThinkingPatch)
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
    func testPipelineThresholdKeyReuseAndCachedRebuild() async {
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
    }
}
