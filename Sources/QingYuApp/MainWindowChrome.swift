import SwiftUI
import AppKit

/// Merges the title bar into the main window: the content reaches the top edge and the window
/// buttons sit in the sidebar, next to the app name.
struct MainWindowChrome: NSViewRepresentable {
    static let barHeight: CGFloat = 52
    /// Where the content of the top row can start, right of the window buttons.
    static let buttonsWidth: CGFloat = 82

    @Binding var isFullScreen: Bool

    static func apply(to window: NSWindow) {
        window.styleMask.insert(.fullSizeContentView)
        window.titleVisibility = .hidden
        window.titlebarAppearsTransparent = true
        window.titlebarSeparatorStyle = .none
        // An empty toolbar makes the bar `barHeight` tall and centers the window buttons in it.
        if window.toolbar == nil { window.toolbar = NSToolbar(identifier: "main") }
        window.toolbarStyle = .unified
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
            center.addObserver(self, selector: #selector(willEnterFullScreen),
                               name: NSWindow.willEnterFullScreenNotification, object: window)
            center.addObserver(self, selector: #selector(willExitFullScreen),
                               name: NSWindow.willExitFullScreenNotification, object: window)
        }

        @objc private func willEnterFullScreen() {
            // In full screen a toolbar stays visible and would cover the top row.
            window?.toolbar = nil
            onFullScreenChange(true)
        }

        @objc private func willExitFullScreen() {
            if let window { MainWindowChrome.apply(to: window) }
            onFullScreenChange(false)
        }
    }
}
