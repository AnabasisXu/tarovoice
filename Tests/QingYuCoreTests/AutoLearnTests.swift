import XCTest
@testable import QingYuCore

final class AutoLearnTests: XCTestCase {
    private struct Cases: Decodable {
        struct Learn: Decodable { let name, before, after: String; let raw: String?; let terms: [String]?; let pairs: [[Value]] }
        struct Sound: Decodable { let text: String; let terms: [String]; let result: String }
        enum Value: Decodable {
            case text(String), flag(Bool)
            init(from decoder: Decoder) throws {
                let c = try decoder.singleValueContainer()
                if let flag = try? c.decode(Bool.self) { self = .flag(flag) } else { self = .text(try c.decode(String.self)) }
            }
            var text: String { if case .text(let s) = self { s } else { "" } }
            var flag: Bool { if case .flag(let b) = self { b } else { false } }
        }
        let learn: [Learn]
        let sound: [Sound]
    }

    private static let root = URL(fileURLWithPath: #filePath).deletingLastPathComponent()
        .deletingLastPathComponent().deletingLastPathComponent()
    static let words = CommonWords(try! Data(contentsOf: root.appendingPathComponent("Sources/QingYuApp/Resources/common-words.txt")))!
    private static let cases = try! JSONDecoder().decode(
        Cases.self, from: Data(contentsOf: root.appendingPathComponent("eval/auto_learn_cases.json")))

    override func setUp() { CommonWords.install(Self.words) }
    override func tearDown() { CommonWords.install(nil) }

    /// "Term<learned alias" and "Term!rejected alias".
    private func entry(_ spec: String) -> LexiconEntry {
        let parts = spec.split(whereSeparator: { "<!".contains($0) }).map(String.init)
        var entry = LexiconEntry(term: parts[0], category: .custom, aliases: spec.contains("<") ? [parts[1]] : [])
        if spec.contains("<") { entry.historyAliases = [parts[1]] }
        if spec.contains("!") { entry.rejectedAliases = [parts[1]] }
        return entry
    }

    private func store() -> LexiconStore {
        LexiconStore(dataDirectory: FileManager.default.temporaryDirectory.appendingPathComponent("autolearn-\(UUID())"),
                     seedIfEmpty: false)
    }

    func testWordList() {
        let w = Self.words
        for word in ["the", "terrible", "Boat", "商会", "测试", "a"] { XCTAssertEqual(w.kind(of: word), .word, word) }
        for name in ["GitHub", "groq", "Telegram".lowercased() == "telegram" ? "kodak" : ""] { XCTAssertEqual(w.kind(of: name), .name, name) }
        for unknown in ["terroberg", "gutuup", "云栖木", "清语", "", "zzzz", "aaaa"] { XCTAssertNil(w.kind(of: unknown), unknown) }
        XCTAssertNil(CommonWords(Data("one block".utf8)))
    }

    func testLearnCases() {
        for c in Self.cases.learn {
            let got = EditLearning.pairs(before: c.before, after: c.after, raw: c.raw,
                                         entries: (c.terms ?? []).map(entry), words: Self.words)
            let want = c.pairs.map { EditPair(from: $0[0].text, to: $0[1].text, certain: $0[2].flag, reverts: $0.count > 3) }
            XCTAssertEqual(got, want, c.name)
        }
    }

    func testSoundCases() {
        for c in Self.cases.sound {
            let out = ChineseFormatter.format(rawText: c.text, scene: .general, settings: AppSettings(), entries: c.terms.map(entry))
            // Spacing between scripts is the typographer's business, not this test's.
            func plain(_ s: String) -> String { s.replacingOccurrences(of: " ", with: "").trimmingCharacters(in: .punctuationCharacters) }
            XCTAssertEqual(plain(out.primaryText), plain(c.result), c.text)
        }
    }

    func testSoundAlikeCanBeSwitchedOffAndUndone() {
        var settings = AppSettings()
        let entries = [entry("TaroBird")]
        let on = ChineseFormatter.format(rawText: "先看 terroberg 的问题", scene: .general, settings: settings, entries: entries)
        XCTAssertEqual(on.appliedReplacements.map(\.original), ["terroberg"])
        var edits = on.edits
        for i in edits.indices where edits[i].original == "terroberg" { edits[i].applied = false }
        XCTAssertTrue(ChineseFormatter.recomputeText(rawText: "先看 terroberg 的问题", edits: edits, settings: settings, scene: .general).contains("terroberg"))
        settings.fixSoundAlikes = false
        XCTAssertTrue(ChineseFormatter.format(rawText: "先看 terroberg 的问题", scene: .general, settings: settings, entries: entries)
            .primaryText.contains("terroberg"))
        CommonWords.install(nil)
        XCTAssertTrue(ChineseFormatter.format(rawText: "先看 terroberg 的问题", scene: .general, settings: AppSettings(), entries: entries)
            .primaryText.contains("terroberg"))
    }

    func testStoreLearnsUndoesAndPersists() {
        let s = store()
        let sure = EditPair(from: "terroberg", to: "TaroBird", certain: true)
        XCTAssertEqual(s.learn([sure]).map(\.to), ["TaroBird"])
        XCTAssertEqual(s.entries.first?.aliases, ["terroberg"])
        XCTAssertTrue(s.learn([sure]).isEmpty, "already learned")

        let reloaded = LexiconStore(dataDirectory: s.dataDirectory, seedIfEmpty: false)
        XCTAssertEqual(reloaded.learned.first?.state, .learned)
        reloaded.undoLearned(reloaded.learned[0].id)
        XCTAssertTrue(reloaded.entries.isEmpty, "the entry only existed because of the mistake")
        XCTAssertTrue(reloaded.learn([sure]).isEmpty, "undone once means never again")
        XCTAssertTrue(reloaded.entries.isEmpty)
    }

    func testOrdinaryAndHastyWordsNeedTwoCorrections() {
        let s = store()
        let boat = EditPair(from: "boat", to: "Bot", certain: false)
        XCTAssertTrue(s.learn([boat]).isEmpty)
        XCTAssertTrue(s.entries.isEmpty)
        XCTAssertEqual(s.learn([boat]).map(\.from), ["boat"])
        XCTAssertEqual(s.entries.first?.term, "Bot")

        let cut = EditPair(from: "gutuup", to: "GitHu", certain: true)
        XCTAssertTrue(s.learn([cut], hasty: true).isEmpty, "the last letter may be missing")
        s.clearHistory()
        XCTAssertFalse(s.learned.contains { $0.state == .waiting })
    }

    func testChangingBackRemovesTheRule() {
        let s = store()
        s.upsertEntry(LexiconEntry(term: "TaroBird", category: .custom, aliases: ["Telegram"]))
        let news = s.learn([EditPair(from: "TaroBird", to: "Telegram", certain: true, reverts: true)])
        XCTAssertEqual(news.map(\.state), [.undone])
        XCTAssertEqual(s.entries[0].aliases, [])
        XCTAssertEqual(s.entries[0].rejectedAliases, ["Telegram"])
        XCTAssertTrue(s.learn([EditPair(from: "TaroBird", to: "Telegram", certain: true, reverts: true)]).isEmpty)
    }

    func testDoubts() {
        var odd = LexiconEntry(term: "tarobird", category: .custom, aliases: ["Telegram", "terroberg"])
        odd.historyAliases = ["Telegram", "terroberg"]
        let s = store()
        s.replaceEntries([odd, LexiconEntry(term: "WorkBuddy", category: .custom),
                          LexiconEntry(term: "TaroVoice", category: .custom)])
        s.learn([EditPair(from: "boat", to: "Bot", certain: false)])
        for _ in 0..<2 {
            s.appendHistory(HistoryRecord(activeAppName: "", scene: .general, rawText: "打开 walkbunny 和 terrovoice 看看", finalText: "",
                                          selectedStyle: .raw, asrEngineLabel: "", engineLocation: .local, asrLatencyMs: 0))
        }
        func find(fixes: Bool = true) -> [LexiconDoubt] {
            LexiconDoubt.find(entries: s.entries, history: s.history, learned: s.learned, words: Self.words, fixesSoundAlikes: fixes)
        }
        XCTAssertEqual(find(fixes: false).count, find().count + 1, "what is corrected anyway is no question")
        XCTAssertEqual(find().map(\.kind), [.oddRule(from: "Telegram", to: "tarobird"), .misheard(from: "boat", to: "Bot"),
                                            .misheard(from: "walkbunny", to: "WorkBuddy")])
        XCTAssertTrue(s.acceptDoubt(find()[0]))
        XCTAssertEqual(s.entries.first { $0.term == "tarobird" }?.aliases, ["terroberg"])
        s.dismissDoubt(find()[0])
        XCTAssertTrue(s.acceptDoubt(find()[0]))
        XCTAssertEqual(s.entries.first { $0.term == "WorkBuddy" }?.aliases, ["walkbunny"])
        XCTAssertTrue(find().isEmpty)
    }

    // MARK: - Following the field

    func testTrackerFollowsTheTypedText() {
        var t = EditTracker()
        _ = t.update("前面 先看 terroberg 吧 后面", at: 0)
        XCTAssertTrue(t.adopt("先看 terroberg 吧", raw: "raw", caret: 17))
        _ = t.update("更前面 先看 terroberg 吧 后面", at: 1)
        _ = t.update("更前面 先看  吧 后面", at: 2)
        _ = t.update("更前面 先看 TaroBird 吧 后面还有", at: 3)
        XCTAssertEqual(t.settle(at: 5), [.init(typed: "先看 terroberg 吧", raw: "raw", kept: "先看 TaroBird 吧", hasty: false)])
        XCTAssertTrue(t.settle(at: 6).isEmpty, "each change is reported once")
    }

    func testTrackerReportsTheTextBeforeItWasSent() {
        var t = EditTracker()
        _ = t.update("看 terroberg", at: 0)
        XCTAssertTrue(t.adopt("看 terroberg", raw: "", caret: nil))
        _ = t.update("看 TaroBird", at: 2)
        XCTAssertEqual(t.update("", at: 4).map(\.kept), ["看 TaroBird"])
        XCTAssertTrue(t.isEmpty)

        _ = t.update("看 terroberg", at: 10)
        XCTAssertTrue(t.adopt("看 terroberg", raw: "", caret: nil))
        _ = t.update("看 TaroBir", at: 12)
        XCTAssertEqual(t.update("", at: 12.1).map(\.hasty), [true])

        _ = t.update("没改过", at: 20)
        XCTAssertTrue(t.adopt("没改过", raw: "", caret: nil))
        XCTAssertTrue(t.update("", at: 22).isEmpty)

        _ = t.update("看 terroberg", at: 30)
        XCTAssertTrue(t.adopt("看 terroberg", raw: "", caret: nil))
        _ = t.update("看 TaroBird", at: 32)
        XCTAssertEqual(t.update("Message Claude…", at: 34).map(\.kept), ["看 TaroBird"], "a chat box shows its hint again")
        XCTAssertTrue(t.update("", at: 36).allSatisfy { $0.kept == "Message Claude…" })
    }

    func testTrackerHandlesTwoDictationsAndAnotherDraft() {
        var t = EditTracker()
        _ = t.update("一 gutuup。", at: 0)
        XCTAssertTrue(t.adopt("一 gutuup。", raw: "", caret: 9))
        _ = t.update("一 gutuup。二 opas。", at: 2)
        XCTAssertTrue(t.adopt("二 opas。", raw: "", caret: 16))
        _ = t.update("一 GitHub。二 opas。", at: 4)
        _ = t.update("一 GitHub。二 Opus。", at: 6)
        XCTAssertEqual(t.update("别的聊天里的草稿", at: 9).map(\.kept), ["一 GitHub。", "二 Opus。"])
        XCTAssertTrue(t.isEmpty)
    }

    func testTrackerSeparatesACorrectionFromTheNextDictation() {
        var t = EditTracker()
        _ = t.update("先看 terroberg 的问题", at: 0)
        XCTAssertTrue(t.adopt("先看 terroberg 的问题", raw: "", caret: 16))
        _ = t.update("先看 TaroBird 的问题。再看 opas", at: 3)
        XCTAssertTrue(t.adopt("。再看 opas", raw: "", caret: 23))
        XCTAssertEqual(t.settle(at: 5).map(\.kept), ["先看 TaroBird 的问题"])
        _ = t.update("先看 TaroBird 的问题。再看 Opus", at: 6)
        XCTAssertEqual(t.settle(at: 8).map(\.kept), ["。再看 Opus"])
    }

    func testTrackerNeedsAnUnambiguousPlace() {
        var t = EditTracker()
        _ = t.update("好 好", at: 0)
        XCTAssertFalse(t.adopt("好", raw: "", caret: nil))
        XCTAssertFalse(t.adopt("不在里面", raw: "", caret: 3))
        XCTAssertTrue(t.adopt("好", raw: "", caret: 3))
    }
}
