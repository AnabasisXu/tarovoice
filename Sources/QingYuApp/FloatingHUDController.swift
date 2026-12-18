import AppKit
import SwiftUI

private final class EditableHUDPanel: NSPanel {
    var allowsKeyFocus = false
    override var canBecomeKey: Bool { allowsKeyFocus }
    override var canBecomeMain: Bool { false }
}

@MainActor
final class FloatingHUDController {
    private let panel: EditableHUDPanel
    private let hostingView: NSHostingView<FloatingHUDView>
    private var hasPositionedOnce = false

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
        p.isMovableByWindowBackground = true
        p.hidesOnDeactivate = false
        p.contentView = hosting
        self.panel = p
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
        resizeAndPosition(keepOriginIfMoved: hasPositionedOnce)
        panel.orderFrontRegardless()
        hasPositionedOnce = true
        DispatchQueue.main.async {
            self.resizeAndPosition(keepOriginIfMoved: true)
        }
    }

    func hide() {
        panel.allowsKeyFocus = false
        panel.orderOut(nil)
    }

    func resizeAndPosition(keepOriginIfMoved: Bool) {
        hostingView.layoutSubtreeIfNeeded()
        let fitting = hostingView.fittingSize
        let width = max(140, min(660, fitting.width))
        let height = max(56, min(600, fitting.height))

        let screen = (keepOriginIfMoved ? panel.screen : nil) ?? NSScreen.main ?? NSScreen.screens.first
        let visible = screen?.visibleFrame ?? NSRect(x: 0, y: 0, width: 1440, height: 900)

        let origin: NSPoint
        if keepOriginIfMoved {
            let current = panel.frame
            let x = max(visible.minX + 16, min(visible.maxX - width - 16, current.midX - width / 2))
            let y = max(visible.minY + 24, min(visible.maxY - height - 24, current.minY))
            origin = NSPoint(x: x, y: y)
        } else {
            // Place near bottom center so it stays out of the main writing line.
            let x = visible.midX - width / 2
            let y = visible.minY + 64
            origin = NSPoint(x: x, y: y)
        }

        let frame = NSRect(origin: origin, size: NSSize(width: width, height: height)).integral
        if panel.frame != frame { panel.setFrame(frame, display: true, animate: false) }
    }
}
