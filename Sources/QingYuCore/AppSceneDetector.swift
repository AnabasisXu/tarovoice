import Foundation

public enum AppSceneDetector {
    public static func detect(bundleID: String, appName: String) -> SceneMode {
        let bid = bundleID.lowercased()
        let name = appName.lowercased()

        let chatMarkers = [
            "wechat", "xinwe", "qq", "lark", "feishu", "dingtalk", "slack",
            "discord", "telegram", "messages", "mobilesms", "whatsapp", "tarobird", "wxwork"
        ]
        if chatMarkers.contains(where: { bid.contains($0) || name.contains($0) }) {
            return .chat
        }

        let codeMarkers = [
            "xcode", "vscode", "cursor", "windsurf", "zed", "jetbrains",
            "terminal", "iterm", "warp", "ghostty", "alacritty", "kitty", "nova"
        ]
        if codeMarkers.contains(where: { bid.contains($0) || name.contains($0) }) {
            return .coding
        }

        let emailMarkers = ["mail", "spark", "outlook", "mimestream", "airmail", "foxmail", "thunderbird"]
        if emailMarkers.contains(where: { bid.contains($0) || name.contains($0) }) {
            return .email
        }

        let noteMarkers = ["notes", "notion", "obsidian", "bear", "craft", "typora", "ulysses", "logseq", "pages", "word"]
        if noteMarkers.contains(where: { bid.contains($0) || name.contains($0) }) {
            return .notes
        }

        return .general
    }
}
