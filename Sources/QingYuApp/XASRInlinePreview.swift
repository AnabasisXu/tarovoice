import AppKit
@preconcurrency import ApplicationServices
import QingYuCore

/// A range in the original editor. Only our own provisional text is read back.
@MainActor
protocol DraftEditor {
    var selection: NSRange? { get }
    func select(_ range: NSRange) -> Bool
    func matches(_ text: String, in range: NSRange) -> Bool
    func replaceSelection(_ range: NSRange, with text: String) -> Bool
}

@MainActor
final class XASRInlinePreview {
    private let editor: any DraftEditor
    private let start: Int
    private(set) var text = ""
    private var stopped = false

    init?(editor: any DraftEditor, start: NSRange) {
        guard start.length == 0, start.location >= 0, start.location < NSNotFound else { return nil }
        self.editor = editor
        self.start = start.location
    }

    convenience init?(target: FocusTarget, focus: TextInjector.InputFocus) {
        guard let range = focus.selection, !focus.secure,
              let editor = AccessibleDraftEditor(target: target, focus: focus) else { return nil }
        self.init(editor: editor, start: NSRange(location: range.location, length: range.length))
    }

    private var span: NSRange { NSRange(location: start, length: text.utf16.count) }
    private var caret: NSRange { NSRange(location: NSMaxRange(span), length: 0) }

    // The older ndjson-v1 service sends a sliding window. Keep the part that
    // scrolled off, even if the recognizer also revised its last few words.
    static func expanding(_ snapshot: String, after previous: String) -> String {
        let tail = Array(snapshot.unicodeScalars)
        guard tail.count == 96, !previous.isEmpty else { return snapshot }
        let old = Array(previous.unicodeScalars)
        let window = Array(old.suffix(96))
        for overlap in stride(from: window.count, through: 4, by: -1) {
            for skip in 0...(window.count - overlap)
                where window[skip..<(skip + overlap)].elementsEqual(tail.prefix(overlap)) {
                return String(String.UnicodeScalarView(old.prefix(old.count - window.count + skip))) + snapshot
            }
        }
        return previous
    }

    func update(_ snapshot: String) {
        guard !stopped, !Task.isCancelled else { return }
        let line = snapshot.components(separatedBy: .controlCharacters).joined(separator: " ")
        let next = Self.expanding(line, after: text)
        guard next != text else { return }
        if !write(next) { stopped = true }
    }

    // Appending the common case avoids selecting the entire sentence on each update.
    private func write(_ next: String) -> Bool {
        guard editor.selection == caret else { return false }
        let appending = next.utf16.starts(with: text.utf16)
        let replacement: String
        if appending {
            guard text.isEmpty || editor.matches(text, in: span) else { return false }
            replacement = String(decoding: next.utf16.dropFirst(text.utf16.count), as: UTF16.self)
        } else {
            guard selectDraft() else { return false }
            replacement = next
        }
        guard editor.replaceSelection(appending ? caret : span, with: replacement) else {
            if editor.selection == span { _ = editor.select(caret) }
            return false
        }
        text = next
        return true
    }

    /// Leave the exact draft selected for the regular single final paste.
    func selectDraft() -> Bool {
        guard !text.isEmpty, editor.selection == caret,
              editor.matches(text, in: span), editor.selection == caret, editor.select(span) else { return false }
        if ownsSelection { return true }
        if editor.selection == span { _ = editor.select(caret) }
        return false
    }

    @discardableResult
    func cancel() -> Bool {
        stopped = true
        return text.isEmpty || write("")
    }

    func didCommit(_ finalText: String) {
        stopped = true
        text = finalText
    }

    var ownsSelection: Bool {
        !text.isEmpty && editor.selection == span && editor.matches(text, in: span)
    }

    func restoreCaretIfSelected() {
        if ownsSelection { _ = editor.select(caret) }
    }
}

@MainActor
private final class AccessibleDraftEditor: DraftEditor {
    let target: FocusTarget
    let focus: TextInjector.InputFocus
    let nativeWrite: Bool
    var element: AXUIElement { focus.element }

    init?(target: FocusTarget, focus: TextInjector.InputFocus) {
        func settable(_ name: String) -> Bool {
            var yes = DarwinBoolean(false)
            return AXUIElementIsAttributeSettable(focus.element, name as CFString, &yes) == .success && yes.boolValue
        }
        guard settable(kAXSelectedTextRangeAttribute) else { return nil }
        self.target = target
        self.focus = focus
        nativeWrite = settable(kAXSelectedTextAttribute)
        if !nativeWrite {
            var role: CFTypeRef?
            guard AXUIElementCopyAttributeValue(focus.element, kAXRoleAttribute as CFString, &role) == .success,
                  let role = role as? String, ["AXTextArea", "AXTextField", "AXComboBox"].contains(role) else { return nil }
        }
    }

    var selection: NSRange? {
        let now = TextInjector.inputFocus(for: target)
        guard focus.matches(now), let range = now?.selection else { return nil }
        return NSRange(location: range.location, length: range.length)
    }

    private func parameter(_ range: NSRange) -> AXValue? {
        var r = CFRange(location: range.location, length: range.length)
        return AXValueCreate(.cfRange, &r)
    }

    func select(_ range: NSRange) -> Bool {
        guard let value = parameter(range), selection != nil else { return false }
        return AXUIElementSetAttributeValue(element, kAXSelectedTextRangeAttribute as CFString, value) == .success
    }

    func matches(_ text: String, in range: NSRange) -> Bool {
        var result: CFTypeRef?
        if let value = parameter(range),
           AXUIElementCopyParameterizedAttributeValue(element, kAXStringForRangeParameterizedAttribute as CFString,
                                                     value, &result) == .success, let s = result as? String {
            return s.utf16.elementsEqual(text.utf16)
        }
        // Some editors (including web text controls) expose selected text only.
        guard let previous = selection else { return false }
        let temporary = previous != range
        if temporary {
            guard previous == NSRange(location: NSMaxRange(range), length: 0), select(range) else { return false }
        }
        let ok = selection == range &&
            AXUIElementCopyAttributeValue(element, kAXSelectedTextAttribute as CFString, &result) == .success &&
            (result as? String)?.utf16.elementsEqual(text.utf16) == true
        if temporary {
            guard selection == range, select(previous), selection == previous else { return false }
        }
        return ok
    }

    func replaceSelection(_ range: NSRange, with text: String) -> Bool {
        guard selection == range, range.length > 0 || !text.isEmpty else { return false }
        if nativeWrite {
            let result = AXUIElementSetAttributeValue(element, kAXSelectedTextAttribute as CFString, text as CFString)
            // An AX timeout can mean the write already happened. Never retry it as a key event.
            return result == .success || result == .cannotComplete
        }
        // Chromium and some Qt editors allow range selection but reject AXSelectedText writes.
        // Send only printable Unicode, never Return, a paste or a sequence of blind backspaces.
        guard let source = CGEventSource(stateID: .privateState) else { return false }
        let key: CGKeyCode = text.isEmpty ? 51 : 0
        var events: [CGEvent] = []
        for part in text.isEmpty ? [""] : text.map(String.init) {
            guard let down = CGEvent(keyboardEventSource: source, virtualKey: key, keyDown: true),
                  let up = CGEvent(keyboardEventSource: source, virtualKey: key, keyDown: false) else { return false }
            for event in [down, up] {
                event.flags = []
                event.setIntegerValueField(.eventSourceUserData, value: 0x51595531)
                if !part.isEmpty {
                    let units = Array(part.utf16)
                    event.keyboardSetUnicodeString(stringLength: units.count, unicodeString: units)
                }
                events.append(event)
            }
        }
        guard selection == range, target.matches(TextInjector.frontmostTarget()) else { return false }
        for event in events { event.post(tap: .cgSessionEventTap) }
        return true
    }
}
