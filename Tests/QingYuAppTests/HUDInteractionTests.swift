import AppKit
import SwiftUI
import XCTest
@testable import QingYuApp

final class HUDInteractionTests: XCTestCase {
    @MainActor
    func testDragStaysInSessionAndDoesNotClickLauncher() async throws {
        let app = NSApplication.shared
        app.setActivationPolicy(.prohibited)
        try XCTSkipUnless(NSScreen.main != nil, "Requires a macOS display")
        let dir = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        defer { try? FileManager.default.removeItem(at: dir) }
        let vm = AppViewModel(dataDirectory: dir, enableSystemHooks: false)
        defer { vm.shutDown() }
        vm.isFloatingPanelVisible = true
        vm.hudMode = .candidates(await vm.pipeline.buildSession(rawText: "测试！测试！"))
        vm.commitCurrentResult()
        guard case .committed = vm.hudMode else { return XCTFail("Expected the sent banner") }

        let existing = Set(app.windows.map(ObjectIdentifier.init))
        let controller = FloatingHUDController(viewModel: vm)
        let panel = try XCTUnwrap(app.windows.first {
            !existing.contains(ObjectIdentifier($0)) && $0.contentView is NSHostingView<FloatingHUDView>
        })
        defer { controller.hide() }
        // AppKit dispatch needs an ordered window. Keep it invisible and send
        // events only inside this test process, never to the system event tap.
        panel.alphaValue = 0
        func present() async throws {
            controller.show()
            try await Task.sleep(for: .milliseconds(100))
            controller.resizeAndPosition()
        }
        func send(_ type: NSEvent.EventType, _ point: NSPoint) throws {
            let event = try XCTUnwrap(NSEvent.mouseEvent(
                with: type, location: point, modifierFlags: [], timestamp: ProcessInfo.processInfo.systemUptime,
                windowNumber: panel.windowNumber, context: nil, eventNumber: 1, clickCount: 1, pressure: 1))
            app.sendEvent(event)
        }
        try await present()
        let host = try XCTUnwrap(panel.contentView)
        let start = panel.frame
        let point = NSPoint(x: 55, y: start.height / 2)
        XCTAssertTrue(host.superview?.hitTest(point) is HUDDragArea.Handle)
        XCTAssertFalse(host.superview?.hitTest(NSPoint(x: start.width - 44, y: point.y)) is HUDDragArea.Handle)
        try send(.leftMouseDown, point)
        try send(.leftMouseDragged, NSPoint(x: point.x - 80, y: point.y + 90))
        try send(.leftMouseUp, point)
        XCTAssertFalse(panel.isKeyWindow)
        XCTAssertFalse(vm.sandboxText.isEmpty)
        let dropped = start.offsetBy(dx: -80, dy: 90)
        XCTAssertEqual(panel.frame, dropped)
        controller.hide()
        try await present()
        XCTAssertEqual(panel.frame, dropped)

        vm.dismissHUD()
        vm.setLauncher(.compact)
        try await present()
        let left = NSPoint(x: 55, y: panel.frame.height / 2)
        let compact = panel.frame
        try send(.leftMouseDown, left)
        try send(.leftMouseDragged, NSPoint(x: left.x + 45, y: left.y + 10))
        try send(.leftMouseUp, left)
        XCTAssertEqual(panel.frame, compact.offsetBy(dx: 45, dy: 10))
        XCTAssertEqual(vm.launcher, .compact)
        try send(.leftMouseDown, left)
        try send(.leftMouseUp, left)
        XCTAssertEqual(vm.launcher, .expanded)
    }
}
