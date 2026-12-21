#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayEvent {
    TogglePopover { anchor_x: i32, anchor_y: i32 },
    OpenMainWindow,
    ToggleDictation,
    ToggleLauncher,
    /// The PC is going to sleep, or the session was locked or disconnected.
    SessionPaused,
    Quit,
}

#[allow(dead_code)]
fn decode_tray_icon_rgba(png_bytes: &[u8]) -> Option<(u32, u32, Vec<u8>)> {
    if png_bytes.is_empty() {
        return None;
    }
    let img = image::load_from_memory(png_bytes).ok()?;
    let rgba = if img.width() == 32 && img.height() == 32 {
        img.to_rgba8()
    } else {
        img.resize_exact(32, 32, image::imageops::FilterType::Lanczos3)
            .to_rgba8()
    };
    Some((rgba.width(), rgba.height(), rgba.into_raw()))
}

#[cfg(windows)]
mod imp {
    use std::ffi::c_void;
    use std::sync::atomic::{AtomicIsize, Ordering};
    use std::sync::{mpsc, Arc, Mutex};
    use std::thread::JoinHandle;

    use qingyu_core::ui_text;
    use windows::core::{w, GUID, PCWSTR};
    use windows::Win32::Foundation::{
        ERROR_ALREADY_EXISTS, ERROR_CLASS_ALREADY_EXISTS, GetLastError, HANDLE, HINSTANCE, HWND,
        LPARAM, LRESULT, POINT, TRUE, WPARAM,
    };
    use windows::Win32::Graphics::Gdi::{
        CreateBitmap, CreateDIBSection, DeleteObject, GetDC, ReleaseDC, BITMAPINFO,
        BITMAPV5HEADER, BI_BITFIELDS, DIB_RGB_COLORS, HBITMAP,
    };
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::System::RemoteDesktop::{
        WTSRegisterSessionNotification, WTSUnRegisterSessionNotification, NOTIFY_FOR_THIS_SESSION,
    };
    use windows::Win32::System::Threading::{CreateMutexW, GetCurrentProcessId, ReleaseMutex};
    use windows::Win32::UI::Accessibility::{SetWinEventHook, UnhookWinEvent, HWINEVENTHOOK};
    use windows::Win32::UI::Shell::{
        Shell_NotifyIconGetRect, Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD,
        NIM_DELETE, NIM_MODIFY, NOTIFYICONDATAW, NOTIFYICONIDENTIFIER,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        AppendMenuW, CreateIconIndirect, CreatePopupMenu, CreateWindowExW, DefWindowProcW,
        DestroyIcon, DestroyMenu, DestroyWindow, DispatchMessageW, GetCursorPos,
        GetForegroundWindow, GetWindowLongPtrW, GetWindowThreadProcessId, IsWindow,
        IsWindowVisible, LoadIconW, PostMessageW, PostQuitMessage, RegisterClassW,
        RegisterWindowMessageW, SetForegroundWindow, SetWindowLongPtrW, TrackPopupMenu,
        TranslateMessage, CREATESTRUCTW, EVENT_SYSTEM_FOREGROUND, GWL_EXSTYLE, GWLP_USERDATA,
        HICON, ICONINFO, IDI_APPLICATION, MF_SEPARATOR, MF_STRING, MSG, OBJID_WINDOW,
        TPM_NONOTIFY, TPM_RETURNCMD, TPM_RIGHTBUTTON, WINEVENT_OUTOFCONTEXT,
        WINEVENT_SKIPOWNPROCESS, WM_APP, WM_CLOSE, WM_CONTEXTMENU, WM_DESTROY, WM_LBUTTONUP,
        WM_NCCREATE, WM_NULL, WM_RBUTTONUP, WNDCLASSW, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
        WS_OVERLAPPED, EVENT_SYSTEM_DESKTOPSWITCH, KillTimer, PBT_APMSUSPEND, SetTimer, WM_POWERBROADCAST,
        WM_TIMER, WM_WTSSESSION_CHANGE, WTS_CONSOLE_DISCONNECT, WTS_REMOTE_DISCONNECT, WTS_SESSION_LOCK,
    };

    use super::TrayEvent;
    use crate::win_util::to_wide;

    const WM_TRAY_ICON: u32 = WM_APP + 1;
    const WM_UPDATE_TOOLTIP: u32 = WM_APP + 2;
    const TRAY_ICON_ID: u32 = 1;
    const ADD_ICON_TIMER: usize = 1;

    const CMD_OPEN: usize = 1001;
    const CMD_DICTATE: usize = 1002;
    const CMD_LAUNCHER: usize = 1003;
    const CMD_QUIT: usize = 1004;

    /// Last foreground window that belongs to another app, updated by the foreground hook.
    static LAST_EXTERNAL_HWND: AtomicIsize = AtomicIsize::new(0);
    /// Window the user was working in when they clicked the tray icon. Closing the menu or popover
    /// makes Windows activate whatever is next in Z-order, which the foreground hook then records
    /// in `LAST_EXTERNAL_HWND`; this snapshot is not touched by that churn.
    static TRAY_CAPTURED_HWND: AtomicIsize = AtomicIsize::new(0);

    unsafe fn is_trackable_external_hwnd(hwnd: HWND) -> bool {
        if hwnd.0.is_null() || !IsWindow(hwnd).as_bool() || !IsWindowVisible(hwnd).as_bool() {
            return false;
        }
        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        if pid == 0 || pid == GetCurrentProcessId() {
            return false;
        }
        if crate::window_style::is_shell_taskbar_hwnd(hwnd) {
            return false;
        }
        let ex = GetWindowLongPtrW(hwnd, GWL_EXSTYLE) as u32;
        (ex & WS_EX_NOACTIVATE.0) == 0
    }

    unsafe extern "system" fn foreground_event_proc(
        _hook: HWINEVENTHOOK,
        _event: u32,
        hwnd: HWND,
        id_object: i32,
        id_child: i32,
        _event_thread: u32,
        _event_time: u32,
    ) {
        if id_object == OBJID_WINDOW.0 && id_child == 0 && is_trackable_external_hwnd(hwnd) {
            LAST_EXTERNAL_HWND.store(hwnd.0 as isize, Ordering::SeqCst);
        }
    }

    /// UAC prompts and Ctrl+Alt+Del take the keyboard to another desktop, together with its key-ups.
    unsafe extern "system" fn desktop_switch_proc(
        _hook: HWINEVENTHOOK,
        _event: u32,
        _hwnd: HWND,
        _id_object: i32,
        _id_child: i32,
        _event_thread: u32,
        _event_time: u32,
    ) {
        crate::hotkey::release_all_keys(true);
    }

    /// Snapshots the external window for a tray interaction. Must run before we call
    /// `SetForegroundWindow` on any of our own windows.
    unsafe fn capture_tray_target() {
        let fg = GetForegroundWindow();
        if is_trackable_external_hwnd(fg) {
            LAST_EXTERNAL_HWND.store(fg.0 as isize, Ordering::SeqCst);
        }
        // Clicking the icon usually hands the foreground to the taskbar first, so fall back to the
        // window the hook saw right before that.
        TRAY_CAPTURED_HWND.store(LAST_EXTERNAL_HWND.load(Ordering::SeqCst), Ordering::SeqCst);
    }

    pub(super) fn take_tray_captured_window() -> Option<usize> {
        validate_external(TRAY_CAPTURED_HWND.swap(0, Ordering::SeqCst))
    }

    pub(super) fn clear_tray_captured_window() {
        TRAY_CAPTURED_HWND.store(0, Ordering::SeqCst);
    }

    pub(super) fn last_external_foreground_window() -> Option<usize> {
        validate_external(LAST_EXTERNAL_HWND.load(Ordering::SeqCst))
    }

    fn validate_external(raw: isize) -> Option<usize> {
        if raw == 0 {
            return None;
        }
        let hwnd = HWND(raw as *mut c_void);
        if unsafe { is_trackable_external_hwnd(hwnd) } {
            Some(raw as usize)
        } else {
            None
        }
    }

    struct MenuLabels {
        open: String,
        dictate: String,
        launcher: String,
        quit: String,
    }

    struct TrayShared {
        tooltip: String,
        labels: MenuLabels,
    }

    struct TrayWindowState {
        shared: Arc<Mutex<TrayShared>>,
        tx: mpsc::Sender<TrayEvent>,
        hicon: HICON,
        taskbar_created: u32,
    }

    fn fill_tip(dst: &mut [u16; 128], text: &str) {
        dst.fill(0);
        for (slot, unit) in dst.iter_mut().take(127).zip(text.encode_utf16()) {
            *slot = unit;
        }
    }

    fn build_nid(hwnd: HWND, hicon: HICON, tooltip: &str) -> NOTIFYICONDATAW {
        let mut nid = NOTIFYICONDATAW {
            cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: hwnd,
            uID: TRAY_ICON_ID,
            uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP,
            uCallbackMessage: WM_TRAY_ICON,
            hIcon: hicon,
            ..Default::default()
        };
        fill_tip(&mut nid.szTip, tooltip);
        nid
    }

    fn create_hicon_from_png(png_bytes: &[u8]) -> (HICON, bool) {
        if let Some((w, h, rgba)) = super::decode_tray_icon_rgba(png_bytes) {
            if let Some(icon) = create_hicon_from_rgba(w, h, &rgba) {
                return (icon, true);
            }
        }
        let fallback = unsafe { LoadIconW(HINSTANCE::default(), IDI_APPLICATION) }.unwrap_or_default();
        (fallback, false)
    }

    fn create_hicon_from_rgba(width: u32, height: u32, rgba: &[u8]) -> Option<HICON> {
        let expected = (width as usize).checked_mul(height as usize)?.checked_mul(4)?;
        if rgba.len() < expected || width == 0 || height == 0 {
            return None;
        }
        let mut header = BITMAPV5HEADER {
            bV5Size: std::mem::size_of::<BITMAPV5HEADER>() as u32,
            bV5Width: width as i32,
            bV5Height: -(height as i32), // top-down DIB
            bV5Planes: 1,
            bV5BitCount: 32,
            bV5Compression: BI_BITFIELDS,
            bV5RedMask: 0x00FF_0000,
            bV5GreenMask: 0x0000_FF00,
            bV5BlueMask: 0x0000_00FF,
            bV5AlphaMask: 0xFF00_0000,
            ..Default::default()
        };
        let mut bits: *mut c_void = std::ptr::null_mut();
        let color: HBITMAP = unsafe {
            let hdc = GetDC(HWND::default());
            let bmp = CreateDIBSection(
                hdc,
                &mut header as *mut BITMAPV5HEADER as *const BITMAPINFO,
                DIB_RGB_COLORS,
                &mut bits,
                None,
                0,
            );
            let _ = ReleaseDC(HWND::default(), hdc);
            bmp.ok()?
        };
        if bits.is_null() {
            unsafe {
                let _ = DeleteObject(color);
            }
            return None;
        }
        let dst = unsafe { std::slice::from_raw_parts_mut(bits as *mut u8, expected) };
        for (px_in, px_out) in rgba[..expected].chunks_exact(4).zip(dst.chunks_exact_mut(4)) {
            px_out[0] = px_in[2]; // B
            px_out[1] = px_in[1]; // G
            px_out[2] = px_in[0]; // R
            px_out[3] = px_in[3]; // A
        }

        let mask = unsafe { CreateBitmap(width as i32, height as i32, 1, 1, None) };
        let icon_info = ICONINFO {
            fIcon: TRUE,
            xHotspot: 0,
            yHotspot: 0,
            hbmMask: mask,
            hbmColor: color,
        };
        let icon = unsafe { CreateIconIndirect(&icon_info) }.ok();
        unsafe {
            let _ = DeleteObject(color);
            if !mask.0.is_null() {
                let _ = DeleteObject(mask);
            }
        }
        icon
    }

    unsafe extern "system" fn tray_wnd_proc(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        if msg == WM_NCCREATE {
            let cs = &*(lparam.0 as *const CREATESTRUCTW);
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, cs.lpCreateParams as isize);
            return DefWindowProcW(hwnd, msg, wparam, lparam);
        }

        let state_ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut TrayWindowState;
        if let Some(state) = state_ptr.as_ref() {
            if (msg == state.taskbar_created && state.taskbar_created != 0)
                || (msg == WM_TIMER && wparam.0 == ADD_ICON_TIMER)
            {
                let tip = state
                    .shared
                    .lock()
                    .map(|g| g.tooltip.clone())
                    .unwrap_or_default();
                let nid = build_nid(hwnd, state.hicon, &tip);
                // Explorer may still be starting at sign-in, so keep trying until the icon is there.
                if Shell_NotifyIconW(NIM_ADD, &nid).as_bool() {
                    let _ = KillTimer(hwnd, ADD_ICON_TIMER);
                } else {
                    SetTimer(hwnd, ADD_ICON_TIMER, 2_000, None);
                }
                return LRESULT(0);
            }
            if msg == WM_WTSSESSION_CHANGE {
                crate::hotkey::release_all_keys(false);
                let reason = wparam.0 as u32;
                if matches!(reason, WTS_SESSION_LOCK | WTS_CONSOLE_DISCONNECT | WTS_REMOTE_DISCONNECT) {
                    let _ = state.tx.send(TrayEvent::SessionPaused);
                }
                return LRESULT(0);
            }
            if msg == WM_POWERBROADCAST && wparam.0 as u32 == PBT_APMSUSPEND {
                let _ = state.tx.send(TrayEvent::SessionPaused);
            }
            if msg == WM_UPDATE_TOOLTIP {
                let tip = state
                    .shared
                    .lock()
                    .map(|g| g.tooltip.clone())
                    .unwrap_or_default();
                let mut nid = NOTIFYICONDATAW {
                    cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
                    hWnd: hwnd,
                    uID: TRAY_ICON_ID,
                    uFlags: NIF_TIP,
                    ..Default::default()
                };
                fill_tip(&mut nid.szTip, &tip);
                let _ = Shell_NotifyIconW(NIM_MODIFY, &nid);
                return LRESULT(0);
            }
            if msg == WM_TRAY_ICON {
                let ev = (lparam.0 as u32) & 0xFFFF;
                if ev == WM_LBUTTONUP {
                    capture_tray_target();
                    // Claim foreground right after snapshotting the target app so Windows grants
                    // activation permission when opening the popover from the overflow flyout.
                    let _ = SetForegroundWindow(hwnd);
                    let ident = NOTIFYICONIDENTIFIER {
                        cbSize: std::mem::size_of::<NOTIFYICONIDENTIFIER>() as u32,
                        hWnd: hwnd,
                        uID: TRAY_ICON_ID,
                        guidItem: GUID::zeroed(),
                    };
                    let (anchor_x, anchor_y) = match Shell_NotifyIconGetRect(&ident) {
                        Ok(rc) => ((rc.left + rc.right) / 2, rc.top),
                        Err(_) => {
                            let mut pt = POINT::default();
                            let _ = GetCursorPos(&mut pt);
                            (pt.x, pt.y)
                        }
                    };
                    let _ = state.tx.send(TrayEvent::TogglePopover { anchor_x, anchor_y });
                    return LRESULT(0);
                }
                if ev == WM_RBUTTONUP || ev == WM_CONTEXTMENU {
                    show_context_menu(hwnd, state);
                    return LRESULT(0);
                }
            }
        }

        if msg == WM_CLOSE {
            if let Some(state) = state_ptr.as_ref() {
                let nid = NOTIFYICONDATAW {
                    cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
                    hWnd: hwnd,
                    uID: TRAY_ICON_ID,
                    ..Default::default()
                };
                let _ = Shell_NotifyIconW(NIM_DELETE, &nid);
                let _ = state;
            }
            let _ = WTSUnRegisterSessionNotification(hwnd);
            let _ = DestroyWindow(hwnd);
            return LRESULT(0);
        }
        if msg == WM_DESTROY {
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
            PostQuitMessage(0);
            return LRESULT(0);
        }
        DefWindowProcW(hwnd, msg, wparam, lparam)
    }

    unsafe fn show_context_menu(hwnd: HWND, state: &TrayWindowState) {
        let (open, dictate, launcher, quit) = match state.shared.lock() {
            Ok(g) => (
                g.labels.open.clone(),
                g.labels.dictate.clone(),
                g.labels.launcher.clone(),
                g.labels.quit.clone(),
            ),
            Err(_) => return,
        };
        let Ok(menu) = CreatePopupMenu() else {
            return;
        };
        let open_w = to_wide(&open);
        let dictate_w = to_wide(&dictate);
        let launcher_w = to_wide(&launcher);
        let quit_w = to_wide(&quit);
        let _ = AppendMenuW(menu, MF_STRING, CMD_OPEN, PCWSTR(open_w.as_ptr()));
        let _ = AppendMenuW(menu, MF_STRING, CMD_DICTATE, PCWSTR(dictate_w.as_ptr()));
        let _ = AppendMenuW(menu, MF_STRING, CMD_LAUNCHER, PCWSTR(launcher_w.as_ptr()));
        let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
        let _ = AppendMenuW(menu, MF_STRING, CMD_QUIT, PCWSTR(quit_w.as_ptr()));

        capture_tray_target();
        let _ = SetForegroundWindow(hwnd);
        let mut pt = POINT::default();
        let _ = GetCursorPos(&mut pt);
        let selected = TrackPopupMenu(
            menu,
            TPM_RIGHTBUTTON | TPM_RETURNCMD | TPM_NONOTIFY,
            pt.x,
            pt.y,
            0,
            hwnd,
            None,
        )
        .0 as usize;
        let _ = PostMessageW(hwnd, WM_NULL, WPARAM(0), LPARAM(0));
        let _ = DestroyMenu(menu);

        let event = match selected {
            CMD_OPEN => Some(TrayEvent::OpenMainWindow),
            CMD_DICTATE => Some(TrayEvent::ToggleDictation),
            CMD_LAUNCHER => Some(TrayEvent::ToggleLauncher),
            CMD_QUIT => Some(TrayEvent::Quit),
            _ => None,
        };
        if event != Some(TrayEvent::ToggleDictation) {
            // Dismissed, or an entry that does not dictate: never keep a stale target around.
            clear_tray_captured_window();
        }
        if let Some(ev) = event {
            let _ = state.tx.send(ev);
        }
    }

    struct Inner {
        hwnd: usize,
        ui_thread: Option<JoinHandle<()>>,
        dispatch_thread: Option<JoinHandle<()>>,
    }

    pub(super) struct PlatformTray {
        shared: Arc<Mutex<TrayShared>>,
        inner: Mutex<Option<Inner>>,
    }

    impl PlatformTray {
        pub(super) fn start(
            icon_png_bytes: &[u8],
            tooltip: &str,
            on_event: impl Fn(TrayEvent) + Send + Sync + 'static,
        ) -> Result<Self, String> {
            let shared = Arc::new(Mutex::new(TrayShared {
                tooltip: tooltip.to_string(),
                labels: MenuLabels {
                    open: ui_text("打开主界面"),
                    dictate: ui_text("开始 / 结束听写"),
                    launcher: ui_text("快捷入口"),
                    quit: ui_text("退出"),
                },
            }));
            let (ev_tx, ev_rx) = mpsc::channel::<TrayEvent>();
            let dispatch_thread = std::thread::Builder::new()
                .name("qingyu-tray-dispatch".to_string())
                .spawn(move || {
                    while let Ok(ev) = ev_rx.recv() {
                        on_event(ev);
                    }
                })
                .map_err(|e| qingyu_core::ui_text_fmt("无法启动托盘事件分发线程：{0}", &[&e.to_string()]))?;

            let png_owned = icon_png_bytes.to_vec();
            let shared_bg = Arc::clone(&shared);
            let (ready_tx, ready_rx) = mpsc::sync_channel::<Result<usize, String>>(1);

            let ui_thread = std::thread::Builder::new()
                .name("qingyu-tray-ui".to_string())
                .spawn(move || {
                    unsafe {
                        let hmod = GetModuleHandleW(None)
                            .map(|m| HINSTANCE(m.0))
                            .unwrap_or_default();
                        let class_name = w!("QingYuSystemTrayWindow");
                        let wc = WNDCLASSW {
                            lpfnWndProc: Some(tray_wnd_proc),
                            hInstance: hmod,
                            lpszClassName: class_name,
                            ..Default::default()
                        };
                        if RegisterClassW(&wc) == 0 && GetLastError() != ERROR_CLASS_ALREADY_EXISTS {
                            let _ = ready_tx.send(Err(qingyu_core::ui_text("无法注册托盘窗口类")));
                            return;
                        }

                        let (hicon, owns_icon) = create_hicon_from_png(&png_owned);
                        let taskbar_created = RegisterWindowMessageW(w!("TaskbarCreated"));
                        let boxed = Box::new(TrayWindowState {
                            shared: Arc::clone(&shared_bg),
                            tx: ev_tx,
                            hicon,
                            taskbar_created,
                        });
                        let raw_state = Box::into_raw(boxed);

                        // Top-level hidden window (not HWND_MESSAGE) so TaskbarCreated broadcasts arrive.
                        let hwnd = match CreateWindowExW(
                            WS_EX_TOOLWINDOW,
                            class_name,
                            w!("QingYuTrayHost"),
                            WS_OVERLAPPED,
                            0,
                            0,
                            0,
                            0,
                            HWND::default(),
                            None,
                            hmod,
                            Some(raw_state as *const c_void),
                        ) {
                            Ok(h) => h,
                            Err(e) => {
                                drop(Box::from_raw(raw_state));
                                if owns_icon && !hicon.0.is_null() {
                                    let _ = DestroyIcon(hicon);
                                }
                                let _ = ready_tx.send(Err(qingyu_core::ui_text_fmt("无法创建托盘窗口：{0}", &[&e.to_string()])));
                                return;
                            }
                        };

                        let tip = shared_bg
                            .lock()
                            .map(|g| g.tooltip.clone())
                            .unwrap_or_default();
                        let nid = build_nid(hwnd, hicon, &tip);
                        if !Shell_NotifyIconW(NIM_ADD, &nid).as_bool() {
                            SetTimer(hwnd, ADD_ICON_TIMER, 2_000, None);
                        }
                        let _ = WTSRegisterSessionNotification(hwnd, NOTIFY_FOR_THIS_SESSION);
                        let _ = ready_tx.send(Ok(hwnd.0 as usize));

                        let fg_hook = SetWinEventHook(
                            EVENT_SYSTEM_FOREGROUND,
                            EVENT_SYSTEM_FOREGROUND,
                            None,
                            Some(foreground_event_proc),
                            0,
                            0,
                            WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS,
                        );
                        let desktop_hook = SetWinEventHook(
                            EVENT_SYSTEM_DESKTOPSWITCH,
                            EVENT_SYSTEM_DESKTOPSWITCH,
                            None,
                            Some(desktop_switch_proc),
                            0,
                            0,
                            WINEVENT_OUTOFCONTEXT,
                        );
                        let initial_fg = GetForegroundWindow();
                        if is_trackable_external_hwnd(initial_fg) {
                            LAST_EXTERNAL_HWND.store(initial_fg.0 as isize, Ordering::SeqCst);
                        }

                        let mut msg = MSG::default();
                        while windows::Win32::UI::WindowsAndMessaging::GetMessageW(
                            &mut msg,
                            HWND::default(),
                            0,
                            0,
                        )
                        .as_bool()
                        {
                            let _ = TranslateMessage(&msg);
                            DispatchMessageW(&msg);
                        }

                        for hook in [fg_hook, desktop_hook] {
                            if !hook.is_invalid() {
                                let _ = UnhookWinEvent(hook);
                            }
                        }

                        let _ = Shell_NotifyIconW(NIM_DELETE, &nid);
                        drop(Box::from_raw(raw_state));
                        if owns_icon && !hicon.0.is_null() {
                            let _ = DestroyIcon(hicon);
                        }
                    }
                })
                .map_err(|e| qingyu_core::ui_text_fmt("无法启动托盘线程：{0}", &[&e.to_string()]))?;

            match ready_rx.recv() {
                Ok(Ok(hwnd)) => Ok(Self {
                    shared,
                    inner: Mutex::new(Some(Inner {
                        hwnd,
                        ui_thread: Some(ui_thread),
                        dispatch_thread: Some(dispatch_thread),
                    })),
                }),
                Ok(Err(err)) => {
                    let _ = ui_thread.join();
                    let _ = dispatch_thread.join();
                    Err(err)
                }
                Err(_) => {
                    let _ = ui_thread.join();
                    let _ = dispatch_thread.join();
                    Err(qingyu_core::ui_text("托盘线程意外退出"))
                }
            }
        }

        pub(super) fn update_tooltip(&self, tooltip: &str) {
            if let Ok(mut g) = self.shared.lock() {
                g.tooltip = tooltip.to_string();
            }
            if let Ok(g) = self.inner.lock() {
                if let Some(inner) = g.as_ref() {
                    if inner.hwnd != 0 {
                        unsafe {
                            let _ = PostMessageW(
                                HWND(inner.hwnd as *mut c_void),
                                WM_UPDATE_TOOLTIP,
                                WPARAM(0),
                                LPARAM(0),
                            );
                        }
                    }
                }
            }
        }

        pub(super) fn update_labels(&self, open: &str, dictate: &str, launcher: &str, quit: &str) {
            if let Ok(mut g) = self.shared.lock() {
                g.labels.open = open.to_string();
                g.labels.dictate = dictate.to_string();
                g.labels.launcher = launcher.to_string();
                g.labels.quit = quit.to_string();
            }
        }

        pub(super) fn stop(&self) {
            let inner = self.inner.lock().ok().and_then(|mut g| g.take());
            if let Some(mut inner) = inner {
                if inner.hwnd != 0 {
                    unsafe {
                        let _ = PostMessageW(
                            HWND(inner.hwnd as *mut c_void),
                            WM_CLOSE,
                            WPARAM(0),
                            LPARAM(0),
                        );
                    }
                }
                if let Some(h) = inner.ui_thread.take() {
                    if h.thread().id() != std::thread::current().id() {
                        let _ = h.join();
                    }
                }
                if let Some(h) = inner.dispatch_thread.take() {
                    if h.thread().id() != std::thread::current().id() {
                        let _ = h.join();
                    }
                }
            }
        }
    }

    pub(super) struct PlatformSingleInstance {
        handle: usize,
    }

    impl PlatformSingleInstance {
        pub(super) fn acquire(name: &str) -> Option<Self> {
            let w = to_wide(name);
            let handle = unsafe { CreateMutexW(None, true, PCWSTR(w.as_ptr())) }.ok()?;
            if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
                unsafe {
                    let _ = windows::Win32::Foundation::CloseHandle(handle);
                }
                return None;
            }
            Some(Self {
                handle: handle.0 as usize,
            })
        }
    }

    impl Drop for PlatformSingleInstance {
        fn drop(&mut self) {
            if self.handle != 0 {
                let h = HANDLE(self.handle as *mut c_void);
                unsafe {
                    let _ = ReleaseMutex(h);
                    let _ = windows::Win32::Foundation::CloseHandle(h);
                }
                self.handle = 0;
            }
        }
    }
}

pub struct SystemTray {
    #[cfg(windows)]
    inner: imp::PlatformTray,
    #[cfg(not(windows))]
    _private: (),
}

impl SystemTray {
    pub fn start(
        icon_png_bytes: &[u8],
        tooltip: &str,
        on_event: impl Fn(TrayEvent) + Send + Sync + 'static,
    ) -> Result<Self, String> {
        #[cfg(windows)]
        {
            Ok(Self {
                inner: imp::PlatformTray::start(icon_png_bytes, tooltip, on_event)?,
            })
        }
        #[cfg(not(windows))]
        {
            let _ = (icon_png_bytes, tooltip, on_event);
            Ok(Self { _private: () })
        }
    }

    pub fn update_tooltip(&self, tooltip: &str) {
        #[cfg(windows)]
        self.inner.update_tooltip(tooltip);
        #[cfg(not(windows))]
        let _ = tooltip;
    }

    pub fn update_labels(&self, open: &str, dictate: &str, launcher: &str, quit: &str) {
        #[cfg(windows)]
        self.inner.update_labels(open, dictate, launcher, quit);
        #[cfg(not(windows))]
        let _ = (open, dictate, launcher, quit);
    }

    pub fn stop(&self) {
        #[cfg(windows)]
        self.inner.stop();
    }
}

impl Drop for SystemTray {
    fn drop(&mut self) {
        self.stop();
    }
}

pub fn last_external_foreground_window() -> Option<usize> {
    #[cfg(windows)]
    {
        imp::last_external_foreground_window()
    }
    #[cfg(not(windows))]
    {
        None
    }
}

/// Takes (and clears) the window that was active when the tray icon was clicked.
pub fn take_tray_captured_window() -> Option<usize> {
    #[cfg(windows)]
    {
        imp::take_tray_captured_window()
    }
    #[cfg(not(windows))]
    {
        None
    }
}

/// Forgets the tray snapshot, e.g. when the popover closes without starting dictation.
pub fn clear_tray_captured_window() {
    #[cfg(windows)]
    imp::clear_tray_captured_window();
}

pub struct SingleInstanceGuard {
    #[cfg(windows)]
    _inner: imp::PlatformSingleInstance,
    #[cfg(not(windows))]
    _private: (),
}

impl SingleInstanceGuard {
    pub fn acquire(name: &str) -> Option<Self> {
        #[cfg(windows)]
        {
            imp::PlatformSingleInstance::acquire(name).map(|_inner| Self { _inner })
        }
        #[cfg(not(windows))]
        {
            let _ = name;
            Some(Self { _private: () })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_send_sync<T: Send + Sync>() {}

    #[test]
    fn tray_and_guard_are_send_sync() {
        assert_send_sync::<SystemTray>();
        assert_send_sync::<SingleInstanceGuard>();
    }

    #[test]
    fn decode_tray_icon_rejects_empty_and_resizes_png() {
        assert!(decode_tray_icon_rgba(&[]).is_none());
        assert!(decode_tray_icon_rgba(b"not a png").is_none());
        let mut png = std::io::Cursor::new(Vec::new());
        let img = image::RgbaImage::from_pixel(16, 16, image::Rgba([0x11, 0x22, 0x33, 0xFF]));
        img.write_to(&mut png, image::ImageFormat::Png).unwrap();
        let (w, h, raw) = decode_tray_icon_rgba(png.get_ref()).unwrap();
        assert_eq!((w, h), (32, 32));
        assert_eq!(raw.len(), 32 * 32 * 4);
    }

    #[cfg(not(windows))]
    #[test]
    fn non_windows_tray_and_guard_noop() {
        let guard = SingleInstanceGuard::acquire("Local\\QingYuTestMutex");
        assert!(guard.is_some());
        let tray = SystemTray::start(&[], "QingYu", |_| {}).unwrap();
        tray.update_tooltip("Updated");
        tray.update_labels("Open", "Dictate", "Launcher", "Quit");
        tray.stop();
    }
}
