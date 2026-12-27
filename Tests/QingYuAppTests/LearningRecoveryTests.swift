import XCTest

@testable import QingYuApp
@testable import QingYuCore

@MainActor final class LearningRecoveryTests: XCTestCase {
    override func setUp() async throws { AppViewModel.installCommonWords() }
    override func tearDown() async throws { CommonWords.install(nil) }
    func viewModel() -> AppViewModel {
        let dir = FileManager.default.temporaryDirectory.appendingPathComponent("tv-audit-\(UUID())")
        addTeardownBlock { try? FileManager.default.removeItem(at: dir) }
        return AppViewModel(
            dataDirectory: dir, enableSystemHooks: false, secretStore: InMemorySecretStore())
    }
    func learn(_ vm: AppViewModel) {
        vm.learn(from: [
            EditTracker.Result(typed: "拿云栖录去测", raw: "拿云栖录去测", kept: "拿云栖木去测", hasty: false)
        ])
    }
    func testOldUndoKeepsNewLearning() async throws {
        let vm = viewModel()
        vm.saveEntry(LexiconEntry(term: "OlderTestWord", category: .custom))
        learn(vm)
        XCTAssertTrue(vm.entries.contains { $0.term == "云栖木" })
        vm.undoLexiconAction()
        let after = LexiconStore(dataDirectory: vm.store.dataDirectory)
        XCTAssertFalse(after.entries.contains { $0.term == "OlderTestWord" })
        XCTAssertTrue(after.learned.contains { $0.to == "云栖木" && $0.state == .learned })
        XCTAssertTrue(after.entries.contains { $0.term == "云栖木" }, "new word lost after undo")
    }
    func testUndoLearnedKeepsRecreatedWord() async throws {
        let vm = viewModel()
        learn(vm)
        let news = try XCTUnwrap(vm.store.learned.first)
        let original = try XCTUnwrap(vm.entries.first { $0.term == "云栖木" })
        vm.deleteEntry(id: original.id)
        let replacement = LexiconEntry(term: "云栖木", category: .custom, pinned: true, note: "独立添加")
        vm.saveEntry(replacement)
        XCTAssertTrue(vm.store.learned.contains { $0.id == news.id && $0.state == .learned })
        XCTAssertTrue(vm.entries.contains { $0.id == replacement.id })
        vm.undoLearned(news)
        XCTAssertTrue(
            LexiconStore(dataDirectory: vm.store.dataDirectory).entries.contains {
                $0.id == replacement.id
            }, "different manually created UUID removed")
    }
    func testEditorMerge() async throws {
        let vm = viewModel()
        let a = LexiconEntry(term: "CloudTreeA", category: .custom, aliases: ["aliasA"], lastUsedAt: LexiconEntry.now)
        let b = LexiconEntry(term: "CloudTreeB", category: .custom, aliases: ["aliasB"], lastUsedAt: LexiconEntry.now)
        vm.saveEntry(a)
        vm.saveEntry(b)
        let draft = LexiconEntry(id: a.id, term: b.term, category: .custom, aliases: a.aliases)
        XCTAssertTrue(
            vm.store.detectConflicts(for: draft, ignoringID: a.id).contains { $0.severity == .error })
        vm.saveEntry(draft)
        let rows = LexiconStore(dataDirectory: vm.store.dataDirectory).entries.filter {
            $0.term == b.term
        }
        XCTAssertEqual(rows.count, 1, "merge left two rows with the same term")
        XCTAssertEqual(rows.first?.id, b.id)
        XCTAssertEqual(Set(rows.first?.aliases ?? []), ["aliasA", "aliasB"])
        vm.undoLexiconAction()
        XCTAssertTrue(vm.entries.contains(a) && vm.entries.contains(b))
    }
    func testUndoDismissedDoubtRestoresOffer() async throws {
        let vm = viewModel()
        vm.learn(from: [
            EditTracker.Result(typed: "把 boat 重启一下", raw: "把 boat 重启一下", kept: "把 Bot 重启一下", hasty: false)
        ])
        let words = try XCTUnwrap(CommonWords.shared)
        func offers() -> [LexiconDoubt] {
            LexiconDoubt.find(entries: vm.entries, history: [], learned: vm.store.learned, words: words)
        }
        let doubt = try XCTUnwrap(offers().first)
        vm.resolve(doubt, accept: false)
        XCTAssertTrue(offers().isEmpty)
        vm.undoLexiconAction()
        XCTAssertTrue(offers().contains(doubt), "dismissal kept despite undo")
    }
    func testLearnFailureIsNotSuccess() async throws {
        let vm = viewModel()
        let f = vm.store.dataDirectory.appendingPathComponent("lexicon.json")
        try FileManager.default.removeItem(at: f)
        try FileManager.default.createDirectory(at: f, withIntermediateDirectories: false)
        let news = vm.store.learn([EditPair(from: "云栖录", to: "云栖木", certain: true)])
        XCTAssertNotNil(vm.store.lastPersistenceError)
        XCTAssertFalse(vm.store.entries.contains { $0.term == "云栖木" })
        XCTAssertTrue(news.isEmpty, "reported a learned word after failed write")
    }
    func testLearningLogFailureRestoresLexicon() async throws {
        let vm = viewModel()
        let dir = vm.store.dataDirectory
        try FileManager.default.createDirectory(
            at: dir.appendingPathComponent("learned.json"), withIntermediateDirectories: false)
        let news = vm.store.learn([EditPair(from: "云栖录", to: "云栖木", certain: true)])
        XCTAssertTrue(news.isEmpty)
        XCTAssertNotNil(vm.store.lastPersistenceError)
        XCTAssertFalse(LexiconStore(dataDirectory: dir).entries.contains { $0.term == "云栖木" })
    }
    func testUndoAssociationKeepsLaterLearning() async throws {
        let vm = viewModel()
        let rule = try XCTUnwrap(vm.associations.first)
        vm.deleteAssociation(id: rule.id)
        learn(vm)
        vm.undoLexiconAction()
        XCTAssertTrue(vm.associations.contains(rule))
        XCTAssertTrue(vm.entries.contains { $0.term == "云栖木" })
    }
    func testUndoNewEntryAfterUsage() async throws {
        let vm = viewModel()
        let entry = LexiconEntry(term: "云栖木", aliases: ["原别名"])
        vm.saveEntry(entry)
        vm.store.recordUsage(in: entry.term)
        vm.undoLexiconAction()
        XCTAssertFalse(vm.entries.contains { $0.id == entry.id })
    }

    func testUndoNewEntryOnlyRemovesOriginalAlias() async throws {
        let vm = viewModel()
        vm.saveEntry(LexiconEntry(term: "云栖木", aliases: ["原别名"]))
        learn(vm)
        vm.undoLexiconAction()
        XCTAssertEqual(vm.entries.first { $0.term == "云栖木" }?.aliases, ["云栖录"])
    }

    func testUndoDeletionCombinesRelearnedWord() async throws {
        let vm = viewModel()
        let entry = LexiconEntry(term: "云栖木", aliases: ["原别名"], pinned: true, note: "手工备注")
        vm.saveEntry(entry)
        vm.deleteEntry(id: entry.id)
        learn(vm)
        let correction = try XCTUnwrap(vm.store.learned.first)
        vm.undoLexiconAction()
        let rows = vm.entries.filter { $0.term == entry.term }
        XCTAssertEqual(rows.count, 1)
        let restored = try XCTUnwrap(rows.first)
        XCTAssertEqual(restored.id, entry.id)
        XCTAssertEqual(restored.note, entry.note)
        XCTAssertTrue(restored.pinned)
        XCTAssertEqual(Set(restored.aliases), ["原别名", "云栖录"])
        vm.undoLearned(correction)
        XCTAssertEqual(vm.entries.first { $0.id == entry.id }?.aliases, ["原别名"])
    }

    func testUndoPinKeepsLaterAliasAndUsage() async throws {
        let vm = viewModel()
        let word = LexiconEntry(term: "云栖木", category: .custom)
        vm.saveEntry(word)
        vm.toggleEntryPinned(id: word.id)
        vm.store.recordUsage(in: word.term)
        learn(vm)
        vm.undoLexiconAction()
        let saved = try XCTUnwrap(
            LexiconStore(dataDirectory: vm.store.dataDirectory).entries.first { $0.id == word.id })
        XCTAssertFalse(saved.pinned)
        XCTAssertTrue(saved.aliases.contains("云栖录"))
        XCTAssertGreaterThan(saved.frequency, word.frequency)
    }
    func testUndoLeavesSubsequentRejectionIntact() async throws {
        let vm = viewModel()
        learn(vm)
        let id = try XCTUnwrap(vm.store.learned.first?.id)
        vm.saveEntry(LexiconEntry(term: "独立手工词"))
        vm.store.undoLearned(id)
        vm.syncFromStore()
        vm.undoLexiconAction()
        XCTAssertFalse(vm.entries.contains { $0.term == "云栖木" })
        XCTAssertEqual(vm.store.learned.first?.state, .undone)
    }
    func testPrivateCandidatesSurviveNewDictations() async throws {
        let vm = viewModel()
        let target = FocusTarget(pid: 999997, bundleID: "com.bitwarden.desktop", appName: "Test")
        for word in ["模拟第一句", "模拟第二句"] {
            let s = await vm.pipeline.buildRuleSession(
                rawText: word, audioDurationMs: 1200, activeBundleID: target.bundleID, target: target)
            XCTAssertTrue(s.isPrivateApp)
            vm.hudMode = .candidates(s)
            vm.startRecording(inSandbox: true)
            vm.dismissHUD()
        }
        XCTAssertTrue(vm.history.isEmpty)
        vm.restoreUnconfirmedResult()
        guard case .candidates(let restored) = vm.hudMode else { return XCTFail("no recovery") }
        let latest = restored.rawText
        vm.dismissHUD()
        vm.restoreUnconfirmedResult()
        guard case .candidates(let old) = vm.hudMode else {
            return XCTFail("only one of two sentences left: " + latest)
        }
        XCTAssertNotEqual(old.rawText, latest)
    }
    func testObserverShutsDownAfterOptOut() async throws {
        let vm = viewModel()
        let target = FocusTarget(pid: 999997, bundleID: "example.fake", appName: "Test")
        defer { vm.editObserver.shutDown() }
        vm.editObserver.pasted("示例", raw: "示例", into: target)
        func active() -> Bool { vm.editObserver.isFollowing }
        XCTAssertTrue(active())
        vm.settings.learnFromEdits = false
        XCTAssertTrue(vm.persistSettings())

        XCTAssertFalse(active(), "observer still active after opt out")
    }
    func testObserverShutsDownAfterPrivacyChange() async throws {
        let vm = viewModel()
        let target = FocusTarget(pid: 999997, bundleID: "example.fake", appName: "Test")
        defer { vm.editObserver.shutDown() }
        vm.editObserver.pasted("示例", raw: "示例", into: target)
        vm.settings.privateAppBundleIDs.append(target.bundleID)
        XCTAssertTrue(vm.persistSettings())

        XCTAssertTrue(vm.pipeline.isPrivateApp(bundleID: target.bundleID))
        XCTAssertFalse(vm.editObserver.isFollowing, "observer still active after private list change")
    }
}

extension LearningRecoveryTests {
    func testJSONRoundTrip() async throws {
        let from = viewModel().store
        let to = viewModel().store
        from.replaceEntries([])
        to.replaceEntries([])
        let old = "请用 HY 做时机测试。"
        let new = "请用 AGY 做实机测试。"
        let rec = HistoryRecord(
            activeAppName: "Test", scene: .general, rawText: old, finalText: old, selectedStyle: .raw,
            asrEngineLabel: "stub", asrLatencyMs: 1)
        from.appendHistory(rec)
        XCTAssertEqual(
            from.reviseHistory(
                id: rec.id, text: new, selected: Set(HistoryCorrection.suggestions(old, new))), 2)
        let name = EditPair(from: "实验", to: "时砚", certain: true, ordinary: true)
        XCTAssertEqual(from.learn([name], withModel: true).count, 1)
        var no = LexiconEntry(term: "云栖木", category: .custom)
        no.rejectedAliases = ["云栖录"]
        from.replaceEntries(from.entries + [no])
        let data = try from.exportJSONData()
        let text = try XCTUnwrap(String(data: data, encoding: .utf8))
        XCTAssertTrue(
            text.contains("heardAs") && text.contains("historyAliases")
                && text.contains("rejectedAliases"))
        let result = to.applyImportPreview(to.previewImport(text, fileExtension: "json"))
        XCTAssertEqual(result.added, 4)
        let after = LexiconStore(dataDirectory: to.dataDirectory)
        func render(_ s: LexiconStore) -> String {
            ChineseFormatter.format(
                rawText: old, scene: .general, settings: s.settings, entries: s.entries,
                externalPolishedText: old
            ).primaryText
        }
        XCTAssertEqual(after.entries.first { $0.term == "时砚" }?.heardAs, ["实验"])
        XCTAssertEqual(after.entries.first { $0.term == "云栖木" }?.rejectedAliases, ["云栖录"])
        XCTAssertEqual(after.entries.first { $0.term == "AGY" }?.historyAliases, ["HY"])
        XCTAssertEqual(render(from), new)
        XCTAssertEqual(render(from), render(after))
        to.replaceEntries([LexiconEntry(term: "AGY", category: .custom, aliases: ["HY"])])
        XCTAssertEqual(to.applyImportPreview(to.previewImport(text, fileExtension: "json")).merged, 1)
        XCTAssertEqual(to.entries.first { $0.term == "AGY" }?.historyAliases, ["HY"])
        XCTAssertEqual(to.applyImportPreview(to.previewImport(text, fileExtension: "json")).merged, 0)
    }
    func testFailureKeepsDraft() async throws {
        let vm = viewModel()
        let f = vm.store.dataDirectory.appendingPathComponent("history.json")
        try FileManager.default.createDirectory(at: f, withIntermediateDirectories: false)
        let s = await vm.pipeline.buildRuleSession(rawText: "模拟一段尚未保存的内容", audioDurationMs: 1200)
        vm.hudMode = .candidates(s)
        vm.startRecording(inSandbox: true)
        vm.dismissHUD()
        XCTAssertNotNil(vm.store.lastPersistenceError)
        XCTAssertFalse(vm.statusBanner?.contains("已保存") == true, "failed to write but promised success")
        XCTAssertEqual(vm.unconfirmedResult?.id, s.id)
    }
}
