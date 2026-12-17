import Foundation
import AppKit
// The AX prompt option is a constant exposed by the C SDK as a global variable.
@preconcurrency import ApplicationServices
import QingYuCore

enum InjectionOutcome {
    case pastedToApp
    case noPermission
    case failed
}

@MainActor
final class TextInjector {
    private struct SavedPasteboardItem {
        let dataByType: [NSPasteboard.PasteboardType: Data]
    }

    private var pendingRestore: (changeCount: Int, items: [SavedPasteboardItem])?

    /// Read-only Accessibility check (never prompts or changes security settings).
    static func isAccessibilityTrusted() -> Bool {
        AXIsProcessTrusted()
    }

    /// Triggers the standard macOS prompt ONLY when the user explicitly clicks the grant button.
    @discardableResult
    static func requestAccessibilityPrompt() -> Bool {
        let key = kAXTrustedCheckOptionPrompt.takeUnretainedValue() as String
        let options = [key: true] as CFDictionary
        return AXIsProcessTrustedWithOptions(options)
    }

    static func openPrivacyPane(_ anchor: String) {
        if let url = URL(string: "x-apple.systempreferences:com.apple.preference.security?\(anchor)") {
            NSWorkspace.shared.open(url)
        }
    }

    static func frontmostTarget() -> FocusTarget? {
        guard let app = NSWorkspace.shared.frontmostApplication else { return nil }
        return FocusTarget(
            pid: app.processIdentifier,
            bundleID: app.bundleIdentifier ?? "",
            appName: app.localizedName ?? "当前应用"
        )
    }

    private static func application(for target: FocusTarget) -> NSRunningApplication? {
        guard target.pid > 0, let app = NSRunningApplication(processIdentifier: target.pid),
              !app.isTerminated, (app.bundleIdentifier ?? "") == target.bundleID else { return nil }
        return app
    }

    static func isProcessAlive(_ target: FocusTarget) -> Bool {
        application(for: target) != nil
    }

    static func activateProcess(_ target: FocusTarget) -> Bool {
        application(for: target)?.activate(options: []) ?? false
    }

    @discardableResult
    func copyToClipboard(_ text: String) -> Bool {
        let pb = NSPasteboard.general
        pendingRestore = nil
        pb.clearContents()
        return pb.setString(text, forType: .string)
    }

    func insertIntoActiveApp(_ text: String, target: FocusTarget, restoreClipboard: Bool) -> InjectionOutcome {
        guard Self.isAccessibilityTrusted() else { return .noPermission }
        guard target.matches(Self.frontmostTarget()) else { return .failed }

        let pb = NSPasteboard.general
        let previous = pendingRestore
        let savedItems = restoreClipboard
            ? (previous?.changeCount == pb.changeCount ? previous?.items : snapshotPasteboard(pb))
            : nil
        guard copyToClipboard(text) else { return .failed }
        let injectedChangeCount = pb.changeCount
        guard postCommandKey(virtualKey: 9, target: target) else { return .failed }
        if let savedItems {
            pendingRestore = (injectedChangeCount, savedItems)
            DispatchQueue.main.asyncAfter(deadline: .now() + 0.24) { [weak self] in
                guard let self, self.pendingRestore?.changeCount == injectedChangeCount else { return }
                self.pendingRestore = nil
                if pb.changeCount == injectedChangeCount {
                    self.restorePasteboard(pb, items: savedItems)
                }
            }
        }
        return .pastedToApp
    }

    func sendUndo(to target: FocusTarget) -> Bool {
        Self.isAccessibilityTrusted() && postCommandKey(virtualKey: 6, target: target)
    }

    private func postCommandKey(virtualKey: CGKeyCode, target: FocusTarget) -> Bool {
        guard let src = CGEventSource(stateID: .hidSystemState),
              let down = CGEvent(keyboardEventSource: src, virtualKey: virtualKey, keyDown: true),
              let up = CGEvent(keyboardEventSource: src, virtualKey: virtualKey, keyDown: false),
              target.matches(Self.frontmostTarget()) else { return false }
        down.flags = .maskCommand
        up.flags = .maskCommand
        down.postToPid(target.pid)
        up.postToPid(target.pid)
        return true
    }

    private func snapshotPasteboard(_ pb: NSPasteboard) -> [SavedPasteboardItem] {
        guard let items = pb.pasteboardItems else { return [] }
        return items.compactMap { item in
            var map: [NSPasteboard.PasteboardType: Data] = [:]
            for type in item.types {
                if let data = item.data(forType: type) {
                    map[type] = data
                }
            }
            return map.isEmpty ? nil : SavedPasteboardItem(dataByType: map)
        }
    }

    private func restorePasteboard(_ pb: NSPasteboard, items: [SavedPasteboardItem]) {
        pb.clearContents()
        guard !items.isEmpty else { return }
        let restored = items.map { saved -> NSPasteboardItem in
            let item = NSPasteboardItem()
            for (type, data) in saved.dataByType {
                item.setData(data, forType: type)
            }
            return item
        }
        pb.writeObjects(restored)
    }
}
