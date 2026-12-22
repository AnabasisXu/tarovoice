import XCTest
@testable import QingYuCore

final class DictationActionTests: XCTestCase {
    /// Shared with the Windows tests, so both apps send the same request and judge results alike.
    private struct Cases: Decodable {
        struct Check: Decodable { let text: String; let language: TranslationLanguage; let accepted: Bool }
        struct Prompt: Decodable {
            let text: String
            let scene: SceneMode
            let terms: [String]
            let language: TranslationLanguage
            let messages: [[String: String]]
        }
        let checks: [Check]
        let prompts: [Prompt]
    }

    private func cases() throws -> Cases {
        let file = URL(fileURLWithPath: #filePath).deletingLastPathComponent().deletingLastPathComponent()
            .deletingLastPathComponent().appendingPathComponent("eval/translation_cases.json")
        return try JSONDecoder().decode(Cases.self, from: Data(contentsOf: file))
    }

    func testRequestMatchesTheSharedCases() throws {
        for item in try cases().prompts {
            // Ordinary polish settings must not leak in. The extra instruction asks for the opposite here.
            let messages = RewritePromptBuilder.buildMessages(
                preparedText: item.text, scene: item.scene, matchedTerms: item.terms, intensity: .concise, toneStyle: .cold,
                customInstruction: "不要翻译", translation: item.language)
            XCTAssertEqual(messages, item.messages, item.language.rawValue)
        }
    }

    func testOnlyTheRequestedLanguageIsAccepted() throws {
        for item in try cases().checks {
            XCTAssertEqual(ChineseFormatter.translationReviewNote(item.text, language: item.language) == nil, item.accepted, item.text)
        }
    }

    func testTranslationIsUsedWhereOrdinaryPolishWouldHoldItBack() {
        var settings = AppSettings()
        settings.rewriteStrictGuard = true // Compares lengths and Chinese negations, which a translation always changes.
        settings.punctuationStyle = .minimal
        let raw = "嗯，明天下午三点半开会，不要迟到。"
        let result = "We're meeting at 3:30 p.m. tomorrow, so don't be late."
        func format(_ text: String?, _ action: DictationAction?) -> FormatOutput {
            ChineseFormatter.format(rawText: raw, scene: .chat, settings: settings, entries: [],
                                    externalPolishedText: text, action: action)
        }
        XCTAssertNotEqual(format(result, nil).primaryStyle, .aiPolished)
        let english = DictationAction.translate(.english)
        let done = format(result, english)
        XCTAssertEqual(done.primaryText, result, "Chinese chat punctuation must not strip an English sentence")
        XCTAssertEqual(done.primaryStyle, .aiPolished)
        XCTAssertTrue(done.corrections.isEmpty)
        XCTAssertEqual(done.candidates.map(\.style), [.aiPolished, .polished, .raw])
        XCTAssertEqual(ChineseFormatter.recomputeText(rawText: raw, edits: done.edits, settings: settings, scene: .chat,
                                                      action: english), result)

        let untranslated = format("明天下午三点半开会，别迟到。", english)
        XCTAssertNotEqual(untranslated.primaryStyle, .aiPolished)
        XCTAssertTrue(untranslated.candidates.contains { $0.style == .aiPolished }, "still offered for the user to check")

        // Already spoken in the requested language, so the reply repeats it.
        let same = ChineseFormatter.format(rawText: "See you on Monday.", scene: .general, settings: AppSettings(), entries: [],
                                           externalPolishedText: "See you on Monday.", action: english)
        XCTAssertEqual(same.primaryStyle, .aiPolished)
    }

    func testChineseTermsAreNotPutBackIntoATranslation() {
        let entry = LexiconEntry(term: "清语", category: .custom, aliases: ["Qingyu"])
        let out = ChineseFormatter.format(rawText: "清语今天更新了", scene: .general, settings: AppSettings(), entries: [entry],
                                          externalPolishedText: "Qingyu was updated today.", action: .translate(.english))
        XCTAssertEqual(out.primaryText, "Qingyu was updated today.")
    }

    func testAStyleShortcutUsesItsOwnStyleAndTheOrdinaryRules() {
        var settings = AppSettings()
        settings.rewriteToneStyle = .none
        settings.rewriteStrictGuard = true
        settings.punctuationStyle = .spaced
        let raw = "明天下午三点开会，记得带资料，别迟到了。"
        // Much longer than the original: fine for a warm style, too much for plain tidying.
        let warm = "明天下午三点我们开会哦，记得提前带上需要用的资料，路上慢些走，注意时间别迟到啦。"
        func format(_ text: String, _ action: DictationAction?) -> FormatOutput {
            ChineseFormatter.format(rawText: raw, scene: .chat, settings: settings, entries: [], externalPolishedText: text, action: action)
        }
        XCTAssertNotEqual(format(warm, nil).primaryStyle, .aiPolished)
        let done = format(warm, .style(.warm))
        XCTAssertEqual(done.primaryStyle, .aiPolished)
        XCTAssertFalse(done.primaryText.contains("，"), "the chosen punctuation still applies")
        XCTAssertNotEqual(format("明天下午五点开会。", .style(.warm)).primaryStyle, .aiPolished, "facts are still checked")
        let plain = ChineseFormatter.format(rawText: "你好。", scene: .general, settings: AppSettings(), entries: [],
                                            externalPolishedText: "你好。", action: .style(.cold))
        XCTAssertEqual(plain.primaryStyle, .aiPolished, "nothing needed changing")
    }

    func testSettingsKeepTheListAndLeaveOutConflicts() throws {
        var settings = try JSONDecoder().decode(AppSettings.self, from: Data("{}".utf8))
        XCTAssertEqual(settings.mainShortcuts, [.init(action: .translate(.english)), .init(action: .style(.warm))])
        XCTAssertTrue(settings.activeDictationShortcuts.isEmpty, "no key is taken until the user records one")
        XCTAssertEqual(DictationAction.all.count, 11)

        let first = CustomHotkey(key: 49, modifiers: 2, hold: false), second = CustomHotkey(key: 50, modifiers: 2, hold: true)
        settings.setHotkey(first, for: .translate(.english))
        settings.setHotkey(second, for: .style(.warm))
        settings.setHotkey(.init(key: 51, modifiers: 2, hold: false), for: .translate(.japanese))
        XCTAssertEqual(settings.addedShortcuts.map(\.action), [.translate(.japanese)])
        settings.removeShortcut(for: .translate(.japanese))
        XCTAssertTrue(settings.addedShortcuts.isEmpty)
        settings = try JSONDecoder().decode(AppSettings.self, from: JSONEncoder().encode(settings))
        XCTAssertEqual(settings.activeDictationShortcuts, [.init(action: .translate(.english), hotkey: first),
                                                           .init(action: .style(.warm), hotkey: second)])
        XCTAssertNotNil(settings.shortcutProblem(first, for: .style(.cold)), "one key does one thing")
        XCTAssertNil(settings.shortcutProblem(first, for: .translate(.english)), "saving the same key again is fine")

        settings.setHotkey(settings.triggerBinding, for: .translate(.english))
        XCTAssertEqual(settings.activeDictationShortcuts.map(\.action), [.style(.warm)])
        settings.hotkeyPreset = .rightOptionHold
        XCTAssertEqual(settings.activeDictationShortcuts.count, 2, "⌥Space can be pressed while Right Option is held to talk")
        settings.cancelHotkey = settings.hotkey(for: .translate(.english))
        XCTAssertEqual(settings.activeDictationShortcuts.map(\.action), [.style(.warm)])
    }

    func testChangingWhatAKeyDoesAndRemovingIt() {
        var settings = AppSettings()
        let first = CustomHotkey(key: 49, modifiers: 2, hold: false), second = CustomHotkey(key: 50, modifiers: 2, hold: false)
        settings.setHotkey(first, for: .translate(.english))
        settings.setHotkey(second, for: .translate(.korean))
        settings.changeShortcut(.translate(.english), to: .translate(.japanese))
        XCTAssertEqual(settings.mainShortcuts.first, .init(action: .translate(.japanese), hotkey: first))
        settings.changeShortcut(.translate(.japanese), to: .translate(.korean))
        XCTAssertEqual(settings.hotkey(for: .translate(.korean)), second, "another row already does this")
        settings.changeShortcut(.translate(.japanese), to: .style(.cold))
        XCTAssertNil(settings.hotkey(for: .style(.cold)))
        settings.removeShortcut(for: .translate(.japanese))
        XCTAssertEqual(settings.mainShortcuts.first, .init(action: .translate(.japanese)), "the first row stays and only loses its key")
        settings.removeShortcut(for: .translate(.korean))
        XCTAssertEqual(settings.dictationShortcuts.map(\.action), [.translate(.japanese), .style(.warm)])
    }

    /// The Windows app reads and writes the same file format.
    func testSavedFormAndEntriesFromANewerVersion() throws {
        let saved = #"""
        {"dictationShortcuts":[
          {"hotkey":{"key":49,"modifiers":2,"hold":false},"action":{"translate":"korean"}},
          {"hotkey":{"key":50,"modifiers":2,"hold":false},"action":{"translate":"klingon"}},
          {"hotkey":{"key":51,"modifiers":2,"hold":false},"action":{"summarize":"short"}},
          {"hotkey":{"key":52,"modifiers":2,"hold":false},"action":{"style":"none"}},
          {"hotkey":{"key":0,"modifiers":0,"hold":false},"action":{"style":"cold"}},
          {"action":{"style":"poetic"}},
          {"hotkey":{"key":53,"modifiers":2,"hold":false},"action":{"translate":"korean"}},
          "?",
          {"hotkey":{"key":54,"modifiers":2,"hold":true},"action":{"style":"strict"}}
        ]}
        """#
        let list = try JSONDecoder().decode(AppSettings.self, from: Data(saved.utf8)).dictationShortcuts
        XCTAssertEqual(list, [.init(action: .translate(.korean), hotkey: .init(key: 49, modifiers: 2, hold: false)),
                              .init(action: .style(.cold)),
                              .init(action: .style(.strict), hotkey: .init(key: 54, modifiers: 2, hold: true))])
        let encoder = JSONEncoder()
        encoder.outputFormatting = .sortedKeys
        XCTAssertEqual(String(decoding: try encoder.encode(list[2]), as: UTF8.self),
                       #"{"action":{"style":"strict"},"hotkey":{"hold":true,"key":54,"modifiers":2}}"#)
        XCTAssertEqual(String(decoding: try encoder.encode(list[1]), as: UTF8.self), #"{"action":{"style":"cold"}}"#)
        let empty = try JSONDecoder().decode(AppSettings.self, from: Data(#"{"dictationShortcuts":[]}"#.utf8))
        XCTAssertEqual(empty.dictationShortcuts, DictationShortcut.standard)
    }

    @MainActor
    func testAFeatureKeyWorksWhateverAutomaticPolishIsSetTo() {
        let dir = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        defer { try? FileManager.default.removeItem(at: dir) }
        let store = LexiconStore(dataDirectory: dir)
        let pipeline = DictationPipeline(store: store)
        let english = DictationAction.translate(.english)
        func asks(_ text: String, _ action: DictationAction?, in app: String = "test.editor") -> Bool {
            pipeline.shouldAutoPolish(rawText: text, scene: .coding, activeBundleID: app, action: action)
        }
        store.settings.selectRewritePreset("custom")
        XCTAssertFalse(asks("好", english), "no service configured")
        var config = store.settings.rewriteConfig(for: "custom")
        config.endpoint = "http://127.0.0.1:9/v1/chat/completions"
        config.model = "test"
        store.settings.setRewriteConfig(config, for: "custom")
        XCTAssertFalse(store.settings.aiPolishEnabled)
        XCTAssertTrue(asks("好", english))
        XCTAssertTrue(asks(String(repeating: "长", count: 3000), .style(.warm)))
        XCTAssertFalse(asks("好", nil))
        XCTAssertFalse(asks("好", english, in: "com.apple.Terminal"), "private apps never reach a language model")
        XCTAssertEqual(pipeline.makeOpenAIRewriter(action: .style(.warm)).toneStyle, .warm)
        XCTAssertNil(pipeline.makeOpenAIRewriter(action: .style(.warm)).translation)
        XCTAssertEqual(pipeline.makeOpenAIRewriter(action: english).translation, .english)
        XCTAssertEqual(pipeline.makeOpenAIRewriter().toneStyle, .none)
        XCTAssertNil(pipeline.onlineEndpoints(for: "test.editor").polish)
        XCTAssertNotNil(pipeline.onlineEndpoints(for: "test.editor", requested: true).polish)
        XCTAssertNil(pipeline.onlineEndpoints(for: "com.apple.Terminal", requested: true).polish)
        XCTAssertEqual(DictationAction.timeoutSeconds(for: "好"), 12, accuracy: 0.1)
        XCTAssertEqual(DictationAction.timeoutSeconds(for: String(repeating: "长", count: 9000)), 60)
    }
}
