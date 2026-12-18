import Foundation
import AppKit
import ServiceManagement
import QingYuCore

/// Only inspect the documented installation directories and the Qwen 0.6B cache.
struct LocalASRInstallation: Equatable, Sendable {
    var python: URL?
    var model: URL?
    var complete: Bool { python != nil && model != nil }

    static func selection(in home: URL) -> URL {
        home.appendingPathComponent("Library/Application Support/QingYuIME/LocalASR/selected-model.txt")
    }

    static func discover(home: URL = FileManager.default.homeDirectoryForCurrentUser) -> Self {
        let fs = FileManager.default
        let local = home.appendingPathComponent("Library/Application Support/QingYuIME/LocalASR")
        let guide = home.appendingPathComponent("qwen3-asr-server")
        func children(_ directory: URL) -> [URL] {
            (try? fs.contentsOfDirectory(at: directory, includingPropertiesForKeys: nil, options: .skipsHiddenFiles)) ?? []
        }
        let python = [local, guide].lazy.compactMap { root -> URL? in
            let env = root.appendingPathComponent(".venv")
            let bin = env.appendingPathComponent("bin/python3")
            guard fs.isExecutableFile(atPath: bin.path),
                  children(env.appendingPathComponent("lib")).contains(where: { version in
                      fs.fileExists(atPath: version.appendingPathComponent("site-packages/mlx_qwen3_asr/__init__.py").path)
                  }) else { return nil }
            return bin
        }.first
        var locations = [local.appendingPathComponent("model"),
                         guide.appendingPathComponent("models/Qwen3-ASR-0.6B"),
                         guide.appendingPathComponent("Qwen3-ASR-0.6B"),
                         home.appendingPathComponent(".cache/modelscope/hub/models/Qwen/Qwen3-ASR-0.6B")]
        if let chosen = try? String(contentsOf: selection(in: home), encoding: .utf8), chosen.hasPrefix("/") {
            locations.insert(URL(fileURLWithPath: chosen), at: 0)
        }
        let cache = home.appendingPathComponent(".cache/huggingface/hub/models--Qwen--Qwen3-ASR-0.6B/snapshots")
        locations += children(cache).sorted { $0.path < $1.path }
        return Self(python: python, model: locations.first(where: isModelFolder))
    }

    static func isModelFolder(_ folder: URL) -> Bool {
        let fs = FileManager.default
        guard let config = try? Data(contentsOf: folder.appendingPathComponent("config.json")),
              let metadata = try? JSONSerialization.jsonObject(with: config) as? [String: Any],
              let paths = try? fs.contentsOfDirectory(atPath: folder.path) else { return false }
        let families = [metadata["model_type"] as? String ?? ""] + (metadata["architectures"] as? [String] ?? [])
        let family = families.joined().lowercased()
        guard family.contains("qwen"), family.contains("asr") else { return false }
        let weights = paths.filter { $0.hasSuffix(".safetensors") }
        guard !weights.isEmpty, weights.allSatisfy({ name in
            let url = folder.appendingPathComponent(name)
            guard let file = try? FileHandle(forReadingFrom: url) else { return false }
            defer { try? file.close() }
            guard let prefix = try? file.read(upToCount: 48) else { return false }
            return !prefix.isEmpty && !prefix.starts(with: Data("version https://git-lfs".utf8))
        }) else { return false }
        if paths.contains("model.safetensors.index.json") {
            guard let data = try? Data(contentsOf: folder.appendingPathComponent("model.safetensors.index.json")),
                  let index = try? JSONSerialization.jsonObject(with: data) as? [String: Any],
                  let map = index["weight_map"] as? [String: String], !map.isEmpty,
                  Set(map.values).isSubset(of: Set(weights)) else { return false }
        }
        return true
    }
}

enum LocalAgentStatus: Equatable, Sendable {
    case unavailable, off, approval, enabled
    var registered: Bool { self == .enabled || self == .approval }
}

enum LocalASRService {
    static let plist = "com.tarobird.qingyu.local-asr.plist"

    static func status() -> LocalAgentStatus {
        #if MAC_APP_STORE
        return .unavailable
        #else
        guard let root = Bundle.main.resourceURL?.deletingLastPathComponent(),
              FileManager.default.fileExists(atPath: root.appendingPathComponent("Library/LaunchAgents/\(plist)").path),
              workerURL != nil
        else { return .unavailable }
        switch SMAppService.agent(plistName: plist).status {
        case .enabled: return .enabled
        case .requiresApproval: return .approval
        // Some unregistered app copies report .notFound even for mainApp.
        // An intact bundle may still request registration on explicit user action.
        case .notRegistered, .notFound: return .off
        default: return .unavailable
        }
        #endif
    }

    #if !MAC_APP_STORE
    static var workerURL: URL? {
        Bundle.main.url(forResource: "QingYuIME_QingYuApp", withExtension: "bundle")
            .flatMap(Bundle.init(url:))?.url(forResource: "qingyu_local", withExtension: "py")
    }

    /// Replace the login agent's own process. launchd supervises exactly this PID, never a shared server.
    static func runAgent() -> Never {
        let install = LocalASRInstallation.discover()
        guard let python = install.python, let model = install.model, let worker = workerURL
        else { exit(78) }
        let args = [python.path, "-I", "-B", worker.path, model.path]
        var argv = args.map { strdup($0) } + [nil]
        _ = execv(python.path, &argv)
        exit(78)
    }
    #endif
}

@MainActor
extension AppViewModel {
    func chooseLocalModel() {
        guard systemHooksEnabled, !localAgent.registered else { return }
        let picker = NSOpenPanel()
        picker.canChooseDirectories = true
        picker.canChooseFiles = false
        picker.allowsMultipleSelection = false
        picker.prompt = uiText("使用此模型")
        picker.message = uiText("选择含有 config.json 和权重文件的 Qwen3-ASR-0.6B 文件夹。")
        guard picker.runModal() == .OK, let folder = picker.url else { return }
        guard LocalASRInstallation.isModelFolder(folder) else {
            agentMessage = uiText("未找到完整模型，请选择含 config.json 和 .safetensors 权重的文件夹。")
            return
        }
        do {
            let file = LocalASRInstallation.selection(in: FileManager.default.homeDirectoryForCurrentUser)
            try FileManager.default.createDirectory(at: file.deletingLastPathComponent(), withIntermediateDirectories: true)
            try folder.path.write(to: file, atomically: true, encoding: .utf8)
            agentMessage = nil
            Task { await refreshEngineHealth() }
        } catch {
            agentMessage = uiText("未能保存模型位置，请检查文件夹权限。")
        }
    }

    func syncLocalAgent() {
        guard systemHooksEnabled else { return }
        let current = LocalASRService.status()
        if localAgent != current {
            localAgent = current
            agentMessage = nil
        }
        pipeline.localAgentEnabled = current == .enabled
    }

    func changeLocalAgent(enable: Bool) async {
        #if !MAC_APP_STORE
        guard systemHooksEnabled, !changingAgent else { return }
        changingAgent = true
        defer { changingAgent = false }
        agentMessage = nil
        syncLocalAgent()
        let agent = SMAppService.agent(plistName: LocalASRService.plist)
        do {
            if enable {
                guard localAgent == .off, settings.asrMode == .localQwenHTTP,
                      LocalQwenASRClient.isDefaultAddress(settings.localQwenURL) else { return }
                let client = LocalQwenASRClient()
                let port = await client.checkAgentPort()
                let primary = await client.checkHealth()
                guard !Task.isCancelled, settings.asrMode == .localQwenHTTP,
                      LocalQwenASRClient.isDefaultAddress(settings.localQwenURL) else { return }
                if primary.localState != .offline {
                    engineHealth = primary
                    return
                }
                guard port.localState == .offline else {
                    agentMessage = uiText("18412 端口正在使用，清语未启动第二份服务。请核对后重新检测。")
                    return
                }
                let install = LocalASRInstallation.discover()
                installation = install
                guard install.complete else { return }
                try agent.register()
                syncLocalAgent()
                if !localAgent.registered { agentMessage = uiText("尚未确认常驻状态，请检查系统登录项。") }
            } else if localAgent.registered {
                try await agent.unregister()
            }
        } catch {
            syncLocalAgent()
            if localAgent != .approval || !enable {
                agentMessage = enable ? uiText("常驻未开启，请将清语移到「应用程序」后重试。") : uiText("未能关闭常驻，请在系统登录项中检查清语。")
            }
        }
        syncLocalAgent()
        await refreshEngineHealth()
        #endif
    }

    func openLoginItems() {
        SMAppService.openSystemSettingsLoginItems()
    }
}
