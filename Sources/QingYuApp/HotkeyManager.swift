import Foundation
import AppKit
import Carbon.HIToolbox
import QingYuCore

/// Registers global hotkey triggers without altering any system security settings.
/// - Combo shortcuts (`⌥Space`, `⌃⇧Space`) use Carbon `RegisterEventHotKey`.
/// - Modifier hold (`Right Option`) uses `flagsChanged` monitors.
@MainActor
final class HotkeyManager {
    var onToggle: (() -> Void)?
    var onHoldStart: (() -> Void)?
    var onHoldEnd: (() -> Void)?

    private var hotKeyRef: EventHotKeyRef?
    private var eventHandlerRef: EventHandlerRef?
    private var globalFlagsMonitor: Any?
    private var localFlagsMonitor: Any?
    private var isRightOptionHeld = false

    isolated deinit {
        unregisterAll()
    }

    func configure(preset: HotkeyPreset) -> Bool {
        unregisterAll()
        switch preset {
        case .optionSpace:
            registerCarbonHotKey(keyCode: UInt32(kVK_Space), modifiers: UInt32(optionKey))
        case .controlShiftSpace:
            registerCarbonHotKey(keyCode: UInt32(kVK_Space), modifiers: UInt32(controlKey | shiftKey))
        case .rightOptionHold:
            installRightOptionMonitors()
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

    private func installRightOptionMonitors() {
        globalFlagsMonitor = NSEvent.addGlobalMonitorForEvents(matching: .flagsChanged) { [weak self] event in
            self?.handleFlagsChanged(event)
        }
        localFlagsMonitor = NSEvent.addLocalMonitorForEvents(matching: .flagsChanged) { [weak self] event in
            self?.handleFlagsChanged(event)
            return event
        }
    }

    private func handleFlagsChanged(_ event: NSEvent) {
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
