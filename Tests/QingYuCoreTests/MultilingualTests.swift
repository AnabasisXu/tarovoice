import XCTest
@testable import QingYuCore

final class MultilingualTests: XCTestCase {
    func testPromptPreservesSpokenLanguageAcrossScenesAndTones() throws {
        let input = "请说 Of course, it can. 明日はどうですか？"
        for scene in SceneMode.allCases {
            for intensity in RewriteIntensity.allCases {
                for tone in RewriteToneStyle.allCases {
                    let messages = RewritePromptBuilder.buildMessages(
                        preparedText: input, scene: scene, matchedTerms: [],
                        intensity: intensity, toneStyle: tone
                    )
                    let system = try XCTUnwrap(messages.first?["content"])
                    let user = try XCTUnwrap(messages.last?["content"])
                    XCTAssertTrue(system.contains("保持原语种，不要翻译"))
                    XCTAssertFalse((system + user).contains("中文书面语"))
                    XCTAssertTrue(user.hasSuffix("<transcript>\(input)</transcript>"))
                    let examples = messages.filter { $0["role"] == "assistant" }.compactMap { $0["content"] }
                    XCTAssertTrue(examples.contains("Can you send me the link?"))
                    XCTAssertTrue(examples.contains("明日3時にGitHubで確認します。"))
                }
            }
        }
    }

    func testDefaultOutputAndManualAlternatives() throws {
        struct Case: Decodable {
            let input: String
            let output: String
            let instruction: String?
            let useAI: Bool
        }
        let file = URL(fileURLWithPath: #filePath).deletingLastPathComponent()
            .deletingLastPathComponent().deletingLastPathComponent()
            .appendingPathComponent("eval/dictation_language_cases.json")
        let cases = try JSONDecoder().decode([Case].self, from: Data(contentsOf: file))
        for item in cases {
            var settings = AppSettings()
            settings.rewriteCustomInstruction = item.instruction ?? ""
            let result = ChineseFormatter.format(rawText: item.input, scene: .general, settings: settings,
                                                 entries: [], externalPolishedText: item.output)
            XCTAssertEqual(result.primaryStyle == .aiPolished, item.useAI, item.input)
            if !item.useAI {
                let local = ChineseFormatter.format(rawText: item.input, scene: .general, settings: settings, entries: [])
                XCTAssertEqual(result.primaryText, local.primaryText, item.input)
                XCTAssertTrue(result.candidates.contains { $0.style == .aiPolished && $0.text == item.output }, item.input)
            }
        }
    }

    func testJapaneseSpacingAndEnglishSentenceEndings() {
        XCTAssertEqual(ChineseFormatter.applyCJKSpacing("明日の午後3時に会議です。用GitHub提交"),
                       "明日の午後3時に会議です。用 GitHub 提交")
        let sentence = ChineseFormatter.format(rawText: "Hello world.", scene: .general, settings: AppSettings(), entries: [])
        XCTAssertFalse(sentence.candidates.contains { $0.text.contains(".。") })
        let bare = ChineseFormatter.format(rawText: "Hello world", scene: .general, settings: AppSettings(), entries: [])
        XCTAssertTrue(bare.candidates.contains { $0.text == "Hello world." })
    }

    func testAutomaticAndExplicitLanguages() throws {
        for provider in ASREngineMode.cloudProviders {
            let expected = provider == .googleCloudSTT ? "cmn-Hans-CN" : provider == .deepgram ? "multi" : ""
            XCTAssertEqual(provider.defaultConfig.language, expected, provider.rawValue)
            var saved = provider.defaultConfig
            for lang in ["zh", "en", "ja"] {
                saved.language = lang
                let data = try JSONEncoder().encode(saved)
                XCTAssertEqual(try JSONDecoder().decode(CloudASRConfig.self, from: data).language, lang)
            }
        }
    }
}
