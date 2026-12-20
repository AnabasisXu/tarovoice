import AppKit
@preconcurrency import ApplicationServices
import QingYuCore

// A temporary, click-through visual layer. Other apps never receive partial text,
// keystrokes or paste events. The normal commit path remains authoritative.
@MainActor
final class XASRInlinePreview {
    enum Placement: Equatable {
        case hidden, fallback, caret(CGRect, field: CGRect?)
    }

    private let target: FocusTarget?
    private let original: TextInjector.InputFocus?
    private let fallback: (String) -> Void
    private var tracking: Task<Void, Never>?
    private var text = ""
    private var window: NSPanel?

    init(target: FocusTarget?, focus: TextInjector.InputFocus?, fallback: @escaping (String) -> Void) {
        self.target = target
        original = focus
        self.fallback = fallback
    }

    func update(_ draft: String) {
        guard !Task.isCancelled else { return }
        text = draft.split(whereSeparator: \.isNewline).joined(separator: " ")
        guard !text.isEmpty else { clear(); return }
        guard let target else { fallback(text); return }
        guard tracking == nil else { return }
        tracking = Task { [weak self, original] in
            while !Task.isCancelled {
                // Never block the hotkey or final transcription on another app's AX server.
                var placement: Placement = .hidden
                if target.matches(TextInjector.frontmostTarget()) {
                    placement = await Task.detached(priority: .utility) {
                        Self.placement(target, original)
                    }.value
                }
                guard !Task.isCancelled, self != nil else { return }
                self?.render(target.matches(TextInjector.frontmostTarget()) ? placement : .hidden)
                try? await Task.sleep(for: .milliseconds(160))
            }
        }
    }

    func clear() {
        tracking?.cancel()
        tracking = nil
        text = ""
        window?.orderOut(nil)
        window = nil
        fallback("")
    }

    nonisolated static func placement(_ target: FocusTarget, _ original: TextInjector.InputFocus?) -> Placement {
        guard let original else { return .fallback }
        let current = TextInjector.readFocus(for: target)
        guard original.matches(current) else { return .hidden }
        guard var range = original.selection else { return .fallback }
        guard let now = current?.selection, now.location == range.location,
              now.length == range.length else { return .hidden }
        range.length = 0
        var value: CFTypeRef?
        var rect = CGRect.zero
        guard let parameter = AXValueCreate(.cfRange, &range),
              AXUIElementCopyParameterizedAttributeValue(original.element,
                kAXBoundsForRangeParameterizedAttribute as CFString, parameter, &value) == .success,
              let value, CFGetTypeID(value) == AXValueGetTypeID(),
              AXValueGetValue(value as! AXValue, .cgRect, &rect),
              rect.height > 0, rect.height < 200 else { return .fallback }
        var point = CGPoint.zero, size = CGSize.zero
        var position: CFTypeRef?, dimensions: CFTypeRef?
        var field: CGRect?
        if AXUIElementCopyAttributeValue(original.element, kAXPositionAttribute as CFString, &position) == .success,
           AXUIElementCopyAttributeValue(original.element, kAXSizeAttribute as CFString, &dimensions) == .success,
           let position, let dimensions, CFGetTypeID(position) == AXValueGetTypeID(),
           CFGetTypeID(dimensions) == AXValueGetTypeID(),
           AXValueGetValue(position as! AXValue, .cgPoint, &point),
           AXValueGetValue(dimensions as! AXValue, .cgSize, &size), size.width > 0, size.height > 0 {
            field = CGRect(origin: point, size: size)
        }
        return .caret(rect, field: field)
    }

    // AX uses a top-left origin on the primary display, including for monitors
    // with negative coordinates. Keep the newest words visible near the edge.
    static func frame(caret: CGRect, field: CGRect?, primaryTop: CGFloat, screen: CGRect,
                      width: CGFloat, height: CGFloat) -> CGRect? {
        let y = primaryTop - caret.midY
        let x = caret.minX
        var area = screen
        if let field {
            area = area.intersection(CGRect(x: field.minX, y: primaryTop - field.maxY,
                                            width: field.width, height: field.height))
        }
        guard area.width >= 48, area.minX <= x, x <= area.maxX, area.minY <= y, y <= area.maxY else {
            return nil
        }
        let w = min(width, 440, area.width)
        let h = min(height, screen.height)
        let start = min(x, area.maxX - w)
        return CGRect(x: start, y: max(screen.minY, min(y - h/2, screen.maxY - h)),
                      width: min(w, area.maxX - start), height: h).integral
    }

    private func render(_ placement: Placement) {
        guard case let .caret(rect, field) = placement,
              let top = NSScreen.screens.first?.frame.maxY,
              let screen = NSScreen.screens.first(where: {
                  $0.frame.contains(CGPoint(x: rect.minX, y: top - rect.midY))
              }) else {
            window?.orderOut(nil)
            fallback(placement == .fallback ? text : "")
            return
        }
        let font = NSFont.systemFont(ofSize: max(13, min(19, rect.height * 0.78)))
        let size = (text as NSString).size(withAttributes: [.font: font])
        guard let frame = Self.frame(caret: rect, field: field, primaryTop: top, screen: screen.visibleFrame,
                                     width: ceil(size.width) + 14, height: ceil(size.height) + 6) else {
            window?.orderOut(nil)
            fallback(text)
            return
        }
        fallback("")
        let panel = window ?? Self.makePanel()
        window = panel
        guard let label = panel.contentView as? NSTextField else { return }
        if label.font != font { label.font = font }
        if label.stringValue != text { label.stringValue = text }
        if panel.frame != frame { panel.setFrame(frame, display: true, animate: false) }
        if !panel.isVisible { panel.orderFrontRegardless() }
    }

    static func makePanel() -> NSPanel {
        let panel = NSPanel(contentRect: .zero, styleMask: [.borderless, .nonactivatingPanel],
                            backing: .buffered, defer: false)
        panel.isReleasedWhenClosed = false
        panel.ignoresMouseEvents = true
        panel.hidesOnDeactivate = false
        panel.level = .floating
        panel.collectionBehavior = [.canJoinAllSpaces, .fullScreenAuxiliary, .ignoresCycle]
        panel.isOpaque = false
        panel.backgroundColor = .clear
        panel.hasShadow = false
        let label = NSTextField(labelWithString: "")
        label.alignment = .center
        label.lineBreakMode = .byTruncatingHead
        label.maximumNumberOfLines = 1
        label.textColor = .secondaryLabelColor
        label.drawsBackground = true
        label.backgroundColor = .textBackgroundColor
        label.wantsLayer = true
        label.layer?.cornerRadius = 5
        label.layer?.masksToBounds = true
        panel.contentView = label
        return panel
    }
}
