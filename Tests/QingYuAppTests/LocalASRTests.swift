import Foundation
import XCTest
@testable import QingYuApp

final class LocalASRTests: XCTestCase {
    func testSenseVoiceSetupIsIndependentOfQwen() {
        let prompt = LocalSetup.senseVoicePrompt
        XCTAssertTrue(prompt.contains(LocalSetup.guideURL.absoluteString + "#sensevoice"))
        XCTAssertTrue(prompt.contains("18413"))
        XCTAssertTrue(prompt.contains("SenseVoice"))
        XCTAssertFalse(prompt.contains("千问"))
        XCTAssertFalse(prompt.contains("18412"))
        XCTAssertFalse(prompt.contains("\n"))
        XCTAssertTrue(LocalSetup.senseVoiceModelURL.absoluteString.contains("sense-voice"))
        XCTAssertNotEqual(LocalSetup.modelURL, LocalSetup.senseVoiceModelURL)
    }

    func testParaformerSetupIsIndependentOfOtherModels() {
        let prompt = LocalSetup.paraformerPrompt
        XCTAssertTrue(prompt.contains(LocalSetup.guideURL.absoluteString + "#paraformer"))
        XCTAssertTrue(prompt.contains("Paraformer") && prompt.contains("18415"))
        XCTAssertFalse(prompt.contains("千问") || prompt.contains("SenseVoice") || prompt.contains("\n"))
        XCTAssertTrue(LocalSetup.paraformerModelURL.absoluteString.contains("paraformer-zh-small"))
    }

    func testTinyASRSetupIsIndependentOfOtherModels() {
        let prompt = LocalSetup.tinyASRPrompt
        XCTAssertTrue(prompt.contains(LocalSetup.guideURL.absoluteString + "#tinyasr"))
        XCTAssertTrue(prompt.contains("TinyASR") && prompt.contains("18416"))
        XCTAssertFalse(prompt.contains("千问") || prompt.contains("SenseVoice") || prompt.contains("\n"))
        XCTAssertTrue(LocalSetup.tinyASRModelURL.absoluteString.contains("TelegramMessenger/TinyASR"))
    }

    func testSeparateRuntimeAndWeightsDiscovery() throws {
        let fs = FileManager.default
        let home = fs.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        defer { try? fs.removeItem(at: home) }
        func file(_ path: String, _ contents: String = "fixture") throws {
            let file = home.appendingPathComponent(path)
            try fs.createDirectory(at: file.deletingLastPathComponent(), withIntermediateDirectories: true)
            try Data(contents.utf8).write(to: file)
        }
        let folder = ".cache/huggingface/hub/models--Qwen--Qwen3-ASR-0.6B/snapshots/abcdef"
        XCTAssertNil(LocalASRInstallation.discover(home: home).model)
        let config = #"{"model_type":"qwen3_asr"}"#
        try file(folder + "/config.json", config)
        try file(folder + "/model.safetensors.index.json", #"{"weight_map":{"a":"a.safetensors","b":"b.safetensors"}}"#)
        try file(folder + "/a.safetensors")
        XCTAssertNil(LocalASRInstallation.discover(home: home).model)
        try file(folder + "/b.safetensors")
        let justModel = LocalASRInstallation.discover(home: home)
        XCTAssertNotNil(justModel.model)
        XCTAssertFalse(justModel.complete)
        let env = "qwen3-asr-server/.venv"
        try file(env + "/bin/python3")
        try fs.setAttributes([.posixPermissions: 0o700], ofItemAtPath: home.appendingPathComponent(env + "/bin/python3").path)
        XCTAssertNil(LocalASRInstallation.discover(home: home).python)
        try file(env + "/lib/python3.12/site-packages/mlx_qwen3_asr/__init__.py")
        XCTAssertTrue(LocalASRInstallation.discover(home: home).complete)
        try file("指定 目录/config.json", #"{"model_type":"qwen3"}"#)
        try file("指定 目录/model.safetensors")
        XCTAssertFalse(LocalASRInstallation.isModelFolder(home.appendingPathComponent("指定 目录")))
        try file("指定 目录/config.json", config)
        try file("Library/Application Support/QingYuIME/LocalASR/selected-model.txt", home.appendingPathComponent("指定 目录").path)
        XCTAssertEqual(LocalASRInstallation.discover(home: home).model?.lastPathComponent, "指定 目录")
    }

    @MainActor
    func testPreviewsAndMocksNeverRegisterServices() async {
        let dir = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        defer { try? FileManager.default.removeItem(at: dir) }
        let vm = AppViewModel(dataDirectory: dir, enableSystemHooks: false)
        defer { vm.shutDown() }
        await vm.changeLocalAgent(enable: true)
        XCTAssertFalse(vm.pipeline.localAgentEnabled)
        XCTAssertFalse(vm.localAgent.registered)
        XCTAssertTrue(LocalSetup.prompt.contains("复用"))
        XCTAssertTrue(LocalSetup.prompt.contains("冲突"))
    }
}
