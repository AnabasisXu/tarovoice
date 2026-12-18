import Foundation

public struct FocusTarget: Equatable, Codable, Sendable {
    public var pid: Int32
    public var bundleID: String
    public var appName: String

    public func matches(_ other: FocusTarget?) -> Bool {
        pid > 0 && pid == other?.pid && bundleID == other?.bundleID
    }

    public init(pid: Int32, bundleID: String, appName: String) {
        self.pid = pid
        self.bundleID = bundleID
        self.appName = appName
    }
}

public enum InsertionDecision: Equatable, Sendable {
    /// Expected app is already frontmost; safe to paste immediately.
    case insertNow(FocusTarget)
    /// User clicked into QingYu's own editable HUD; reactivate expected target and verify before pasting.
    case reactivateTargetFirst(FocusTarget)
    /// User switched to a different app; ask for explicit confirmation to avoid inserting into the wrong app.
    case confirmFocusSwitch(expected: FocusTarget, actual: FocusTarget)
    /// Missing Accessibility permission; copy to clipboard and inform user.
    case copyOnlyNoPermission
    /// Expected target quit or cannot be identified; copy to clipboard safely.
    case copyOnlyTargetGone(String)
}

public enum FocusGuard {
    public static func evaluate(
        expected: FocusTarget?,
        frontmost: FocusTarget?,
        selfBundleID: String,
        isTargetAlive: Bool,
        hasAccessibility: Bool
    ) -> InsertionDecision {
        guard hasAccessibility else {
            return .copyOnlyNoPermission
        }
        guard let expected else {
            return .copyOnlyTargetGone(uiText("目标应用未知"))
        }
        guard isTargetAlive else {
            return .copyOnlyTargetGone(uiText("原目标应用「\(expected.appName)」已退出"))
        }
        guard let frontmost else {
            return .reactivateTargetFirst(expected)
        }
        if expected.matches(frontmost) {
            return .insertNow(expected)
        }
        if !selfBundleID.isEmpty && frontmost.bundleID == selfBundleID {
            return .reactivateTargetFirst(expected)
        }
        return .confirmFocusSwitch(expected: expected, actual: frontmost)
    }
}
