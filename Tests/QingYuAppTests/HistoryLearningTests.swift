import XCTest
import QingYuCore
@testable import QingYuApp

final class HistoryLearningTests: XCTestCase {
    @MainActor func testPhraseLearningRoundTripAndUndo() async throws {
        let dir = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        defer { try? FileManager.default.removeItem(at: dir) }
        let vm = AppViewModel(dataDirectory: dir, enableSystemHooks: false)
        defer { vm.shutDown() }
        let before = "请用 HY 做时机测试。", after = "请用 AGY 做实机测试。"
        let rec = HistoryRecord(activeAppName: "Test", scene: .general, rawText: "请用 AGY 做时机测试。",
                                finalText: before, selectedStyle: .aiPolished, asrEngineLabel: "stub", asrLatencyMs: 1)
        vm.store.appendHistory(rec)
        let pairs = HistoryCorrection.suggestions(before, after)
        XCTAssertEqual(pairs.map(\.from), ["HY", "时机测试"])
        XCTAssertTrue(vm.reviseHistory(rec, text: after, selected: Set(pairs)))
        let loaded = LexiconStore(dataDirectory: dir)
        let saved = try XCTUnwrap(loaded.history.first)
        XCTAssertEqual(saved.displayText, after)
        XCTAssertEqual(saved.finalText, before)
        XCTAssertEqual(saved.rawText, rec.rawText)
        let next = "等待时机。明天做时机测试。HY WHY HYDRA https://example.com/HY"
        for ai in [nil, next] {
            let out = ChineseFormatter.format(rawText: next, scene: .general, settings: loaded.settings,
                entries: loaded.entries, externalPolishedText: ai)
            XCTAssertEqual(out.primaryText, "等待时机。明天做实机测试。AGY WHY HYDRA https://example.com/HY")
        }
        vm.undoLexiconAction()
        XCTAssertEqual(vm.store.history.first?.displayText, after)
        XCTAssertFalse(vm.store.entries.contains { $0.historyAliases?.contains("HY") == true })
    }

    func testOnlySelectedWordsAndNoGlobalCharacterReplacement() {
        XCTAssertEqual(HistoryCorrection.suggestions("时机测试", "实际测试").first?.from, "时机测试")
        XCTAssertTrue(HistoryCorrection.suggestions("机", "际").isEmpty)
        XCTAssertTrue(HistoryCorrection.suggestions("句子！", "句子。").isEmpty)
        XCTAssertTrue(HistoryCorrection.suggestions("This is a whole sentence", "Completely revised text").isEmpty)
    }
}

extension HistoryLearningTests {
    func testStrictPolishKeepsClauseMeaning() {
        var settings = AppSettings()
        settings.rewriteStrictGuard = true
        for (old, new) in [
            ("不要删除草稿，也不要发送邮件。","不要删除草稿，也发送邮件。"),
            ("给小林 200 元，给小王 300 元。","给小林 300 元，给小王 200 元。"),
            ("Please do not send the document.","Please send the document."),
            ("本番には送信しないでください。","本番には送信してください。")
        ] {
            XCTAssertNotEqual(ChineseFormatter.format(rawText: old, scene: .general,
                settings: settings, entries: [], externalPolishedText: new).primaryStyle, .aiPolished)
        }
    }

    @MainActor func testChangingProviderDoesNotReuseKeyOrCancelUpdate() async throws {
        let dir = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        defer { try? FileManager.default.removeItem(at: dir) }
        let vm = AppViewModel(dataDirectory: dir, enableSystemHooks: false, secretStore: InMemorySecretStore())
        defer { vm.shutDown() }
        let t = Task<Void,Never> { try? await Task.sleep(for: .seconds(5)) }
        vm.updateDownloadTask = t
        vm.selectRewritePreset("custom")
        XCTAssertFalse(t.isCancelled)
        vm.updateRewriteConfig(for: "custom") {
            $0.credentialMode = .sessionOnly
            $0.endpoint = "https://example.invalid/first"
            $0.model = "mock"
        }
        XCTAssertTrue(vm.saveLLMSecret("fixture", for: "custom"))
        XCTAssertEqual(vm.pipeline.resolveLLMCredentials().apiKey, "fixture")
        vm.updateRewriteConfig(for: "custom") { $0.endpoint = "https://second.invalid/chat" }
        XCTAssertFalse(vm.pipeline.resolveLLMCredentials().hasKey)
        vm.updateRewriteConfig(for: "custom") { $0.endpoint = "https://example.invalid/first" }
        XCTAssertEqual(vm.pipeline.resolveLLMCredentials().apiKey, "fixture")
        vm.updateRewriteConfig(for: "custom") { $0.endpoint = "https://example.invalid/?bad=fixture" }
        vm.persistSettings()
        let saved = try String(contentsOf: dir.appendingPathComponent("settings.json"), encoding: .utf8)
        XCTAssertFalse(saved.contains("fixture"))
    }
}
