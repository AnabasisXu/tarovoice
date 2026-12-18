import AppKit
import SwiftUI
import QingYuCore

/// Fractions of the space the panel can travel. A wider panel stays against the
/// same edge, and temporary size changes never rewrite the user's preference.
struct HUDPosition {
    let display: UInt32?
    let x: CGFloat
    let y: CGFloat

    init(frame: NSRect, visible: NSRect, display: UInt32?) {
        self.display = display
        func fraction(_ offset: CGFloat, _ travel: CGFloat) -> CGFloat {
            travel > 0 ? min(1, max(0, offset / travel)) : 0.5
        }
        x = fraction(frame.minX - visible.minX, visible.width - frame.width)
        y = fraction(frame.minY - visible.minY, visible.height - frame.height)
    }

    static func frame(for size: NSSize, in visible: NSRect, position: Self?) -> NSRect {
        let dx = max(0, visible.width - size.width)
        let dy = max(0, visible.height - size.height)
        let x = (position?.x ?? 0.5) * dx
        let y = position.map { $0.y * dy } ?? 64
        return NSRect(x: visible.minX + min(dx, max(0, x.rounded())),
                      y: visible.minY + min(dy, max(0, y.rounded())),
                      width: size.width, height: size.height)
    }
}

private extension NSScreen {
    var hudDisplayID: UInt32? {
        (deviceDescription[NSDeviceDescriptionKey("NSScreenNumber")] as? NSNumber)?.uint32Value
    }
}

private final class EditableHUDPanel: NSPanel {
    var allowsKeyFocus = false
    override var canBecomeKey: Bool { allowsKeyFocus }
    override var canBecomeMain: Bool { false }
    var onDrop: ((NSPoint) -> Void)?
    var onTracking: ((Bool) -> Void)?
}

/// Applied only to non-editable parts of the floating UI. In the main window
/// and in previews this is transparent to both the pointer and accessibility.
struct HUDDragArea: NSViewRepresentable {
    var onClick: (() -> Void)? = nil

    func makeNSView(context: Context) -> Handle {
        let view = Handle()
        view.setAccessibilityElement(false)
        return view
    }

    func updateNSView(_ view: Handle, context: Context) {
        view.onClick = onClick
        view.hint = onClick == nil ? uiText("按住拖动浮窗") : uiText("点击展开，按住拖动浮标")
    }

    final class Handle: NSView {
        var onClick: (() -> Void)?
        var hint = "" {
            didSet { if hint != oldValue, window is EditableHUDPanel { toolTip = hint } }
        }

        override func viewDidMoveToWindow() {
            super.viewDidMoveToWindow()
            toolTip = window is EditableHUDPanel ? hint : nil
        }

        private var down: NSPoint?
        private var didDrag = false

        override var mouseDownCanMoveWindow: Bool { false }
        override func acceptsFirstMouse(for event: NSEvent?) -> Bool { true }

        override func hitTest(_ point: NSPoint) -> NSView? {
            guard window is EditableHUDPanel, NSApp.currentEvent?.type != .rightMouseDown,
                  NSApp.currentEvent?.modifierFlags.contains(.control) != true else { return nil }
            return super.hitTest(point)
        }

        override func resetCursorRects() {
            if window is EditableHUDPanel { addCursorRect(bounds, cursor: .openHand) }
        }

        override func mouseDown(with event: NSEvent) {
            down = event.locationInWindow
            didDrag = false
            (window as? EditableHUDPanel)?.onTracking?(true)
        }

        override func mouseDragged(with event: NSEvent) {
            guard let down, let panel = window as? EditableHUDPanel else { return }
            let point = event.locationInWindow
            guard didDrag || hypot(point.x - down.x, point.y - down.y) >= 3 else { return }
            didDrag = true
            let mouse = panel.convertPoint(toScreen: point)
            panel.setFrameOrigin(NSPoint(x: mouse.x - down.x, y: mouse.y - down.y))
        }

        override func mouseUp(with event: NSEvent) {
            guard down != nil else { return }
            let click = !didDrag && bounds.contains(convert(event.locationInWindow, from: nil))
            finish()
            if click { onClick?() }
        }

        override func viewWillMove(toWindow newWindow: NSWindow?) {
            if newWindow == nil { finish() }
            super.viewWillMove(toWindow: newWindow)
        }

        private func finish() {
            guard let down, let panel = window as? EditableHUDPanel else { return }
            self.down = nil
            panel.onTracking?(false)
            if didDrag { panel.onDrop?(panel.convertPoint(toScreen: down)) }
        }
    }
}

@MainActor
final class FloatingHUDController: NSObject {
    private let panel: EditableHUDPanel
    private let hostingView: NSHostingView<FloatingHUDView>
    // Shared by all dictations in this run. Relaunching starts at bottom center.
    private var position: HUDPosition?

    init(viewModel: AppViewModel) {
        let rootView = FloatingHUDView(viewModel: viewModel, isDesktop: true)
        let hosting = NSHostingView(rootView: rootView)
        hosting.translatesAutoresizingMaskIntoConstraints = false
        self.hostingView = hosting

        let p = EditableHUDPanel(
            contentRect: NSRect(x: 0, y: 0, width: QingYuTheme.hudWidth, height: 140),
            styleMask: [.borderless, .nonactivatingPanel],
            backing: .buffered,
            defer: false
        )
        p.becomesKeyOnlyIfNeeded = true
        p.isOpaque = false
        p.backgroundColor = .clear
        p.hasShadow = false
        p.level = .floating
        p.collectionBehavior = [.canJoinAllSpaces, .fullScreenAuxiliary, .ignoresCycle]
        p.isMovableByWindowBackground = false
        p.hidesOnDeactivate = false
        p.contentView = hosting
        self.panel = p
        super.init()
        p.onTracking = { [weak viewModel] active in viewModel?.trackHUDInteraction(active) }
        p.onDrop = { [weak self] point in
            guard let self, let screen = NSScreen.screens.first(where: { $0.frame.contains(point) })
                    ?? self.panel.screen ?? NSScreen.main else { return }
            self.position = HUDPosition(frame: self.panel.frame, visible: screen.visibleFrame,
                                        display: screen.hudDisplayID)
            // The grip may be leaving the view tree during a mode change.
            // Don't force a second SwiftUI layout while that is happening.
            self.positionPanel(size: self.panel.frame.size, screen: screen)
        }
        NotificationCenter.default.addObserver(self, selector: #selector(screenChanged),
                                               name: NSApplication.didChangeScreenParametersNotification, object: nil)
    }

    @objc private func screenChanged() {
        if panel.isVisible { resizeAndPosition() }
    }

    func setEditable(_ editable: Bool) {
        panel.allowsKeyFocus = editable
        if !editable, panel.isKeyWindow {
            panel.makeFirstResponder(nil)
            panel.resignKey()
        }
    }

    var isKeyWindow: Bool { panel.isKeyWindow }

    func show(editable: Bool = false) {
        setEditable(editable)
        resizeAndPosition()
        panel.orderFrontRegardless()
        DispatchQueue.main.async { [weak self] in
            self?.resizeAndPosition()
        }
    }

    func hide() {
        panel.allowsKeyFocus = false
        panel.orderOut(nil)
    }

    func resizeAndPosition() {
        hostingView.layoutSubtreeIfNeeded()
        let fitting = hostingView.fittingSize
        let size = NSSize(width: max(140, min(660, ceil(fitting.width))),
                          height: max(56, min(600, ceil(fitting.height))))
        let savedScreen = position?.display.flatMap { id in NSScreen.screens.first { $0.hudDisplayID == id } }
        guard let screen = savedScreen ?? NSScreen.main ?? NSScreen.screens.first else { return }
        positionPanel(size: size, screen: screen)
    }

    private func positionPanel(size: NSSize, screen: NSScreen) {
        let frame = HUDPosition.frame(for: size, in: screen.visibleFrame, position: position)
        if panel.frame != frame { panel.setFrame(frame, display: true, animate: false) }
    }
}
