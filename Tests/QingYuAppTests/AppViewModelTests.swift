import XCTest
import QingYuCore
@testable import QingYuApp

final class AppViewModelTests: XCTestCase {
    @MainActor
    func testManualDraftSurvivesUndo() async throws {
        let dir = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        defer { try? FileManager.default.removeItem(at: dir) }
        let vm = AppViewModel(dataDirectory: dir, enableSystemHooks: false)
        let session = await vm.pipeline.buildSession(rawText: "嗯，我们用 Git Hub。")
        vm.hudMode = .candidates(session)
        vm.updateEditedText("我们用 GitHub。补充说明")
        vm.toggleEdit(id: try XCTUnwrap(session.edits.first { $0.kind == .aliasCorrection }).id)
        guard case .candidates(let edited) = vm.hudMode else { return XCTFail() }
        XCTAssertEqual(edited.editedText, "我们用 Git Hub。补充说明")
        XCTAssertTrue(edited.hasManualEdits)
        XCTAssertTrue(edited.appliedReplacements.isEmpty)
        vm.toggleEdit(id: try XCTUnwrap(session.edits.first { $0.kind == .fillerRemoval }).id)
        guard case .candidates(let twice) = vm.hudMode else { return XCTFail() }
        XCTAssertEqual(twice.editedText, "嗯，我们用 Git Hub。补充说明")
        vm.shutDown()
    }

    @MainActor
    func testCancelledSimulationDoesNotReviveAndResetUndoRestoresRules() async throws {
        let dir = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        defer { try? FileManager.default.removeItem(at: dir) }
        let vm = AppViewModel(dataDirectory: dir, enableSystemHooks: false)
        vm.simulateRawText("已取消")
        vm.dismissHUD()
        await Task.yield()
        XCTAssertEqual(vm.hudMode, .hidden)
        vm.store.replaceAssociations([])
        vm.resetDefaultLexicon()
        XCTAssertFalse(vm.associations.isEmpty)
        vm.undoLexiconAction()
        XCTAssertTrue(vm.associations.isEmpty)
        vm.shutDown()
    }

    @MainActor
    func testOverlappingEditDoesNotSilentlyToggleOrChangeText() async throws {
        let dir = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        defer { try? FileManager.default.removeItem(at: dir) }
        let vm = AppViewModel(dataDirectory: dir, enableSystemHooks: false)
        let session = await vm.pipeline.buildSession(rawText: "用 Git Hub。")
        vm.hudMode = .candidates(session)
        vm.updateEditedText("改用 GitLab。")
        let before = vm.hudMode
        vm.toggleEdit(id: try XCTUnwrap(session.edits.first { $0.kind == .aliasCorrection }).id)
        XCTAssertEqual(vm.hudMode, before)
        XCTAssertNotNil(vm.candidateWarning)
        vm.shutDown()
    }

    @MainActor
    func testSandboxUndoProtectsLaterTypingAndPrivateHistory() async {
        let dir = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        defer { try? FileManager.default.removeItem(at: dir) }
        let vm = AppViewModel(dataDirectory: dir, enableSystemHooks: false)
        let session = await vm.pipeline.buildSession(rawText: "私密测试", activeBundleID: "com.apple.Terminal")
        vm.hudMode = .candidates(session)
        vm.isFloatingPanelVisible = true
        vm.commitCurrentResult()
        XCTAssertEqual(vm.sandboxText, "私密测试")
        XCTAssertTrue(vm.history.isEmpty)
        vm.sandboxText.append("后续输入")
        vm.undoLastCommit()
        XCTAssertEqual(vm.sandboxText, "私密测试后续输入")
        vm.shutDown()
    }

    @MainActor
    func testLatestSimulationWinsWithNoHooksOrExternalCalls() async throws {
        let dir = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        defer { try? FileManager.default.removeItem(at: dir) }
        let vm = AppViewModel(dataDirectory: dir, enableSystemHooks: false)
        vm.simulateRawText("第一条")
        vm.simulateRawText("第二条")
        for _ in 0..<100 where vm.hudMode == .hidden {
            try await Task.sleep(nanoseconds: 5_000_000)
        }
        guard case .candidates(let session) = vm.hudMode else { return XCTFail() }
        XCTAssertEqual(session.rawText, "第二条")
        vm.switchCandidateScene(to: .notes)
        vm.dismissHUD()
        await Task.yield()
        XCTAssertEqual(vm.hudMode, .hidden)
        vm.shutDown()
    }

    @MainActor
    func testCloudSecretNeverPersistsToSettingsJSONAndOnboardingCompletes() async throws {
        let dir = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        defer { try? FileManager.default.removeItem(at: dir) }
        let mem = InMemorySecretStore()
        let vm = AppViewModel(dataDirectory: dir, enableSystemHooks: false, secretStore: mem)
        XCTAssertFalse(vm.settings.hasCompletedOnboarding)
        vm.selectASRProvider(.aliyunQwen)
        vm.setUploadConsent(true, for: .aliyunQwen)
        let fakeSecret = "demo-never-write-to-disk-98765"
        XCTAssertTrue(vm.saveSecret(fakeSecret, for: .aliyunQwen))
        XCTAssertTrue(vm.hasConfiguredSecret(for: .aliyunQwen))
        XCTAssertFalse(vm.hasConfiguredSecret(for: .googleGemini))
        XCTAssertTrue(vm.isProviderQuickReady(.aliyunQwen))
        XCTAssertFalse(vm.isProviderQuickReady(.googleGemini))

        let settingsData = try Data(contentsOf: dir.appendingPathComponent("settings.json"))
        let settingsText = String(decoding: settingsData, as: UTF8.self)
        XCTAssertFalse(settingsText.contains(fakeSecret), "API key must never be serialized into settings.json")

        vm.clearSecret(for: .aliyunQwen)
        XCTAssertFalse(vm.hasConfiguredSecret(for: .aliyunQwen))

        vm.completeOnboarding()
        XCTAssertTrue(vm.settings.hasCompletedOnboarding)
        let reloaded = AppViewModel(dataDirectory: dir, enableSystemHooks: false, secretStore: mem)
        XCTAssertTrue(reloaded.settings.hasCompletedOnboarding)
        vm.shutDown()
        reloaded.shutDown()
    }

    func testRecordingDestinationCannotSwitchCloudProvidersOrEndpoints() {
        var s = AppSettings()
        s.asrMode = .aliyunQwen
        let origin = AudioDestination(settings: s, location: .cloud)
        XCTAssertTrue(origin.permits(origin))
        s.asrMode = .openAICompatibleCloud
        let custom = AudioDestination(settings: s, location: .cloud)
        XCTAssertFalse(origin.permits(custom))
        var cfg = s.cloudConfig(for: s.asrMode)
        cfg.endpoint = "https://second.invalid/audio"
        s.setCloudConfig(cfg, for: s.asrMode)
        XCTAssertFalse(custom.permits(AudioDestination(settings: s, location: .cloud)))
        let local = AudioDestination(settings: s, location: .local)
        XCTAssertTrue(origin.permits(local))
        XCTAssertFalse(local.permits(origin))
    }

    @MainActor
    func testCustomCredentialDoesNotFollowEndpointChanges() throws {
        let dir = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        defer { try? FileManager.default.removeItem(at: dir) }
        let vm = AppViewModel(dataDirectory: dir, enableSystemHooks: false, secretStore: InMemorySecretStore())
        defer { vm.shutDown() }
        let mode = ASREngineMode.openAICompatibleCloud
        vm.selectASRProvider(mode)
        vm.setUploadConsent(true, for: mode)
        XCTAssertTrue(vm.saveSecret("unit-test-only", for: mode))
        XCTAssertTrue(vm.isProviderQuickReady(mode))
        vm.updateCloudConfig(for: mode) { $0.endpoint = "https://second.invalid/audio" }
        XCTAssertFalse(vm.settings.isUploadConsented(for: mode))
        XCTAssertTrue(vm.cloudConfig(for: mode).apiKeyEnvVar.isEmpty)
        vm.setUploadConsent(true, for: mode)
        XCTAssertFalse(vm.hasConfiguredSecret(for: mode))
        XCTAssertFalse(vm.isProviderQuickReady(mode))
        vm.updateCloudConfig(for: mode) { $0.endpoint = "https://second.invalid/audio?key=bad" }
        XCTAssertEqual(vm.cloudConfig(for: mode).endpoint, "https://second.invalid/audio")
        let json = try String(contentsOf: dir.appendingPathComponent("settings.json"), encoding: .utf8)
        XCTAssertFalse(json.contains("?key=bad"))
        XCTAssertFalse(json.contains("unit-test-only"))
    }

    @MainActor
    func testPolishEndpointChangeResetsGrantAndEnvironmentKeyName() {
        let dir = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        defer { try? FileManager.default.removeItem(at: dir) }
        let vm = AppViewModel(dataDirectory: dir, enableSystemHooks: false, secretStore: InMemorySecretStore())
        defer { vm.shutDown() }
        vm.settings.allowExternalTextPolish = true
        vm.persistSettings()
        vm.settings.remoteLLMEndpoint = "https://other.invalid/v1/chat/completions"
        vm.persistSettings()
        XCTAssertFalse(vm.store.settings.allowExternalTextPolish)
        XCTAssertTrue(vm.store.settings.remoteLLMKeyEnvVar.isEmpty)
        vm.settings.remoteLLMEndpoint += "?key=bad"
        vm.persistSettings()
        XCTAssertEqual(vm.settings.remoteLLMEndpoint, "https://other.invalid/v1/chat/completions")
    }
}
