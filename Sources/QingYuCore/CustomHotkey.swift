import Foundation

/// The on-disk key identifier is a Windows virtual key. AppKit translates physical
/// key positions, so a shortcut does not depend on the active IME or input source.
public struct CustomHotkey: Codable, Hashable, Sendable {
    public let key: UInt16
    public let modifiers: UInt8 // Ctrl, Option/Alt, Shift, Command/Win
    public var hold: Bool

    public init(key: UInt16, modifiers: UInt8, hold: Bool) {
        self.key = key
        self.modifiers = modifiers
        self.hold = hold
    }

    public static let macKeys: [UInt16: UInt16] = {
        var map: [UInt16: UInt16] = [
            36:13, 48:9, 49:32, 51:8, 117:46, 115:36, 119:35, 116:33, 121:34,
            123:37, 126:38, 124:39, 125:40, 59:162, 62:163, 58:164, 61:165,
            56:160, 60:161, 55:91, 54:92, 41:186, 24:187, 43:188, 27:189,
            47:190, 44:191, 50:192, 33:219, 42:220, 30:221, 39:222,
            67:106, 69:107, 78:109, 65:110, 75:111
        ]
        func add(_ positions: [UInt16], _ base: UInt16) {
            for (i, code) in positions.enumerated() { map[code] = base + UInt16(i) }
        }
        add([0,11,8,2,14,3,5,4,34,38,40,37,46,45,31,35,12,15,1,17,32,9,13,7,16,6], 65)
        add([29,18,19,20,21,23,22,26,28,25], 48)
        add([82,83,84,85,86,87,88,89,91,92], 96)
        add([122,120,99,118,96,97,98,100,101,109,103,111,105,107,113,106,64,79,80,90], 112)
        return map
    }()

    public static let escape = CustomHotkey(key: 27, modifiers: 0, hold: false)
    public var macCode: UInt16? { key == 27 ? 53 : Self.macKeys.first { $0.value == key }?.key }
    public var isModifier: Bool { (160...165).contains(key) || key == 91 || key == 92 }
    /// Modifiers that stay down while this key is held to talk.
    public var heldModifiers: UInt8 {
        guard hold else { return 0 }
        switch key {
        case 162, 163: return 1
        case 164, 165: return 2
        case 160, 161: return 4
        case 91, 92: return 8
        default: return modifiers
        }
    }
    public var isValid: Bool { key != 27 && macCode != nil && modifiers < 16 && (!isModifier || modifiers == 0) }
    public var title: String {
        let prefix = [(1,"⌃"), (2,"⌥"), (4,"⇧"), (8,"⌘")].compactMap {
            Int(modifiers) & $0.0 != 0 ? $0.1 : nil
        }.joined()
        let name: String
        switch key {
        case 27: name = "Esc"
        case 48...57, 65...90: name = String(UnicodeScalar(key)!)
        case 96...105: name = "Num \(key - 96)"
        case 112...131: name = "F\(key - 111)"
        case 162: name = uiText("左 Ctrl")
        case 163: name = uiText("右 Ctrl")
        case 164: name = uiText("左 Option")
        case 165: name = uiText("右 Option")
        case 160: name = uiText("左 Shift")
        case 161: name = uiText("右 Shift")
        case 91: name = uiText("左 Command")
        case 92: name = uiText("右 Command")
        default:
            name = [8:"⌫", 9:"Tab", 13:"Return", 32:"Space", 33:"PgUp", 34:"PgDn", 35:"End",
                    36:"Home", 37:"←", 38:"↑", 39:"→", 40:"↓", 46:"⌦", 106:"Num *", 107:"Num +",
                    109:"Num -", 110:"Num .", 111:"Num /", 186:";", 187:"=", 188:",", 189:"-",
                    190:".", 191:"/", 192:"`", 219:"[", 220:"\\", 221:"]", 222:"'"][key] ?? "?"
        }
        return prefix + name
    }
}

public extension AppSettings {
    var activeHotkey: CustomHotkey? { useCustomHotkey ? customHotkey : nil }
    var triggerBinding: CustomHotkey {
        if let activeHotkey { return activeHotkey }
        switch hotkeyPreset {
        case .optionSpace: return .init(key: 32, modifiers: 2, hold: false)
        case .controlShiftSpace: return .init(key: 32, modifiers: 5, hold: false)
        case .rightOptionHold: return .init(key: 165, modifiers: 0, hold: true)
        case .rightControlDoubleTap: return .init(key: 163, modifiers: 0, hold: false)
        }
    }

    func conflictsWithTrigger(_ key: CustomHotkey) -> Bool {
        let trigger = triggerBinding
        return key.key == trigger.key && (key.modifiers == trigger.modifiers || trigger.hold)
    }

    var activeCancelHotkey: CustomHotkey {
        guard let binding = cancelHotkey, binding.isValid, !conflictsWithTrigger(binding) else { return .escape }
        return CustomHotkey(key: binding.key, modifiers: binding.modifiers, hold: false)
    }

    /// The user may still be holding the dictation key when they press Cancel.
    var heldTriggerModifiers: UInt8 { triggerBinding.heldModifiers }

    var hotkeyTitle: String { activeHotkey?.title ?? hotkeyPreset.title }
    var hotkeyHint: String {
        if hotkeyMode == .pushToTalk { return uiText("按住说话，松开结束") }
        if activeHotkey == nil && hotkeyPreset == .rightControlDoubleTap { return hotkeyPreset.note }
        return uiText("按一下开始，再按一下结束")
    }
}
