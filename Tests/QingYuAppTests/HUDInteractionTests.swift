import AppKit
import SwiftUI
import XCTest
@testable import QingYuApp

final class HUDInteractionTests: XCTestCase {
    @MainActor
    private struct Fixture {
        let vm: AppViewModel
        let controller: FloatingHUDController
        let panel: NSWindow

        func present() async throws {
            controller.show()
            try await Task.sleep(for: .milliseconds(100))
            controller.resizeAndPosition()
            panel.displayIfNeeded()
        }

        func grip(at point: NSPoint) -> HUDDragArea.Handle? {
            func find(in view: NSView) -> HUDDragArea.Handle? {
                if let grip = view as? HUDDragArea.Handle, grip.containsPointer(point, in: panel) {
                    return grip
                }
                for child in view.subviews {
                    if let handle = find(in: child) { return handle }
                }
                return nil
            }
            return panel.contentView.flatMap(find)
        }

        func send(_ type: NSEvent.EventType, _ point: NSPoint) throws {
            let event = try XCTUnwrap(NSEvent.mouseEvent(
                with: type, location: point, modifierFlags: [], timestamp: ProcessInfo.processInfo.systemUptime,
                windowNumber: panel.windowNumber, context: nil, eventNumber: 1, clickCount: 1, pressure: 1))
            NSApplication.shared.sendEvent(event)
        }
    }

    @MainActor
    private func withHUD(_ operation: @MainActor (Fixture) async throws -> Void) async throws {
        let app = NSApplication.shared
        app.setActivationPolicy(.prohibited)
        try XCTSkipUnless(NSScreen.main != nil, "Requires a macOS display")
        let dir = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        defer { try? FileManager.default.removeItem(at: dir) }
        let vm = AppViewModel(dataDirectory: dir, enableSystemHooks: false)
        defer { vm.shutDown() }
        vm.isFloatingPanelVisible = true
        let existing = Set(app.windows.map(ObjectIdentifier.init))
        let controller = FloatingHUDController(viewModel: vm)
        let panel = try XCTUnwrap(app.windows.first {
            !existing.contains(ObjectIdentifier($0)) && $0.contentView is NSHostingView<FloatingHUDView>
        })
        defer { controller.hide() }
        // AppKit dispatch needs an ordered window. Keep it invisible and send
        // events only inside this test process, never to the system event tap.
        panel.alphaValue = 0
        try await operation(Fixture(vm: vm, controller: controller, panel: panel))
    }

    @MainActor
    func testDragStaysInSessionAndDoesNotClickLauncher() async throws {
        try await withHUD { hud in
            let (vm, panel) = (hud.vm, hud.panel)
            vm.hudMode = .candidates(await vm.pipeline.buildSession(rawText: "测试！测试！"))
            vm.commitCurrentResult()
            guard case .committed = vm.hudMode else { return XCTFail("Expected the sent banner") }
            try await hud.present()
            let host = try XCTUnwrap(panel.contentView)
            let start = panel.frame
            let point = NSPoint(x: 55, y: start.height / 2)
            XCTAssertTrue(host.superview?.hitTest(point) is HUDDragArea.Handle)
            XCTAssertFalse(host.superview?.hitTest(NSPoint(x: start.width - 44, y: point.y)) is HUDDragArea.Handle)
            try hud.send(.leftMouseDown, point)
            try hud.send(.leftMouseDragged, NSPoint(x: point.x - 80, y: point.y + 90))
            try hud.send(.leftMouseUp, point)
            XCTAssertFalse(panel.isKeyWindow)
            XCTAssertFalse(vm.sandboxText.isEmpty)
            let dropped = start.offsetBy(dx: -80, dy: 90)
            XCTAssertEqual(panel.frame, dropped)
            hud.controller.hide()
            try await hud.present()
            XCTAssertEqual(panel.frame, dropped)

            vm.dismissHUD()
            vm.setLauncher(.compact)
            try await hud.present()
            let left = NSPoint(x: 55, y: panel.frame.height / 2)
            let compact = panel.frame
            XCTAssertNotNil(hud.grip(at: left)?.onClick)
            XCTAssertNil(hud.grip(at: NSPoint(x: compact.width - 42, y: left.y)))
            try hud.send(.leftMouseDown, left)
            try hud.send(.leftMouseDragged, NSPoint(x: left.x + 45, y: left.y + 10))
            try hud.send(.leftMouseUp, left)
            XCTAssertEqual(panel.frame, compact.offsetBy(dx: 45, dy: 10))
            XCTAssertEqual(vm.launcher, .compact)
            try hud.send(.leftMouseDown, left)
            try hud.send(.leftMouseUp, left)
            XCTAssertEqual(vm.launcher, .expanded)
        }
    }

    @MainActor
    func testDraggingThroughRecordingTranscriptionAndCompletion() async throws {
        try await withHUD { hud in
            let (vm, panel) = (hud.vm, hud.panel)
            let session = await vm.pipeline.buildSession(rawText: "明天下午开会。")
            vm.hudMode = .recording(appName: "Notes", scene: .chat, location: .local)
            try await hud.present()
            let anchor = NSPoint(x: 55, y: panel.frame.height / 2)
            let down = panel.convertPoint(toScreen: anchor)
            try hud.send(.leftMouseDown, anchor)
            for step in 1...30 {
                if step == 8 {
                    vm.hudMode = .transcribing(engineLabel: "Qwen", location: .local)
                    try await hud.present()
                }
                if step == 18 {
                    vm.finishAudioSession(session, inSandbox: true, rawInputAtStart: vm.sandboxRawInput)
                    try await hud.present()
                }
                let point = NSPoint(x: down.x - CGFloat(step * 2), y: down.y + CGFloat(step * 3))
                try hud.send(.leftMouseDragged, panel.convertPoint(fromScreen: point))
                XCTAssertEqual(panel.convertPoint(toScreen: anchor), point)
                XCTAssertFalse(panel.isKeyWindow)
            }
            try hud.send(.leftMouseUp, anchor)
            guard case .committed = vm.hudMode else { return XCTFail("Expected a single completed dictation") }
            XCTAssertEqual(vm.sandboxText, session.editedText)
            let dropped = panel.frame
            hud.controller.hide()
            try await hud.present()
            XCTAssertEqual(panel.frame, dropped)
            vm.undoLastCommit()
            XCTAssertEqual(vm.sandboxText, "")
        }
    }
}
