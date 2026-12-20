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

/// Registers global hotkey triggers without altering any system security settings.
/// - Combo shortcuts (`⌥Space`, `⌃⇧Space`) use Carbon `RegisterEventHotKey`.
/// - Modifier hold (`Right Option`) uses `flagsChanged` monitors.
@MainActor
final class HotkeyManager {
    var onToggle: (() -> Void)?
    var onHoldStart: (() -> Void)?
    var onHoldEnd: (() -> Void)?

    nonisolated(unsafe) private var hotKeyRef: EventHotKeyRef?
    nonisolated(unsafe) private var eventHandlerRef: EventHandlerRef?
    nonisolated(unsafe) private var globalFlagsMonitor: Any?
    nonisolated(unsafe) private var localFlagsMonitor: Any?
    private var isRightOptionHeld = false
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
        let handles = Handles(ref: ref, handler: handler, globalM: globalM, localM: localM)
        if Thread.isMainThread {
            handles.release()
        } else {
            DispatchQueue.main.async { handles.release() }
        }
    }

    func configure(preset: HotkeyPreset) -> Bool {
        unregisterAll()
        switch preset {
        case .optionSpace:
            registerCarbonHotKey(keyCode: UInt32(kVK_Space), modifiers: UInt32(optionKey))
        case .controlShiftSpace:
            registerCarbonHotKey(keyCode: UInt32(kVK_Space), modifiers: UInt32(controlKey | shiftKey))
        case .rightOptionHold, .rightControlDoubleTap:
            installModifierMonitors(doubleTap: preset == .rightControlDoubleTap)
            return localFlagsMonitor != nil && globalFlagsMonitor != nil
        }
        return hotKeyRef != nil
    }

    func unregisterAll() {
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
        if isRightOptionHeld { onHoldEnd?() }
        isRightOptionHeld = false
        controlTaps = RightControlTaps()
    }

    private func registerCarbonHotKey(keyCode: UInt32, modifiers: UInt32) {
        var eventType = EventTypeSpec(
            eventClass: OSType(kEventClassKeyboard),
            eventKind: UInt32(kEventHotKeyPressed)
        )

        let callback: EventHandlerUPP = { _, event, context in
            guard let event, let context else { return OSStatus(eventNotHandledErr) }
            var identifier = EventHotKeyID()
            guard GetEventParameter(event, EventParamName(kEventParamDirectObject),
                                    EventParamType(typeEventHotKeyID), nil,
                                    MemoryLayout<EventHotKeyID>.size, nil, &identifier) == noErr,
                  identifier.signature == 0x51595531, identifier.id == 1 else {
                return OSStatus(eventNotHandledErr)
            }
            let manager = Unmanaged<HotkeyManager>.fromOpaque(context).takeUnretainedValue()
            MainActor.assumeIsolated { manager.onToggle?() }
            return noErr
        }

        guard InstallEventHandler(
            GetApplicationEventTarget(),
            callback,
            1,
            &eventType,
            Unmanaged.passUnretained(self).toOpaque(),
            &eventHandlerRef
        ) == noErr else { return }

        let hotKeyID = EventHotKeyID(signature: OSType(0x51595531), id: 1) // 'QYU1'
        if RegisterEventHotKey(keyCode, modifiers, hotKeyID, GetApplicationEventTarget(), 0, &hotKeyRef) != noErr {
            unregisterAll()
        }
    }

    private func installModifierMonitors(doubleTap: Bool) {
        let mask: NSEvent.EventTypeMask = doubleTap
            ? [.flagsChanged, .keyDown, .keyUp, .leftMouseDown, .rightMouseDown, .otherMouseDown] : .flagsChanged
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
        guard event.keyCode == UInt16(kVK_RightOption) else { return }
        let optionDown = event.modifierFlags.rawValue & UInt(NX_DEVICERALTKEYMASK) != 0
        if optionDown && !isRightOptionHeld {
            isRightOptionHeld = true
            onHoldStart?()
        } else if !optionDown && isRightOptionHeld {
            isRightOptionHeld = false
            onHoldEnd?()
        }
    }
}
