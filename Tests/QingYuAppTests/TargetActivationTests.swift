import XCTest
import QingYuCore
@testable import QingYuApp

final class TargetActivationTests: XCTestCase {
    @MainActor
    private final class Switch {
        let source = FocusTarget(pid: 119, bundleID: "test.source", appName: "Source")
        let target = FocusTarget(pid: 120, bundleID: "test.target", appName: "Target")
        var foreground: (Duration) -> FocusTarget? = { _ in nil }
        var time = Duration.zero
        var requestAccepted = true
        var requests = 0
        var retries = 0
        var live = true

        func run() async -> Bool {
            let activation = TextInjector.Activation(target, source: foreground(time)) {
                requests += 1
                return requestAccepted
            }
            return await activation.wait(
                frontmost: { self.foreground(self.time) },
                retry: { self.retries += 1 },
                stillCurrent: { self.live },
                elapsed: { self.time },
                pause: { duration in self.time += duration }
            )
        }
    }

    @MainActor
    func testAlreadyInTargetDoesNotActivateOrWait() async {
        let s = Switch()
        s.foreground = { [target = s.target] _ in target }
        s.requestAccepted = false
        let ready = await s.run()
        XCTAssertTrue(ready)
        XCTAssertEqual(s.requests, 0)
        XCTAssertEqual(s.retries, 0)
        XCTAssertEqual(s.time, .zero)
    }

    @MainActor
    func testDelayedSwitchIsNotLostAfter160ms() async {
        let s = Switch()
        s.foreground = { [target = s.target, source = s.source] time in
            if time < .milliseconds(50) { return source }
            return time >= .milliseconds(340) ? target : nil
        }
        let ready = await s.run()
        XCTAssertTrue(ready)
        XCTAssertEqual(s.requests, 1)
        XCTAssertLessThanOrEqual(s.retries, 1)
        XCTAssertLessThan(s.time, .milliseconds(400))
    }

    @MainActor
    func testRefusedRequestCanStillReachTheRightTarget() async {
        let s = Switch()
        s.requestAccepted = false
        s.foreground = { [unowned s] _ in s.retries == 1 ? s.target : s.source }
        let ready = await s.run()
        XCTAssertTrue(ready)
        XCTAssertEqual(s.retries, 1)
        XCTAssertLessThan(s.time, .milliseconds(160))
    }

    @MainActor
    func testAcceptedButIgnoredRequestGetsOneRetry() async {
        let s = Switch()
        s.foreground = { [unowned s] _ in s.retries == 1 ? s.target : s.source }
        let ready = await s.run()
        XCTAssertTrue(ready)
        XCTAssertEqual(s.requests, 1)
        XCTAssertEqual(s.retries, 1)
    }

    @MainActor
    func testDifferentForegroundIsNotOverridden() async {
        let s = Switch()
        let different = FocusTarget(pid: s.target.pid + 1, bundleID: s.target.bundleID, appName: s.target.appName)
        s.foreground = { [source = s.source] t in t < .milliseconds(40) ? source : different }
        let ready = await s.run()
        XCTAssertFalse(ready)
        XCTAssertEqual(s.retries, 0)
    }

    @MainActor
    func testTimedOutSwitchDoesNotKeepRetrying() async {
        let s = Switch()
        s.foreground = { [source = s.source] _ in source }
        let ready = await s.run()
        XCTAssertFalse(ready)
        XCTAssertEqual(s.requests, 1)
        XCTAssertEqual(s.retries, 1)
        XCTAssertLessThanOrEqual(s.time, .seconds(1))
    }

    @MainActor
    func testReplacedSessionStopsBeforeRetry() async {
        let s = Switch()
        s.foreground = { [unowned s] t in
            if t >= .milliseconds(20) { s.live = false }
            return s.source
        }
        let ready = await s.run()
        XCTAssertFalse(ready)
        XCTAssertEqual(s.retries, 0)
        XCTAssertLessThan(s.time, .milliseconds(160))
    }

    @MainActor
    func testFastSwitchDoesNotWaitForRetry() async {
        let s = Switch()
        s.requestAccepted = false
        s.foreground = { [unowned s] _ in s.requests == 0 ? s.source : s.target }
        let ready = await s.run()
        XCTAssertTrue(ready)
        XCTAssertEqual(s.retries, 0)
        XCTAssertEqual(s.time, .zero)
    }

    @MainActor
    func testChangeAfterClickDoesNotReclaimAnAlreadyActiveTarget() async {
        let s = Switch()
        let activation = TextInjector.Activation(s.target, source: s.target) {
            XCTFail("Already in the target")
            return false
        }
        let ready = await activation.wait(
            frontmost: { s.source }, retry: { XCTFail("New foreground must be respected") },
            stillCurrent: { true }, elapsed: { .zero }, pause: { _ in XCTFail("No wait needed") }
        )
        XCTAssertFalse(ready)
    }
}
