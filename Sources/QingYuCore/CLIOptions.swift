import Foundation

/// Command-line arguments, parsed like `parse_args` in the Windows CLI. A flag without its
/// value is an error: a missing `--data-dir` must never fall back to the user's real data.
public struct CLIOptions {
    public static let commands = ["health", "providers", "format", "transcribe", "search", "conflicts", "predict"]

    public struct Failure: LocalizedError {
        public let errorDescription: String?
    }

    public private(set) var positionals: [String] = []
    public private(set) var dataDir: URL?
    public private(set) var localEngine: String?
    public private(set) var localAgent = false
    public private(set) var scene = SceneMode.general
    public private(set) var json = false
    public private(set) var help = false

    public init(_ raw: [String]) throws {
        var rest = raw[...]
        func fail(_ message: String) -> Failure { Failure(errorDescription: message) }
        func parseScene(_ name: String) throws -> SceneMode {
            guard let scene = SceneMode(rawValue: name.lowercased()) else { throw fail("未知场景: \(name)") }
            return scene
        }
        while let arg = rest.popFirst() {
            switch arg {
            case "--help", "-h":
                help = true
                return
            case "--json": json = true
            case "--local-agent": localAgent = true
            case "--local-engine":
                let choices = ["qwen": LocalQwenASRClient.sharedAddress,
                               "sensevoice": LocalQwenASRClient.senseVoiceAddress,
                               "paraformer": LocalQwenASRClient.paraformerAddress,
                               "tinyasr": LocalQwenASRClient.tinyASRAddress,
                               "xasr": LocalQwenASRClient.xasrAddress]
                guard let address = rest.popFirst().flatMap({ choices[$0.lowercased()] }) else {
                    throw fail("请指定 --local-engine qwen|sensevoice|paraformer|xasr|tinyasr")
                }
                localEngine = address
            case "--data-dir":
                guard let path = rest.popFirst(), !path.isEmpty else { throw fail("缺少 --data-dir 的目录参数") }
                dataDir = URL(fileURLWithPath: path, isDirectory: true)
            case "--scene":
                guard let name = rest.popFirst() else { throw fail("缺少 --scene 的场景参数") }
                scene = try parseScene(name)
            case "--":
                positionals += rest
                return
            case _ where arg.hasPrefix("--scene="):
                scene = try parseScene(String(arg.dropFirst("--scene=".count)))
            case _ where arg.hasPrefix("--data-dir="):
                let path = String(arg.dropFirst("--data-dir=".count))
                guard !path.isEmpty else { throw fail("缺少 --data-dir 的目录参数") }
                dataDir = URL(fileURLWithPath: path, isDirectory: true)
            case _ where arg.hasPrefix("-") && arg.count > 1:
                throw fail("未知参数: \(arg)")
            default: positionals.append(arg)
            }
        }
    }
}
