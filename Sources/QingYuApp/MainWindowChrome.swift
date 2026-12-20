import SwiftUI
import AppKit

/// Merges the title bar into the main window: the content reaches the top edge and the window
/// buttons sit in the sidebar, next to the app name.
///
/// An empty toolbar would make room for a taller row too, but before macOS 27 it takes the clicks
/// meant for the controls below it. So the buttons are moved instead.
struct MainWindowChrome: NSViewRepresentable {
    static let barHeight: CGFloat = 62
    /// Where the content of the top row can start, right of the window buttons.
    static let buttonsWidth: CGFloat = 82
    /// The height of the standard title bar, which SwiftUI adds to the content.
    static let nativeBarHeight = NSWindow.frameRect(forContentRect: .zero, styleMask: .titled).height

    @Binding var isFullScreen: Bool

    static func apply(to window: NSWindow) {
        window.styleMask.insert(.fullSizeContentView)
        window.titleVisibility = .hidden
        window.titlebarAppearsTransparent = true
        window.titlebarSeparatorStyle = .none
        placeButtons(in: window)
    }

    /// Centers the window buttons in the top row.
    static func placeButtons(in window: NSWindow) {
        guard !window.styleMask.contains(.fullScreen),
              let bar = window.standardWindowButton(.closeButton)?.superview, let container = bar.superview,
              let frameView = container.superview else { return }
        // The title bar has to cover the buttons, or they would not get clicks.
        let frame = NSRect(x: 0, y: frameView.isFlipped ? 0 : frameView.bounds.height - barHeight,
                           width: frameView.bounds.width, height: barHeight)
        if container.frame != frame { container.frame = frame }
        if bar.frame != container.bounds { bar.frame = container.bounds }
        for (index, type) in [NSWindow.ButtonType.closeButton, .miniaturizeButton, .zoomButton].enumerated() {
            guard let button = window.standardWindowButton(type) else { continue }
            let origin = NSPoint(x: 19 + CGFloat(index) * 20, y: ((barHeight - button.frame.height) / 2).rounded())
            if button.frame.origin != origin { button.setFrameOrigin(origin) }
        }
    }

    func makeNSView(context: Context) -> NSView {
        let view = Anchor()
        view.onFullScreenChange = { isFullScreen = $0 }
        return view
    }

    func updateNSView(_ view: NSView, context: Context) {}

    private final class Anchor: NSView {
        var onFullScreenChange: (Bool) -> Void = { _ in }

        override func viewDidMoveToWindow() {
            super.viewDidMoveToWindow()
            let center = NotificationCenter.default
            center.removeObserver(self)
            guard let window else { return }
            MainWindowChrome.apply(to: window)
            // AppKit puts the buttons back whenever it lays out the title bar.
            let close = window.standardWindowButton(.closeButton)
            for view in [close, close?.superview, close?.superview?.superview].compactMap({ $0 }) {
                view.postsFrameChangedNotifications = true
                center.addObserver(self, selector: #selector(placeButtons),
                                   name: NSView.frameDidChangeNotification, object: view)
            }
            center.addObserver(self, selector: #selector(placeButtons),
                               name: NSWindow.didResizeNotification, object: window)
            center.addObserver(self, selector: #selector(willEnterFullScreen),
                               name: NSWindow.willEnterFullScreenNotification, object: window)
            center.addObserver(self, selector: #selector(didExitFullScreen),
                               name: NSWindow.didExitFullScreenNotification, object: window)
        }

        @objc private func placeButtons() {
            if let window { MainWindowChrome.placeButtons(in: window) }
        }

        @objc private func willEnterFullScreen() { onFullScreenChange(true) }

        @objc private func didExitFullScreen() {
            onFullScreenChange(false)
            placeButtons()
        }
    }
}

/// Moves the window when dragged and zooms it on a double click, like a native title bar. Goes
/// behind the controls of the top row.
struct WindowDragArea: NSViewRepresentable {
    func makeNSView(context: Context) -> NSView { DragView() }
    func updateNSView(_ view: NSView, context: Context) {}

    private final class DragView: NSView {
        override var mouseDownCanMoveWindow: Bool { false }
        override func acceptsFirstMouse(for event: NSEvent?) -> Bool { true }

        override func mouseDown(with event: NSEvent) {
            guard let window else { return }
            guard event.clickCount == 2 else { return window.performDrag(with: event) }
            switch UserDefaults.standard.string(forKey: "AppleActionOnDoubleClick") {
            case "None": break
            case "Minimize": window.performMiniaturize(nil)
            default: window.performZoom(nil)
            }
        }
    }
}
