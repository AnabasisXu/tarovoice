import XCTest
@testable import QingYuCore

final class WordPackTests: XCTestCase {
    private struct Cases: Decodable { let fixed, suggested: [[String]]; let untouched: [String] }

    private static let root = URL(fileURLWithPath: #filePath).deletingLastPathComponent()
        .deletingLastPathComponent().deletingLastPathComponent()
    private static let pack = WordPack(try! Data(contentsOf: root.appendingPathComponent("Sources/QingYuApp/Resources/word-pack.txt")))!
    private static let cases = try! JSONDecoder().decode(
        Cases.self, from: Data(contentsOf: root.appendingPathComponent("eval/word_pack_cases.json")))

    private var everything: AppSettings {
        var settings = AppSettings()
        for group in Self.pack.groups { settings.wordPackGroups[group.id] = true }
        return settings
    }

    override func setUp() {
        CommonWords.install(AutoLearnTests.words)
        WordPack.install(Self.pack)
    }

    override func tearDown() {
        CommonWords.install(nil)
        WordPack.install(nil)
    }

    private func store() -> LexiconStore {
        let folder = FileManager.default.temporaryDirectory.appendingPathComponent("wordpack-\(UUID())")
        addTeardownBlock { try? FileManager.default.removeItem(at: folder) }
        return LexiconStore(dataDirectory: folder, seedIfEmpty: false)
    }

    private func write(_ text: String, _ entries: [LexiconEntry], scene: SceneMode = .general) -> String {
        ChineseFormatter.format(rawText: text, scene: scene, settings: AppSettings(), entries: entries).primaryText
    }

    // MARK: The list that ships

    func testTheShippedListIsInOrder() {
        XCTAssertEqual(Self.pack.groups.map(\.id), ["ai", "dev", "brand", "fun", "med"])
        XCTAssertEqual(Self.pack.groups.filter { !$0.isOnByDefault }.map(\.id), ["med"])
        var seen = Set<String>()
        for word in Self.pack.groups.flatMap(\.entries) {
            for spelling in [word.term] + word.aliases {
                XCTAssertTrue(seen.insert(spelling + "\t").inserted, "\(spelling) is listed twice")
                XCTAssertEqual(spelling, spelling.trimmingCharacters(in: .whitespaces))
            }
            for heard in word.aliases {
                XCTAssertNotEqual(CommonWords.shared?.kind(of: heard), .word, "\(heard) is an ordinary word and would always become \(word.term)")
                XCTAssertFalse(word.rejectedAliases?.contains(heard) == true)
            }
        }
        for group in Self.pack.groups { XCTAssertNotEqual(group.title, group.id, "a group without a name") }
    }

    func testMisheardNamesAreFixedAndOrdinarySentencesStayAsTheyAre() {
        let entries = Self.pack.adding(to: [], settings: everything)
        for row in Self.cases.fixed { XCTAssertEqual(write(row[0], entries), row[1]) }
        for text in Self.cases.untouched { XCTAssertEqual(write(text, entries), write(text, []), text) }
    }

    func testWordsThatCouldBeEitherAreLeftToThePolishModel() {
        let entries = Self.pack.adding(to: [], settings: everything)
        for row in Self.cases.suggested {
            XCTAssertTrue(ChineseFormatter.soundHints(in: row[0], entries: entries, settings: AppSettings())
                .contains(.init(heard: row[1], meant: row[2])), row[0])
            XCTAssertEqual(write(row[0], entries), write(row[0], []))
        }
        for text in ["这台质谱仪需要定期校准", "帮我用 google 搜一下", "把文件发给 Laurie 了", "我装了 LM Studio", "The queen has a cloud code."] {
            XCTAssertEqual(ChineseFormatter.soundHints(in: text, entries: entries, settings: AppSettings()), [], text)
        }
    }

    /// Before a release: QINGYU_PACK_TEXTS=sentences.txt swift test --filter WordPackTests
    /// The file has one correct sentence a line, thousands of them. Whatever the pack changes in it is damage.
    func testALongListOfCorrectSentences() throws {
        guard let path = ProcessInfo.processInfo.environment["QINGYU_PACK_TEXTS"] else { throw XCTSkip("no QINGYU_PACK_TEXTS") }
        let entries = Self.pack.adding(to: [], settings: everything)
        for text in try String(contentsOfFile: path, encoding: .utf8).split(separator: "\n").map(String.init) {
            XCTAssertEqual(write(text, entries), write(text, []))
        }
    }

    // MARK: The owner decides

    func testTheOwnersWordsComeFirst() throws {
        let pack = try XCTUnwrap(WordPack(Data("# ai\nRedis = redis | ready s\nKimi = 奇米\n# med off\n司美格鲁肽\n".utf8)))
        var lower = LexiconEntry(term: "redis", category: .custom)
        XCTAssertEqual(pack.adding(to: [lower], settings: AppSettings()).map(\.term), ["redis", "Kimi"])
        lower.aliases = ["奇米"]
        XCTAssertEqual(pack.adding(to: [lower], settings: AppSettings()).last?.aliases, [])

        var own = LexiconEntry(term: "Redis", category: .custom)
        own.rejectedAliases = ["ready s"]
        XCTAssertEqual(pack.adding(to: [own], settings: AppSettings()).first?.aliases, ["redis"])
        own.enabled = false
        XCTAssertEqual(pack.adding(to: [own], settings: AppSettings()).first?.aliases, [])
        XCTAssertEqual(pack.adding(to: [own], settings: AppSettings()).count, 2)

        var settings = AppSettings()
        settings.wordPackGroups = ["ai": false, "med": true]
        XCTAssertEqual(pack.adding(to: [], settings: settings).map(\.term), ["司美格鲁肽"])
    }

    func testWhatWasSwitchedOffStaysOff() throws {
        let s = store()
        XCTAssertEqual(write("我用 redis", s.words), "我用 Redis")
        XCTAssertTrue(s.entries.isEmpty, "the pack is not copied into the owner's lexicon")
        s.setWordPack("Redis", on: false)
        XCTAssertEqual(write("我用 redis", s.words), "我用 redis")
        XCTAssertEqual(LexiconStore(dataDirectory: s.dataDirectory, seedIfEmpty: false).settings.wordPackOff, ["Redis"])
        s.setWordPack("Redis", on: true)
        XCTAssertEqual(write("我用 redis", s.words), "我用 Redis")

        // Deleting a word of one's own does not leave the same one from the pack behind.
        let own = LexiconEntry(term: "Redis", category: .custom)
        s.replaceEntries([own])
        s.deleteEntry(id: own.id)
        XCTAssertEqual(write("我用 redis", s.words), "我用 redis")
    }

    /// Without Redis in the list, redis is still no Reddit.
    func testAWordThatIsOffDoesNotBecomeAnother() {
        for word in Self.pack.groups.flatMap(\.entries) {
            var settings = everything
            settings.wordPackOff = [word.term]
            let entries = Self.pack.adding(to: [], settings: settings)
            for said in ["我们在用 \(word.term) 呢", "我们在用 \(word.term.lowercased()) 呢"] {
                XCTAssertEqual(write(said, entries).lowercased(), write(said, []).lowercased())
                XCTAssertEqual(ChineseFormatter.soundHints(in: said, entries: entries, settings: settings)
                    .filter { word.term.lowercased().contains($0.heard.lowercased()) }.map(\.meant), [], said)
            }
        }
    }

    /// A model on this computer is also told the entries that roughly sound like the sentence, but only the owner's.
    func testTheRoughMatchIsForTheOwnersWords() {
        let entries = Self.pack.adding(to: [], settings: everything)
        for (said, term) in [("这台质谱仪需要定期校准", "智谱"), ("我说的无非就是这些", "得物")] {
            func told(_ entries: [LexiconEntry]) -> [String] {
                ChineseFormatter.prepareForLLM(rawText: said, entries: entries, settings: everything, includeRelatedTerms: true).matchedTerms
            }
            XCTAssertEqual(told(entries), [], said)
            XCTAssertEqual(told([LexiconEntry(term: term, category: .custom)] + entries.filter { $0.term != term }), [term], said)
        }
    }

    func testChangingAWordBackIsRemembered() throws {
        for (ours, said) in [("先装一下 Ollama 再说", "先装一下 olamma 再说"), ("最近在玩绝区零", "最近在玩绝躯灵"), ("后端用 Redis 写", "后端用 redis 写")] {
            let s = store()
            XCTAssertEqual(write(said, s.words), ours)
            s.learn(EditLearning.pairs(before: ours, after: said, raw: said, entries: s.words,
                                       words: try XCTUnwrap(CommonWords.shared), withModel: false), withModel: false)
            XCTAssertEqual(write(said, s.words), said)
        }
    }

    func testCodeKeepsItsLowerCase() {
        XCTAssertEqual(write("pip install django", store().words, scene: .coding), "pip install django")
    }
}
