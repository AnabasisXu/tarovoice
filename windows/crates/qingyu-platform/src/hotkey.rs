use qingyu_core::HotkeyPreset;

use crate::INJECTED_EVENT_MARKER;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HotkeyEvent {
    TogglePressed,
    HoldStarted,
    HoldEnded,
}

#[allow(dead_code)]
pub(crate) mod vk {
    pub const SHIFT: u32 = 0x10;
    pub const CONTROL: u32 = 0x11;
    pub const MENU: u32 = 0x12;
    pub const SPACE: u32 = 0x20;
    pub const LWIN: u32 = 0x5B;
    pub const RWIN: u32 = 0x5C;
    pub const LSHIFT: u32 = 0xA0;
    pub const RSHIFT: u32 = 0xA1;
    pub const LCONTROL: u32 = 0xA2;
    pub const RCONTROL: u32 = 0xA3;
    pub const LMENU: u32 = 0xA4;
    pub const RMENU: u32 = 0xA5;
}

const ALTGR_SYNTHETIC_WINDOW_MS: u64 = 50;

#[derive(Debug, Clone, Copy)]
pub(crate) struct KeyInput {
    pub vk_code: u32,
    pub is_key_down: bool,
    pub is_extended: bool,
    pub is_injected: bool,
    pub extra_info: usize,
    pub timestamp_ms: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct KeyDecision {
    pub event: Option<HotkeyEvent>,
    pub suppress: bool,
}

impl KeyDecision {
    const fn pass() -> Self {
        Self {
            event: None,
            suppress: false,
        }
    }
}

/// Pure, platform-independent state machine for global hotkey matching and AltGr filtering.
#[derive(Debug)]
pub(crate) struct HotkeyStateMachine {
    preset: HotkeyPreset,
    enabled: bool,
    lctrl_down: bool,
    rctrl_down: bool,
    tap_down_ms: Option<u64>,
    first_release_ms: Option<u64>,
    lctrl_is_synthetic_altgr: bool,
    last_non_ext_lctrl_down_ms: Option<u64>,
    lshift_down: bool,
    rshift_down: bool,
    lalt_down: bool,
    ralt_down: bool,
    lwin_down: bool,
    rwin_down: bool,
    hold_active: bool,
    alt_gr_consumed: bool,
    toggle_latch: bool,
}

impl HotkeyStateMachine {
    #[allow(dead_code)]
    pub(crate) fn new(preset: HotkeyPreset, enabled: bool) -> Self {
        Self {
            preset,
            enabled,
            lctrl_down: false,
            rctrl_down: false,
            tap_down_ms: None,
            first_release_ms: None,
            lctrl_is_synthetic_altgr: false,
            last_non_ext_lctrl_down_ms: None,
            lshift_down: false,
            rshift_down: false,
            lalt_down: false,
            ralt_down: false,
            lwin_down: false,
            rwin_down: false,
            hold_active: false,
            alt_gr_consumed: false,
            toggle_latch: false,
        }
    }

    #[allow(dead_code)]
    pub(crate) fn update(&mut self, preset: HotkeyPreset, enabled: bool) -> Option<HotkeyEvent> {
        if !enabled || self.preset != preset {
            self.tap_down_ms = None;
            self.first_release_ms = None;
        }
        self.preset = preset;
        self.enabled = enabled;
        if (!enabled || preset != HotkeyPreset::RightOptionHold) && self.hold_active {
            self.hold_active = false;
            self.alt_gr_consumed = false;
            return Some(HotkeyEvent::HoldEnded);
        }
        None
    }

    #[allow(dead_code)]
    pub(crate) fn finish_hold(&mut self) -> Option<HotkeyEvent> {
        if self.hold_active {
            self.hold_active = false;
            self.alt_gr_consumed = false;
            Some(HotkeyEvent::HoldEnded)
        } else {
            None
        }
    }

    // Space is consumed, but the foreground app has already seen Alt-down.
    // Only mask a bare Alt for a recognized toggle, once per physical press.
    #[cfg(any(windows, test))]
    fn mask_alt_menu(&self, decision: &KeyDecision) -> bool {
        self.preset == HotkeyPreset::OptionSpace
            && decision.event == Some(HotkeyEvent::TogglePressed)
    }

    fn real_ctrl(&self) -> bool {
        (self.lctrl_down && !self.lctrl_is_synthetic_altgr) || self.rctrl_down
    }

    fn shift(&self) -> bool {
        self.lshift_down || self.rshift_down
    }

    fn alt(&self) -> bool {
        self.lalt_down || self.ralt_down
    }

    fn win(&self) -> bool {
        self.lwin_down || self.rwin_down
    }

    #[allow(dead_code)]
    pub(crate) fn handle(&mut self, input: KeyInput) -> KeyDecision {
        if input.is_injected || input.extra_info == INJECTED_EVENT_MARKER {
            return KeyDecision::pass();
        }

        let code = match input.vk_code {
            vk::CONTROL if input.is_extended => vk::RCONTROL,
            code => code,
        };
        let was_rctrl_down = self.rctrl_down;
        if code != vk::RCONTROL {
            self.tap_down_ms = None;
            self.first_release_ms = None;
        }
        let mut is_synthetic_altgr_lctrl_repeat = false;

        match code {
            vk::LCONTROL | vk::CONTROL => {
                if input.is_key_down {
                    if !input.is_extended {
                        if self.ralt_down && self.lctrl_is_synthetic_altgr {
                            is_synthetic_altgr_lctrl_repeat = true;
                        } else {
                            self.last_non_ext_lctrl_down_ms = Some(input.timestamp_ms);
                        }
                    } else {
                        self.last_non_ext_lctrl_down_ms = None;
                        self.lctrl_is_synthetic_altgr = false;
                    }
                    self.lctrl_down = true;
                } else {
                    self.lctrl_down = false;
                    self.lctrl_is_synthetic_altgr = false;
                    self.last_non_ext_lctrl_down_ms = None;
                }
            }
            vk::RCONTROL => self.rctrl_down = input.is_key_down,
            vk::LSHIFT | vk::SHIFT => self.lshift_down = input.is_key_down,
            vk::RSHIFT => self.rshift_down = input.is_key_down,
            vk::LMENU | vk::MENU => self.lalt_down = input.is_key_down,
            vk::RMENU => {
                if input.is_key_down {
                    if self.lctrl_down && !self.lctrl_is_synthetic_altgr {
                        if let Some(t) = self.last_non_ext_lctrl_down_ms {
                            if input.timestamp_ms.saturating_sub(t) <= ALTGR_SYNTHETIC_WINDOW_MS {
                                self.lctrl_is_synthetic_altgr = true;
                            }
                        }
                    }
                    self.ralt_down = true;
                } else {
                    self.ralt_down = false;
                    self.lctrl_is_synthetic_altgr = false;
                }
            }
            vk::LWIN => self.lwin_down = input.is_key_down,
            vk::RWIN => self.rwin_down = input.is_key_down,
            _ => {}
        }

        // A held Space can repeat after Alt is released. Keep the whole
        // press suppressed until key-up so a literal space cannot leak out.
        if code == vk::SPACE && self.toggle_latch {
            if !input.is_key_down { self.toggle_latch = false; }
            return KeyDecision { event: None, suppress: true };
        }

        if !self.enabled {
            return self.finish_hold().map_or(KeyDecision::pass(), |event| KeyDecision {
                event: Some(event),
                suppress: false,
            });
        }

        match self.preset {
            HotkeyPreset::RightControlDoubleTap => {
                if code != vk::RCONTROL || self.lctrl_down || self.shift() || self.alt() || self.win() {
                    return KeyDecision::pass();
                }
                if input.is_key_down {
                    if !was_rctrl_down {
                        self.tap_down_ms = Some(input.timestamp_ms);
                    }
                } else if let Some(start) = self.tap_down_ms.take() {
                    let first = self.first_release_ms.take();
                    if input.timestamp_ms.checked_sub(start).is_some_and(|ms| ms <= 300) {
                        if first.and_then(|t| start.checked_sub(t)).is_some_and(|ms| ms <= 360) {
                            return KeyDecision { event: Some(HotkeyEvent::TogglePressed), suppress: false };
                        }
                        self.first_release_ms = Some(input.timestamp_ms);
                    }
                }
                KeyDecision::pass()
            }
            HotkeyPreset::RightOptionHold => {
                if code == vk::RMENU {
                    if input.is_key_down {
                        if !self.hold_active
                            && !self.alt_gr_consumed
                            && !self.real_ctrl()
                            && !self.shift()
                            && !self.lalt_down
                            && !self.win()
                        {
                            self.hold_active = true;
                            return KeyDecision {
                                event: Some(HotkeyEvent::HoldStarted),
                                suppress: false,
                            };
                        }
                    } else {
                        let was_active = self.hold_active;
                        self.hold_active = false;
                        self.alt_gr_consumed = false;
                        if was_active {
                            return KeyDecision {
                                event: Some(HotkeyEvent::HoldEnded),
                                suppress: false,
                            };
                        }
                    }
                } else if input.is_key_down && self.hold_active && !is_synthetic_altgr_lctrl_repeat
                {
                    // Another key was pressed while holding Right Alt (e.g. AltGr+E or Alt+Tab):
                    // end the hold once and mark consumed so releasing Right Alt won't fire twice.
                    self.hold_active = false;
                    self.alt_gr_consumed = true;
                    return KeyDecision {
                        event: Some(HotkeyEvent::HoldEnded),
                        suppress: false,
                    };
                }
                KeyDecision::pass()
            }
            HotkeyPreset::OptionSpace | HotkeyPreset::ControlShiftSpace => {
                let chord = if self.preset == HotkeyPreset::OptionSpace {
                    self.alt() && !self.real_ctrl() && !self.shift()
                } else {
                    self.real_ctrl() && self.shift() && !self.alt()
                };
                if code == vk::SPACE && input.is_key_down && chord && !self.win() {
                    self.toggle_latch = true;
                    return KeyDecision { event: Some(HotkeyEvent::TogglePressed), suppress: true };
                }
                KeyDecision::pass()
            }
        }
    }
}

#[cfg(windows)]
mod imp {
    use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
    use std::sync::{mpsc, Arc, Mutex, OnceLock};
    use std::thread::JoinHandle;

    use qingyu_core::HotkeyPreset;
    use windows::Win32::Foundation::{HINSTANCE, LPARAM, LRESULT, WPARAM};
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::System::Threading::GetCurrentThreadId;
    use windows::Win32::UI::WindowsAndMessaging::{
        CallNextHookEx, DispatchMessageW, GetMessageW, PeekMessageW, PostThreadMessageW,
        SetWindowsHookExW, TranslateMessage, UnhookWindowsHookEx, HHOOK, KBDLLHOOKSTRUCT,
        LLKHF_EXTENDED, LLKHF_INJECTED, LLKHF_LOWER_IL_INJECTED, MSG, PM_NOREMOVE, WH_KEYBOARD_LL,
        WM_KEYDOWN, WM_KEYUP, WM_QUIT, WM_SYSKEYDOWN, WM_SYSKEYUP, WM_USER,
    };

    use super::{HotkeyEvent, HotkeyStateMachine, KeyInput};

    struct ActiveHook {
        generation: u64,
        machine: HotkeyStateMachine,
        tx: mpsc::Sender<HotkeyEvent>,
    }

    static NEXT_GEN: AtomicU64 = AtomicU64::new(1);
    static HOOK_SLOT: OnceLock<Mutex<Option<ActiveHook>>> = OnceLock::new();

    fn slot() -> &'static Mutex<Option<ActiveHook>> {
        HOOK_SLOT.get_or_init(|| Mutex::new(None))
    }

    unsafe extern "system" fn ll_keyboard_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
        if code >= 0 && lparam.0 != 0 {
            let msg = wparam.0 as u32;
            let is_down = matches!(msg, WM_KEYDOWN | WM_SYSKEYDOWN);
            let is_up = matches!(msg, WM_KEYUP | WM_SYSKEYUP);
            if is_down || is_up {
                let info = &*(lparam.0 as *const KBDLLHOOKSTRUCT);
                let flags = info.flags.0;
                let input = KeyInput {
                    vk_code: info.vkCode,
                    is_key_down: is_down,
                    is_extended: (flags & LLKHF_EXTENDED.0) != 0,
                    is_injected: (flags & (LLKHF_INJECTED.0 | LLKHF_LOWER_IL_INJECTED.0)) != 0,
                    extra_info: info.dwExtraInfo,
                    timestamp_ms: info.time as u64,
                };
                if let Ok(mut guard) = slot().lock() {
                    if let Some(active) = guard.as_mut() {
                        let decision = active.machine.handle(input);
                        let mask = active.machine.mask_alt_menu(&decision);
                        let pending = decision.event.map(|ev| (active.tx.clone(), ev));
                        // SendInput can reenter the hook. Never hold the hook lock across it.
                        drop(guard);
                        if mask {
                            crate::injector::mask_alt_menu();
                        }
                        if let Some((tx, ev)) = pending {
                            let _ = tx.send(ev);
                        }
                        if decision.suppress {
                            return LRESULT(1);
                        }
                    }
                }
            }
        }
        CallNextHookEx(HHOOK::default(), code, wparam, lparam)
    }

    struct Inner {
        thread_id: u32,
        hook_thread: Option<JoinHandle<()>>,
        dispatch_thread: Option<JoinHandle<()>>,
    }

    pub(super) struct PlatformHotkeyManager {
        generation: u64,
        installed: Arc<AtomicBool>,
        enabled: AtomicBool,
        inner: Mutex<Option<Inner>>,
    }

    impl PlatformHotkeyManager {
        pub(super) fn start(
            preset: HotkeyPreset,
            enabled: bool,
            on_event: impl Fn(HotkeyEvent) + Send + Sync + 'static,
        ) -> Result<Self, String> {
            let generation = NEXT_GEN.fetch_add(1, Ordering::Relaxed);
            let (ev_tx, ev_rx) = mpsc::channel::<HotkeyEvent>();
            let callback = Arc::new(on_event);
            let dispatch_cb = Arc::clone(&callback);
            let dispatch_thread = std::thread::Builder::new()
                .name("qingyu-hotkey-dispatch".to_string())
                .spawn(move || {
                    while let Ok(ev) = ev_rx.recv() {
                        dispatch_cb(ev);
                    }
                })
                .map_err(|e| qingyu_core::ui_text_fmt("无法启动快捷键分发线程：{0}", &[&e.to_string()]))?;

            {
                let mut guard = slot().lock().map_err(|_| qingyu_core::ui_text("快捷键状态锁异常"))?;
                *guard = Some(ActiveHook {
                    generation,
                    machine: HotkeyStateMachine::new(preset, enabled),
                    tx: ev_tx,
                });
            }

            let installed = Arc::new(AtomicBool::new(false));
            let installed_bg = Arc::clone(&installed);
            let (ready_tx, ready_rx) = mpsc::sync_channel::<Result<u32, String>>(1);

            let hook_thread = std::thread::Builder::new()
                .name("qingyu-hotkey-hook".to_string())
                .spawn(move || {
                    unsafe {
                        // Force-create the thread message queue before reporting readiness.
                        let mut dummy = MSG::default();
                        let _ = PeekMessageW(&mut dummy, None, WM_USER, WM_USER, PM_NOREMOVE);

                        let hmod = GetModuleHandleW(None)
                            .map(|m| HINSTANCE(m.0))
                            .unwrap_or_default();
                        let hook = match SetWindowsHookExW(
                            WH_KEYBOARD_LL,
                            Some(ll_keyboard_proc),
                            hmod,
                            0,
                        ) {
                            Ok(h) => h,
                            Err(e) => {
                                let _ = ready_tx.send(Err(qingyu_core::ui_text_fmt("无法注册全局快捷键钩子：{0}", &[&e.to_string()])));
                                return;
                            }
                        };

                        installed_bg.store(true, Ordering::Release);
                        let tid = GetCurrentThreadId();
                        let _ = ready_tx.send(Ok(tid));

                        let mut msg = MSG::default();
                        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
                            let _ = TranslateMessage(&msg);
                            DispatchMessageW(&msg);
                        }

                        installed_bg.store(false, Ordering::Release);
                        let _ = UnhookWindowsHookEx(hook);
                    }
                })
                .map_err(|e| {
                    Self::clear_slot(generation);
                    qingyu_core::ui_text_fmt("无法启动快捷键监听线程：{0}", &[&e.to_string()])
                })?;

            match ready_rx.recv() {
                Ok(Ok(thread_id)) => Ok(Self {
                    generation,
                    installed,
                    enabled: AtomicBool::new(enabled),
                    inner: Mutex::new(Some(Inner {
                        thread_id,
                        hook_thread: Some(hook_thread),
                        dispatch_thread: Some(dispatch_thread),
                    })),
                }),
                Ok(Err(err)) => {
                    Self::clear_slot(generation);
                    let _ = hook_thread.join();
                    let _ = dispatch_thread.join();
                    Err(err)
                }
                Err(_) => {
                    Self::clear_slot(generation);
                    let _ = hook_thread.join();
                    let _ = dispatch_thread.join();
                    Err(qingyu_core::ui_text("快捷键监听线程意外退出"))
                }
            }
        }

        fn clear_slot(generation: u64) {
            if let Ok(mut guard) = slot().lock() {
                if guard.as_ref().is_some_and(|a| a.generation == generation) {
                    if let Some(mut active) = guard.take() {
                        if let Some(ev) = active.machine.finish_hold() {
                            let _ = active.tx.send(ev);
                        }
                    }
                }
            }
        }

        pub(super) fn update(&self, preset: HotkeyPreset, enabled: bool) {
            self.enabled.store(enabled, Ordering::Release);
            if let Ok(mut guard) = slot().lock() {
                if let Some(active) = guard.as_mut() {
                    if active.generation == self.generation {
                        if let Some(ev) = active.machine.update(preset, enabled) {
                            let _ = active.tx.send(ev);
                        }
                    }
                }
            }
        }

        pub(super) fn is_active(&self) -> bool {
            self.installed.load(Ordering::Acquire) && self.enabled.load(Ordering::Acquire)
        }

        pub(super) fn stop(&self) {
            Self::clear_slot(self.generation);
            self.installed.store(false, Ordering::Release);
            let inner = self.inner.lock().ok().and_then(|mut g| g.take());
            if let Some(mut inner) = inner {
                unsafe {
                    let _ = PostThreadMessageW(inner.thread_id, WM_QUIT, WPARAM(0), LPARAM(0));
                }
                if let Some(handle) = inner.hook_thread.take() {
                    if handle.thread().id() != std::thread::current().id() {
                        let _ = handle.join();
                    }
                }
                if let Some(handle) = inner.dispatch_thread.take() {
                    if handle.thread().id() != std::thread::current().id() {
                        let _ = handle.join();
                    }
                }
            }
        }
    }
}

pub struct HotkeyManager {
    #[cfg(windows)]
    inner: imp::PlatformHotkeyManager,
    #[cfg(not(windows))]
    _private: (),
}

impl HotkeyManager {
    pub fn start(
        preset: HotkeyPreset,
        enabled: bool,
        on_event: impl Fn(HotkeyEvent) + Send + Sync + 'static,
    ) -> Result<Self, String> {
        #[cfg(windows)]
        {
            Ok(Self {
                inner: imp::PlatformHotkeyManager::start(preset, enabled, on_event)?,
            })
        }
        #[cfg(not(windows))]
        {
            let _ = (preset, enabled, on_event);
            Ok(Self { _private: () })
        }
    }

    pub fn update(&self, preset: HotkeyPreset, enabled: bool) {
        #[cfg(windows)]
        {
            self.inner.update(preset, enabled);
        }
        #[cfg(not(windows))]
        {
            let _ = (preset, enabled);
        }
    }

    pub fn is_active(&self) -> bool {
        #[cfg(windows)]
        {
            self.inner.is_active()
        }
        #[cfg(not(windows))]
        {
            false
        }
    }

    pub fn stop(&self) {
        #[cfg(windows)]
        {
            self.inner.stop();
        }
    }
}

impl Drop for HotkeyManager {
    fn drop(&mut self) {
        self.stop();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(vk_code: u32, down: bool, t: u64) -> KeyInput {
        KeyInput {
            vk_code,
            is_key_down: down,
            is_extended: vk_code == vk::RMENU,
            is_injected: false,
            extra_info: 0,
            timestamp_ms: t,
        }
    }

    #[test]
    fn only_two_clean_right_control_taps_toggle_on_release() {
        let mut sm = HotkeyStateMachine::new(HotkeyPreset::RightControlDoubleTap, true);
        let tap = |sm: &mut HotkeyStateMachine, t| {
            assert_eq!(sm.handle(key(vk::RCONTROL, true, t)), KeyDecision::pass());
            let up = sm.handle(key(vk::RCONTROL, false, t + 55));
            assert!(!up.suppress);
            up.event
        };
        assert_eq!(tap(&mut sm, 0), None);
        assert_eq!(tap(&mut sm, 135), Some(HotkeyEvent::TogglePressed));
        assert_eq!(tap(&mut sm, 235), None);
        assert_eq!(tap(&mut sm, 725), None);
        for vk in [vk::LCONTROL, vk::LSHIFT, vk::RMENU, 0x43, 0x56] {
            for (code, down) in [(vk::RCONTROL, true), (vk, true), (vk, false), (vk::RCONTROL, false)] {
                assert_eq!(sm.handle(key(code, down, 800)), KeyDecision::pass());
            }
            assert_eq!(tap(&mut sm, 850), None);
        }
        assert_eq!(sm.handle(key(vk::RCONTROL, true, 950)), KeyDecision::pass());
        assert_eq!(sm.handle(key(vk::RCONTROL, true, 1260)), KeyDecision::pass());
        assert_eq!(sm.handle(key(vk::RCONTROL, false, 1270)), KeyDecision::pass());
        assert_eq!(tap(&mut sm, 1320), None);
        sm.update(HotkeyPreset::RightControlDoubleTap, false);
        sm.update(HotkeyPreset::RightControlDoubleTap, true);
        assert_eq!(tap(&mut sm, 1450), None);
        let mut event = key(vk::CONTROL, true, 1570);
        event.is_extended = true;
        assert_eq!(sm.handle(event), KeyDecision::pass());
        event.is_key_down = false;
        event.timestamp_ms += 40;
        assert_eq!(sm.handle(event).event, Some(HotkeyEvent::TogglePressed));
    }

    #[test]
    fn alt_mask_only_on_recognized_chord_and_repeat_never_leaks_space() {
        let mut sm = HotkeyStateMachine::new(HotkeyPreset::OptionSpace, true);
        for code in [vk::LMENU, vk::RMENU] {
            assert_eq!(sm.handle(key(code, true, 10)), KeyDecision::pass());
            let chord = sm.handle(key(vk::SPACE, true, 12));
            assert!(sm.mask_alt_menu(&chord));
            assert_eq!(sm.handle(key(code, false, 15)), KeyDecision::pass());
            let repeat = sm.handle(key(vk::SPACE, true, 18));
            assert!(repeat.suppress && !sm.mask_alt_menu(&repeat));
            assert!(sm.handle(key(vk::SPACE, false, 21)).suppress);
            assert_eq!(sm.handle(key(vk::SPACE, true, 30)), KeyDecision::pass());
            assert_eq!(sm.handle(key(vk::SPACE, false, 36)), KeyDecision::pass());
        }
        sm.handle(key(vk::LMENU, true, 40));
        let tab = sm.handle(key(9, true, 42));
        assert!(!sm.mask_alt_menu(&tab) && !tab.suppress);
        sm.handle(key(vk::LMENU, false, 44));
        sm.update(HotkeyPreset::ControlShiftSpace, true);
        sm.handle(key(vk::LCONTROL, true, 50));
        sm.handle(key(vk::LSHIFT, true, 52));
        let ctrl = sm.handle(key(vk::SPACE, true, 54));
        assert!(ctrl.suppress && !sm.mask_alt_menu(&ctrl));
    }

    #[test]
    fn option_space_toggles_and_suppresses_without_repeat() {
        let mut sm = HotkeyStateMachine::new(HotkeyPreset::OptionSpace, true);
        assert_eq!(sm.handle(key(vk::LMENU, true, 10)), KeyDecision::pass());
        assert_eq!(
            sm.handle(key(vk::SPACE, true, 20)),
            KeyDecision {
                event: Some(HotkeyEvent::TogglePressed),
                suppress: true,
            }
        );
        // Auto-repeat while held must not re-fire, still suppressed.
        assert_eq!(
            sm.handle(key(vk::SPACE, true, 80)),
            KeyDecision {
                event: None,
                suppress: true,
            }
        );
        assert_eq!(
            sm.handle(key(vk::SPACE, false, 100)),
            KeyDecision {
                event: None,
                suppress: true,
            }
        );
        // With extra Ctrl held, must NOT trigger.
        assert_eq!(sm.handle(key(vk::LCONTROL, true, 110)), KeyDecision::pass());
        assert_eq!(sm.handle(key(vk::SPACE, true, 120)), KeyDecision::pass());
    }

    #[test]
    fn control_shift_space_toggles_only_with_exact_modifiers() {
        let mut sm = HotkeyStateMachine::new(HotkeyPreset::ControlShiftSpace, true);
        assert_eq!(sm.handle(key(vk::LCONTROL, true, 10)), KeyDecision::pass());
        assert_eq!(sm.handle(key(vk::SPACE, true, 20)), KeyDecision::pass());
        assert_eq!(sm.handle(key(vk::SPACE, false, 30)), KeyDecision::pass());
        assert_eq!(sm.handle(key(vk::LSHIFT, true, 40)), KeyDecision::pass());
        assert_eq!(
            sm.handle(key(vk::SPACE, true, 50)),
            KeyDecision {
                event: Some(HotkeyEvent::TogglePressed),
                suppress: true,
            }
        );
        assert_eq!(
            sm.handle(key(vk::SPACE, false, 60)),
            KeyDecision {
                event: None,
                suppress: true,
            }
        );
        // Adding Alt blocks Ctrl+Shift+Space.
        assert_eq!(sm.handle(key(vk::LMENU, true, 70)), KeyDecision::pass());
        assert_eq!(sm.handle(key(vk::SPACE, true, 80)), KeyDecision::pass());
    }

    #[test]
    fn right_option_hold_and_altgr_cancel_behavior() {
        let mut sm = HotkeyStateMachine::new(HotkeyPreset::RightOptionHold, true);
        // Synthetic AltGr: non-extended LCONTROL within 50ms before RMENU.
        let mut lc = key(vk::LCONTROL, true, 100);
        lc.is_extended = false;
        assert_eq!(sm.handle(lc), KeyDecision::pass());
        assert_eq!(
            sm.handle(key(vk::RMENU, true, 110)),
            KeyDecision {
                event: Some(HotkeyEvent::HoldStarted),
                suppress: false,
            }
        );
        // Synthetic AltGr repeat of LCONTROL does not cancel hold.
        let mut lc_rep = key(vk::LCONTROL, true, 200);
        lc_rep.is_extended = false;
        assert_eq!(sm.handle(lc_rep), KeyDecision::pass());
        // Pressing another key (e.g. 'E' = 0x45) ends hold once.
        assert_eq!(
            sm.handle(key(0x45, true, 210)),
            KeyDecision {
                event: Some(HotkeyEvent::HoldEnded),
                suppress: false,
            }
        );
        // Releasing RMENU afterwards does NOT emit a second HoldEnded.
        assert_eq!(sm.handle(key(vk::LCONTROL, false, 230)), KeyDecision::pass());
        assert_eq!(sm.handle(key(vk::RMENU, false, 235)), KeyDecision::pass());

        // Subsequent clean Right Alt hold fires start and end once.
        assert_eq!(
            sm.handle(key(vk::RMENU, true, 500)),
            KeyDecision {
                event: Some(HotkeyEvent::HoldStarted),
                suppress: false,
            }
        );
        assert_eq!(sm.handle(key(vk::RMENU, true, 600)), KeyDecision::pass());
        assert_eq!(
            sm.handle(key(vk::RMENU, false, 900)),
            KeyDecision {
                event: Some(HotkeyEvent::HoldEnded),
                suppress: false,
            }
        );
    }

    #[test]
    fn ignores_injected_and_marked_events() {
        let mut sm = HotkeyStateMachine::new(HotkeyPreset::RightOptionHold, true);
        let mut injected = key(vk::RMENU, true, 10);
        injected.is_injected = true;
        assert_eq!(sm.handle(injected), KeyDecision::pass());

        let mut marked = key(vk::RMENU, true, 20);
        marked.extra_info = INJECTED_EVENT_MARKER;
        assert_eq!(sm.handle(marked), KeyDecision::pass());
    }

    #[test]
    fn update_ends_active_hold_when_disabled_or_switched() {
        let mut sm = HotkeyStateMachine::new(HotkeyPreset::RightOptionHold, true);
        assert_eq!(
            sm.handle(key(vk::RMENU, true, 10)).event,
            Some(HotkeyEvent::HoldStarted)
        );
        assert_eq!(
            sm.update(HotkeyPreset::OptionSpace, true),
            Some(HotkeyEvent::HoldEnded)
        );
        assert_eq!(sm.update(HotkeyPreset::OptionSpace, false), None);
    }
}
