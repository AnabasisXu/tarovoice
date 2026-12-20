import Foundation
import QingYuCore

@main
struct QingYuCLI {
    @MainActor
    static func main() async {
        let args = Array(CommandLine.arguments.dropFirst())
        if args.isEmpty || args.contains("--help") || args.contains("-h") {
            printUsage()
            return
        }

        let dataDir: URL? = value(after: "--data-dir", in: args).map { URL(fileURLWithPath: $0, isDirectory: true) }
        let store = LexiconStore(dataDirectory: dataDir)
        if ["health", "transcribe"].contains(args[0]), args.contains("--local-engine") {
            let choices = ["qwen": LocalQwenASRClient.sharedAddress,
                           "sensevoice": LocalQwenASRClient.senseVoiceAddress,
                           "xasr": LocalQwenASRClient.xasrAddress]
            guard let name = value(after: "--local-engine", in: args),
                  let address = choices[name.lowercased()] else {
                fputs("请指定 --local-engine qwen|sensevoice|xasr\n", stderr)
                exit(2)
            }
            store.settings.asrMode = .localQwenHTTP
            store.settings.localQwenURL = address
        }
        let pipeline = DictationPipeline(store: store)
        pipeline.localAgentEnabled = args.contains("--local-agent")
        let scene = value(after: "--scene", in: args).flatMap(SceneMode.init(rawValue:)) ?? .general
        let jsonOut = args.contains("--json")

        let cmd = args[0]
        switch cmd {
        case "health":
            let health = await pipeline.makeASRClient(metadataOnly: true).checkHealth()
            if jsonOut {
                printJSON([
                    "ok": health.isHealthy,
                    "location": health.location.rawValue,
                    "title": health.title,
                    "detail": health.detail,
                    "latencyMs": health.latencyMs as Any
                ])
            } else {
                let lat = health.latencyMs.map { " (\($0) ms)" } ?? ""
                print("\(health.isHealthy ? "OK" : "FAIL") · [\(health.location.label)] \(health.title)\(lat) · \(health.detail)")
            }
            if !health.isHealthy { exit(1) }

        case "format":
            guard args.count >= 2 else {
                fputs("缺少文本参数\n", stderr)
                exit(2)
            }
            let session = await pipeline.buildSession(rawText: args[1], sceneOverride: scene)
            jsonOut ? printSessionJSON(session) : printSession(session)

        case "transcribe":
            guard args.count >= 2 else {
                fputs("缺少音频路径参数\n", stderr)
                exit(2)
            }
            let url = URL(fileURLWithPath: args[1]).standardizedFileURL
            do {
                let session = try await pipeline.processAudioFile(
                    url: url,
                    activeAppName: "CLI",
                    activeBundleID: "local.qingyu.cli",
                    sceneOverride: scene
                )
                jsonOut ? printSessionJSON(session) : printSession(session)
            } catch {
                if jsonOut {
                    printJSON(["ok": false, "error": error.localizedDescription])
                } else {
                    fputs("错误: \(error.localizedDescription)\n", stderr)
                }
                exit(1)
            }

        case "search":
            let q = args.count >= 2 ? args[1] : ""
            for e in store.searchEntries(query: q).prefix(15) {
                let aliasStr = e.aliases.isEmpty ? "" : "  别名: \(e.aliases.joined(separator: ", "))"
                print("- \(e.term) [\(e.category.title)] (\(e.pinyin) / \(e.initials)) freq=\(e.frequency)\(aliasStr)")
            }

        case "conflicts":
            let list = store.allConflicts()
            if list.isEmpty {
                print("未发现词库冲突或重复。")
            } else {
                for c in list {
                    print("[\(c.severity.label)] \(c.message)")
                }
            }

        case "predict":
            let text = args.count >= 2 ? args[1] : ""
            let items = ChineseFormatter.predictAssociations(
                for: text,
                rules: store.associations,
                entries: store.entries,
                history: store.history,
                limit: 6
            )
            for (i, item) in items.enumerated() {
                print("\(i + 1). [\(item.source.label)] \(item.displayText)  (触发: \(item.trigger))")
            }

        case "providers":
            if jsonOut {
                let list = ASREngineMode.allCases.map { mode -> [String: Any] in
                    let cfg = mode.defaultConfig
                    return [
                        "id": mode.rawValue,
                        "title": mode.title,
                        "isCloud": mode.isCloud,
                        "endpoint": cfg.endpoint,
                        "model": cfg.model,
                        "envVar": cfg.apiKeyEnvVar
                    ]
                }
                printJSON(["providers": list, "localPresets": [
                    "qwen": LocalQwenASRClient.sharedAddress,
                    "sensevoice": LocalQwenASRClient.senseVoiceAddress,
                    "xasr": LocalQwenASRClient.xasrAddress
                ]])
            } else {
                print("本机选项 --local-engine qwen | sensevoice | xasr（中英流式，暂不支持日语）")
                for mode in ASREngineMode.allCases {
                    let cfg = mode.defaultConfig
                    let kind = mode.isCloud ? "云端" : "本机"
                    let envNote = cfg.apiKeyEnvVar.isEmpty ? "" : " | env=\(cfg.apiKeyEnvVar)"
                    print("- [\(kind)] \(mode.rawValue): \(mode.title) (\(cfg.model)\(envNote))")
                }
            }

        default:
            fputs("未知命令: \(cmd)\n", stderr)
            printUsage()
            exit(2)
        }
    }

    private static func value(after flag: String, in args: [String]) -> String? {
        guard let idx = args.firstIndex(of: flag), idx + 1 < args.count else { return nil }
        return args[idx + 1]
    }

    private static func printJSON(_ obj: [String: Any]) {
        if let data = try? JSONSerialization.data(withJSONObject: obj, options: [.sortedKeys]),
           let str = String(data: data, encoding: .utf8) {
            print(str)
        }
    }

    private static func printSessionJSON(_ s: CandidateSession) {
        let applied = s.appliedEdits.map { [
            "id": $0.id, "kind": $0.kind.rawValue, "risk": $0.risk.rawValue,
            "original": $0.original, "replacement": $0.replacement, "reason": $0.reason
        ] }
        let suggested = s.suggestedEdits.map { [
            "id": $0.id, "kind": $0.kind.rawValue, "risk": $0.risk.rawValue,
            "original": $0.original, "replacement": $0.replacement, "reason": $0.reason,
            "protectionNote": $0.protectionNote ?? ""
        ] }
        printJSON([
            "ok": true,
            "engine": s.asrEngineLabel,
            "location": s.engineLocation.rawValue,
            "scene": s.scene.rawValue,
            "rawText": s.rawText,
            "primaryText": s.editedText,
            "primaryStyle": s.primaryStyle.rawValue,
            "asrLatencyMs": s.asrLatencyMs,
            "polishLatencyMs": s.polishLatencyMs,
            "appliedEdits": applied,
            "suggestedEdits": suggested,
            "alternativeCount": s.alternativeCandidates.count,
            "associationCount": s.associations.count
        ])
    }

    private static func printSession(_ s: CandidateSession) {
        print("引擎: [\(s.engineLocation.label)] \(s.asrEngineLabel) | 润色: \(s.rewriteEngineLabel) | 场景: \(s.scene.title)")
        print("耗时: ASR \(s.asrLatencyMs) ms / 整理 \(s.polishLatencyMs) ms")
        print("原文: \(s.rawText)")
        print("首选: [\(s.primaryStyle.title)] \(s.editedText)")
        if !s.appliedEdits.isEmpty {
            print("已自动改动（可逐项撤销）:")
            for e in s.appliedEdits {
                print("  - [\(e.kind.label)/\(e.risk.label)] \(e.reason)")
            }
        }
        if !s.suggestedEdits.isEmpty {
            print("待确认建议（未静默覆盖）:")
            for e in s.suggestedEdits {
                let note = e.protectionNote.map { " — \($0)" } ?? ""
                print("  ? [\(e.kind.label)/\(e.risk.label)] \(e.original) -> \(e.replacement)\(note)")
            }
        }
        let alts = s.alternativeCandidates
        if !alts.isEmpty {
            print("其他候选:")
            for c in alts {
                print("  · [\(c.style.title)] \(c.text)")
            }
        }
        if !s.associations.isEmpty {
            print("联想: \(s.associations.map { "\($0.displayText) [\($0.source.label)]" }.joined(separator: " | "))")
        }
    }

    private static func printUsage() {
        print("""
        清语输入法 CLI (qingyu-cli)
        用法:
          qingyu-cli health [--json]
          qingyu-cli providers [--json]
          qingyu-cli format "<听写文本>" [--scene general|chat|coding|email|notes] [--json]
          qingyu-cli transcribe /abs/path/to/audio.wav [--scene general|chat|coding|email|notes] [--json]
          qingyu-cli search "<词条或拼音>"
          qingyu-cli conflicts
          qingyu-cli predict "<上文>"
        可选参数:
          --data-dir <目录>   指定独立词库与配置目录
          --local-engine qwen|sensevoice|xasr  仅对本次 health 或 transcribe 生效
          --local-agent       本机默认地址不可用时检测清语常驻服务
        """)
    }
}
