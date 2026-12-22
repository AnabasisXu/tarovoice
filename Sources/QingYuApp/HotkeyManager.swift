import Foundation
import AppKit
import Carbon.HIToolbox
import QingYuCore

/// Match two short, isolated presses on release. Never consume a Control chord.
struct RightControlTaps {
    private var down: TimeInterval?
    private var released: TimeInterval?

    mutating func handle(isDown: Bool, at time: TimeInterval) -> Bool {
        if isDown {
            if down == nil { down = time }
            return false
        }
        defer { down = nil }
        guard let start = down, (0...0.30).contains(time - start) else {
            released = nil
            return false
        }
        if let first = released, (0...0.36).contains(start - first) {
            released = nil
            return true
        }
        released = time
        return false
    }
}

/// Finds a key-up that never arrived, for example because secure input or the lock screen took it.
/// Only trusts the polled state after it has reported the key as down during this press.
struct ReleaseWatch {
    private var seenDown = false
    private var up = 0

    mutating func missedRelease(isDown: Bool) -> Bool {
        if isDown {
            seenDown = true
            up = 0
            return false
        }
        up += 1
        return seenDown && up >= 3
    }
}

extension CustomHotkey {
    static func capture(_ event: NSEvent) -> CustomHotkey? {
        guard let key = macKeys[event.keyCode] else { return nil }
        let flags = event.modifierFlags
        var modifiers: UInt8 = 0
        if flags.contains(.control) { modifiers |= 1 }
        if flags.contains(.option) { modifiers |= 2 }
        if flags.contains(.shift) { modifiers |= 4 }
        if flags.contains(.command) { modifiers |= 8 }
        return CustomHotkey(key: key, modifiers: modifiers, hold: event.type == .flagsChanged)
    }

    var carbonModifiers: UInt32 {
        var value = UInt32(0)
        if modifiers & 1 != 0 { value |= UInt32(controlKey) }
        if modifiers & 2 != 0 { value |= UInt32(optionKey) }
        if modifiers & 4 != 0 { value |= UInt32(shiftKey) }
        if modifiers & 8 != 0 { value |= UInt32(cmdKey) }
        return value
    }

    static func modifierIsDown(_ event: NSEvent) -> Bool {
        let mask: Int32
        switch Int(event.keyCode) {
        case kVK_Control: mask = NX_DEVICELCTLKEYMASK
        case kVK_RightControl: mask = NX_DEVICERCTLKEYMASK
        case kVK_Option: mask = NX_DEVICELALTKEYMASK
        case kVK_RightOption: mask = NX_DEVICERALTKEYMASK
        case kVK_Shift: mask = NX_DEVICELSHIFTKEYMASK
        case kVK_RightShift: mask = NX_DEVICERSHIFTKEYMASK
        case kVK_Command: mask = NX_DEVICELCMDKEYMASK
        case kVK_RightCommand: mask = NX_DEVICERCMDKEYMASK
        default: return false
        }
        return event.modifierFlags.rawValue & UInt(mask) != 0
    }
}

/// Registers global hotkey triggers without altering any system security settings.
/// - Combo shortcuts (`⌥Space`, `⌃⇧Space`) use Carbon `RegisterEventHotKey`.
/// - Side-specific modifiers use `flagsChanged` monitors.
@MainActor
final class HotkeyManager {
    var onToggle: (() -> Void)?
    var onHoldStart: (() -> Void)?
    var onHoldEnd: (() -> Void)?
    /// The key turned out to be part of an ordinary combination such as ⌥←.
    var onHoldCancel: (() -> Void)?
    /// Other shortcuts of this app that may be pressed while this one is held, such as ⌥Space during ⌥.
    var companions: [CustomHotkey] = []
    var isHolding: Bool { keyHeld && holdMode && !cancelledHold }

    nonisolated(unsafe) private var hotKeyRef: EventHotKeyRef?
    nonisolated(unsafe) private var eventHandlerRef: EventHandlerRef?
    nonisolated(unsafe) private var globalFlagsMonitor: Any?
    nonisolated(unsafe) private var localFlagsMonitor: Any?
    // The start and cancel registrations share the application's event target.
    // Never accept an event queued for a previous registration.
    private static var nextID: UInt32 = 0
    private var registeredID: UInt32 = 0
    private var keyHeld = false
    private var cancelledHold = false
    private var allowedHeldModifiers: UInt8 = 0
    private var holdMode = false
    private var modifierCode = UInt16(kVK_RightOption)
    private var heldCode: UInt16?
    private var heldSince: TimeInterval = 0
    private var releaseTimer: Timer?
    private var releaseWatch = ReleaseWatch()
    private var cleanTap = false
    private var controlTaps = RightControlTaps()

    deinit {
        // Avoid `isolated deinit` (Swift 6.2+) so Xcode 16 / Swift 6.0–6.1 and macOS-15 CI build cleanly.
        let ref = hotKeyRef
        let handler = eventHandlerRef
        let globalM = globalFlagsMonitor
        let localM = localFlagsMonitor
        guard ref != nil || handler != nil || globalM != nil || localM != nil else { return }
        struct Handles: @unchecked Sendable {
            let ref: EventHotKeyRef?
            let handler: EventHandlerRef?
            let globalM: Any?
            let localM: Any?
            func release() {
                if let r = ref { UnregisterEventHotKey(r) }
                if let h = handler { RemoveEventHandler(h) }
                if let g = globalM { NSEvent.removeMonitor(g) }
                if let l = localM { NSEvent.removeMonitor(l) }
            }
        }
        // The release timer holds no strong reference and invalidates itself.
        let handles = Handles(ref: ref, handler: handler, globalM: globalM, localM: localM)
        if Thread.isMainThread {
            handles.release()
        } else {
            DispatchQueue.main.async { handles.release() }
        }
    }

    func configure(preset: HotkeyPreset, custom: CustomHotkey? = nil) -> Bool {
        unregisterAll()
        holdMode = custom?.hold ?? (preset == .rightOptionHold)
        if let custom {
            guard custom.isValid, let code = custom.macCode else { return false }
            if custom.isModifier {
                modifierCode = code
                heldCode = code
                installModifierMonitors(doubleTap: false)
                return localFlagsMonitor != nil && globalFlagsMonitor != nil
            }
            heldCode = code
            registerCarbonHotKey(keyCode: UInt32(code), modifiers: custom.carbonModifiers)
            return hotKeyRef != nil
        }
        modifierCode = UInt16(kVK_RightOption)
        switch preset {
        case .optionSpace:
            registerCarbonHotKey(keyCode: UInt32(kVK_Space), modifiers: UInt32(optionKey))
        case .controlShiftSpace:
            registerCarbonHotKey(keyCode: UInt32(kVK_Space), modifiers: UInt32(controlKey | shiftKey))
        case .rightOptionHold, .rightControlDoubleTap:
            heldCode = modifierCode
            installModifierMonitors(doubleTap: preset == .rightControlDoubleTap)
            return localFlagsMonitor != nil && globalFlagsMonitor != nil
        }
        return hotKeyRef != nil
    }

    func configureCancellation(_ shortcut: CustomHotkey, heldModifiers: UInt8 = 0) -> Bool {
        unregisterAll()
        guard shortcut == .escape || shortcut.isValid, let code = shortcut.macCode else { return false }
        holdMode = false
        if shortcut.isModifier {
            modifierCode = code
            allowedHeldModifiers = heldModifiers
            installModifierMonitors(doubleTap: false)
            return localFlagsMonitor != nil && globalFlagsMonitor != nil
        }
        let binding = CustomHotkey(key: shortcut.key, modifiers: shortcut.modifiers | heldModifiers, hold: false)
        registerCarbonHotKey(keyCode: UInt32(code), modifiers: binding.carbonModifiers)
        return hotKeyRef != nil
    }

    func cancelHeldPress() {
        cancelledHold = keyHeld && holdMode
        cleanTap = false
        controlTaps = RightControlTaps()
    }

    /// Another shortcut of this app was used. The system may hide that key press from the monitors here,
    /// and releasing its modifier would then look like a clean tap.
    func forgetTap() {
        cleanTap = false
        controlTaps = RightControlTaps()
    }

    func unregisterAll() {
        registeredID = 0
        heldCode = nil
        allowedHeldModifiers = 0
        if let ref = hotKeyRef {
            UnregisterEventHotKey(ref)
            hotKeyRef = nil
        }
        if let handler = eventHandlerRef {
            RemoveEventHandler(handler)
            eventHandlerRef = nil
        }
        if let m = globalFlagsMonitor {
            NSEvent.removeMonitor(m)
            globalFlagsMonitor = nil
        }
        if let m = localFlagsMonitor {
            NSEvent.removeMonitor(m)
            localFlagsMonitor = nil
        }
        let mustStop = keyHeld && holdMode && !cancelledHold
        cancelledHold = false
        keyHeld = false
        cleanTap = false
        if mustStop { onHoldEnd?() }
        controlTaps = RightControlTaps()
    }

    private func registerCarbonHotKey(keyCode: UInt32, modifiers: UInt32) {
        var types = [kEventHotKeyPressed, kEventHotKeyReleased].map {
            EventTypeSpec(eventClass: OSType(kEventClassKeyboard), eventKind: UInt32($0))
        }

        let callback: EventHandlerUPP = { _, event, context in
            guard let event, let context else { return OSStatus(eventNotHandledErr) }
            var identifier = EventHotKeyID()
            guard GetEventParameter(event, EventParamName(kEventParamDirectObject),
                                    EventParamType(typeEventHotKeyID), nil,
                                    MemoryLayout<EventHotKeyID>.size, nil, &identifier) == noErr,
                  identifier.signature == 0x51595531 else {
                return OSStatus(eventNotHandledErr)
            }
            let manager = Unmanaged<HotkeyManager>.fromOpaque(context).takeUnretainedValue()
            let down = GetEventKind(event) == UInt32(kEventHotKeyPressed)
            let id = identifier.id
            return MainActor.assumeIsolated {
                guard id == manager.registeredID else { return OSStatus(eventNotHandledErr) }
                manager.handlePress(down, hold: manager.holdMode)
                return noErr
            }
        }

        guard InstallEventHandler(
            GetApplicationEventTarget(),
            callback,
            types.count,
            &types,
            Unmanaged.passUnretained(self).toOpaque(),
            &eventHandlerRef
        ) == noErr else { return }

        Self.nextID &+= 1
        registeredID = Self.nextID
        let hotKeyID = EventHotKeyID(signature: OSType(0x51595531), id: registeredID) // 'QYU1'
        if RegisterEventHotKey(keyCode, modifiers, hotKeyID, GetApplicationEventTarget(), 0, &hotKeyRef) != noErr {
            unregisterAll()
        }
    }

    private func installModifierMonitors(doubleTap: Bool) {
        let mask: NSEvent.EventTypeMask = doubleTap || !holdMode
            ? [.flagsChanged, .keyDown, .keyUp, .leftMouseDown, .rightMouseDown, .otherMouseDown]
            : [.flagsChanged, .keyDown]
        globalFlagsMonitor = NSEvent.addGlobalMonitorForEvents(matching: mask) { [weak self] event in
            self?.handleModifier(event, doubleTap: doubleTap)
        }
        localFlagsMonitor = NSEvent.addLocalMonitorForEvents(matching: mask) { [weak self] event in
            self?.handleModifier(event, doubleTap: doubleTap)
            return event
        }
    }

    func handleModifier(_ event: NSEvent, doubleTap: Bool) {
        if doubleTap {
            let flags = event.modifierFlags
            guard event.type == .flagsChanged, event.keyCode == UInt16(kVK_RightControl),
                  flags.rawValue & UInt(NX_DEVICELCTLKEYMASK) == 0,
                  flags.intersection([.option, .command, .shift, .function]).isEmpty else {
                controlTaps = RightControlTaps()
                return
            }
            let down = flags.rawValue & UInt(NX_DEVICERCTLKEYMASK) != 0
            if controlTaps.handle(isDown: down, at: event.timestamp) { onToggle?() }
            return
        }
        guard event.type == .flagsChanged, event.keyCode == modifierCode else {
            cleanTap = false
            if event.type == .keyDown, let pressed = CustomHotkey.capture(event),
               companions.contains(where: { $0.key == pressed.key && $0.modifiers == pressed.modifiers }) { return }
            let pressed = event.type == .keyDown || event.type == .flagsChanged && CustomHotkey.modifierIsDown(event)
            if holdMode, keyHeld, !cancelledHold, pressed, event.timestamp - heldSince < 0.5 {
                cancelledHold = true
                onHoldCancel?()
            }
            return
        }
        let down = CustomHotkey.modifierIsDown(event)
        if holdMode {
            if down, !keyHeld { heldSince = event.timestamp }
            handlePress(down, hold: true)
        } else if down {
            let flags = CustomHotkey.capture(event)?.modifiers ?? 0
            cleanTap = flags.nonzeroBitCount == 1 || (flags & ~allowedHeldModifiers).nonzeroBitCount == 1
        } else if cleanTap {
            cleanTap = false
            onToggle?()
        }
    }

    func handlePress(_ down: Bool, hold: Bool) {
        guard down != keyHeld else { return }
        holdMode = hold
        keyHeld = down
        watchForRelease()
        if !down && cancelledHold {
            cancelledHold = false
            return
        }
        if holdMode {
            if down { onHoldStart?() } else { onHoldEnd?() }
        } else if down {
            onToggle?()
        }
    }

    private func watchForRelease() {
        releaseTimer?.invalidate()
        releaseTimer = nil
        guard keyHeld, holdMode, let code = heldCode else { return }
        releaseWatch = ReleaseWatch()
        let timer = Timer(timeInterval: 0.2, repeats: true) { [weak self] timer in
            guard let self else { return timer.invalidate() }
            MainActor.assumeIsolated {
                guard self.keyHeld else {
                    self.releaseTimer?.invalidate()
                    self.releaseTimer = nil
                    return
                }
                let key = CGKeyCode(code)
                let down = CGEventSource.keyState(.combinedSessionState, key: key) || CGEventSource.keyState(.hidSystemState, key: key)
                if self.releaseWatch.missedRelease(isDown: down) { self.handlePress(false, hold: true) }
            }
        }
        RunLoop.main.add(timer, forMode: .common)
        releaseTimer = timer
    }
}
