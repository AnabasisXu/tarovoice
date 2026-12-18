// Offline SDK probe only. No input source is registered or activated.
// The shipping app does not link this file.
import InputMethodKit

private struct Target: Equatable {
    let appID: String
    let clientID: String
    let selection: NSRange

    @MainActor static func snapshot(_ client: any IMKTextInput) -> Target? {
        guard let appID = client.bundleIdentifier(), !appID.isEmpty,
              let clientID = client.uniqueClientIdentifierString(), !clientID.isEmpty,
              client.markedRange().location == NSNotFound else { return nil }
        let selection = client.selectedRange()
        guard selection.location != NSNotFound else { return nil }
        return Target(appID: appID, clientID: clientID, selection: selection)
    }

    // A real controller must invalidate the capture on deactivation and must
    // separately establish that the client is neither private nor secure.
    @MainActor func insert(_ text: String, into client: any IMKTextInput, allowed: Bool) -> Bool {
        guard allowed, let current = Self.snapshot(client) else { return false }
        return send(text, current: current) {
            client.insertText($0, replacementRange: NSRange(location: NSNotFound, length: 0))
        }
    }

    func send(_ text: String, current: Target?, deliver: (String) -> Void) -> Bool {
        guard self == current, !text.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty else { return false }
        deliver(text)
        return true
    }
}

@main
private enum Probe {
    static func main() {
        let cursor = NSRange(location: 2, length: 0)
        let original = Target(appID: "example.editor", clientID: "A", selection: cursor)
        let changed = [
            Target(appID: "example.notes", clientID: "A", selection: cursor),
            Target(appID: "example.editor", clientID: "B", selection: cursor),
            Target(appID: "example.editor", clientID: "A", selection: NSRange(location: 5, length: 0))
        ]
        var sent = [String]()
        for target in changed {
            precondition(!original.send("应阻止", current: target) { sent.append($0) })
        }
        precondition(!original.send("应阻止", current: nil) { sent.append($0) })
        precondition(!original.send("  ", current: original) { sent.append($0) })
        precondition(original.send("中文试写", current: original) { sent.append($0) })
        precondition(sent == ["中文试写"])
        print("InputMethodKit 接口编译通过，6 项模拟目标与文本检查通过。未调用真实输入客户端。")
    }
}
