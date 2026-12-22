// The editor itself owns provisional text. No preview HWND or clipboard writes.
use super::*;
use windows::Win32::Foundation::{LPARAM, WPARAM};
use windows::Win32::UI::Controls::{EM_GETPASSWORDCHAR, EM_GETSEL, EM_REPLACESEL, EM_SETSEL};
use windows::Win32::UI::Input::KeyboardAndMouse::{KEYEVENTF_UNICODE, VK_BACK};
use windows::Win32::UI::WindowsAndMessaging::{
    GetClassNameW, GetGUIThreadInfo, SendMessageTimeoutW, GUITHREADINFO, SMTO_ABORTIFHUNG,
    WM_GETTEXT,
};

// WinForms TextBox may expose only the MSAA proxy even to CUIAutomation8.
// Keep all legacy messages bound to its actual focused child HWND.
pub(super) fn legacy_edit(elem: &IUIAutomationElement) -> Option<HWND> {
    unsafe {
        let hwnd = elem.CurrentNativeWindowHandle().ok()?;
        if hwnd.0.is_null() || elem.CurrentIsPassword().ok()?.as_bool() {
            return None;
        }
        let mut class = [0u16; 96];
        let len = GetClassNameW(hwnd, &mut class);
        let name = String::from_utf16_lossy(&class[..len.max(0) as usize]).to_ascii_lowercase();
        if name != "edit" && !name.starts_with("windowsforms10.edit.") {
            return None;
        }
        let thread = GetWindowThreadProcessId(GetForegroundWindow(), None);
        let mut info = GUITHREADINFO {
            cbSize: std::mem::size_of::<GUITHREADINFO>() as u32,
            ..Default::default()
        };
        if thread == 0
            || GetGUIThreadInfo(thread, &mut info).is_err()
            || info.hwndFocus != hwnd
            || edit_message(hwnd, EM_GETPASSWORDCHAR, 0, 0)? != 0
        {
            return None;
        }
        Some(hwnd)
    }
}

pub(super) unsafe fn edit_message(hwnd: HWND, msg: u32, w: usize, l: isize) -> Option<usize> {
    let mut result = 0;
    (SendMessageTimeoutW(
        hwnd,
        msg,
        WPARAM(w),
        LPARAM(l),
        SMTO_ABORTIFHUNG,
        120,
        Some(&mut result),
    )
    .0 != 0)
        .then_some(result)
}

pub(super) fn edit_selection(hwnd: HWND) -> Option<CaretRange> {
    let packed = unsafe { edit_message(hwnd, EM_GETSEL, 0, 0)? } as u32;
    if packed == u32::MAX {
        return None;
    }
    let location = (packed & 0xffff) as usize;
    Some(CaretRange {
        location,
        length: ((packed >> 16) as usize).checked_sub(location)?,
    })
}

pub(super) fn legacy_caret(elem: &IUIAutomationElement) -> Option<CaretRange> {
    edit_selection(legacy_edit(elem)?)
}

fn replace_legacy(
    hwnd: HWND,
    start: CaretRange,
    old: &str,
    new: &str,
    active: impl Fn() -> bool,
) -> bool {
    let len = old.encode_utf16().count();
    let end = start.location + len;
    let caret = CaretRange {
        location: end,
        length: 0,
    };
    if !active() || edit_selection(hwnd) != Some(caret) {
        return false;
    }
    unsafe {
        if len > 0 {
            // This proxy cannot read a subrange. Limit the temporary buffer to the
            // caret, compare just the draft and discard the prefix immediately.
            let mut prefix = vec![0u16; end + 1];
            let n = edit_message(hwnd, WM_GETTEXT, prefix.len(), prefix.as_mut_ptr() as isize);
            let matches = n == Some(end)
                && prefix[start.location..end]
                    .iter()
                    .copied()
                    .eq(old.encode_utf16());
            prefix.fill(0);
            if !matches {
                return false;
            }
        }
        if old == new {
            return true;
        }
        let append = new.strip_prefix(old);
        let selected = if append.is_some() {
            caret
        } else {
            if !active()
                || edit_selection(hwnd) != Some(caret)
                || edit_message(hwnd, EM_SETSEL, start.location, end as isize).is_none()
            {
                return false;
            }
            CaretRange {
                location: start.location,
                length: len,
            }
        };
        let wide = to_wide(append.unwrap_or(new));
        active()
            && edit_selection(hwnd) == Some(selected)
            && edit_message(hwnd, EM_REPLACESEL, 1, wide.as_ptr() as isize).is_some()
    }
}

pub(in crate::injector) fn replace_draft(expected: &FocusSnapshot, old: &str, new: &str) -> bool {
    let Some(start) = expected.caret.filter(|c| c.length == 0) else {
        return false;
    };
    let Some(id) = expected.element_runtime_id.as_ref() else {
        return false;
    };
    if expected.is_password
        || expected.is_elevated
        || new.chars().any(char::is_control)
        || foreground_hwnd() != expected.hwnd
    {
        return false;
    }
    let _com = ComGuard::init_sta();
    unsafe {
        let mut pid = 0;
        let thread = GetWindowThreadProcessId(GetForegroundWindow(), Some(&mut pid));
        if thread == 0 || pid != expected.target.pid as u32 {
            return false;
        }
        let Some(uia) = automation_client() else {
            return false;
        };
        let focused = || {
            if foreground_hwnd() != expected.hwnd {
                return None;
            }
            let element = uia.GetFocusedElement().ok()?;
            if element.CurrentIsPassword().ok()?.as_bool()
                || read_runtime_id(&element).as_ref() != Some(id)
            {
                return None;
            }
            Some(element)
        };
        let Some(elem) = focused() else { return false };
        let Ok(pattern) = elem.GetCurrentPatternAs::<IUIAutomationTextPattern>(UIA_TextPatternId)
        else {
            let Some(edit) = legacy_edit(&elem) else {
                return false;
            };
            return replace_legacy(edit, start, old, new, || {
                focused().and_then(|e| legacy_edit(&e)) == Some(edit)
            });
        };
        let Some(caret) = read_caret_range(&elem) else {
            return false;
        };
        if caret.length != 0 || caret.location < start.location {
            return false;
        }
        let count = caret.location - start.location;
        if count > old.encode_utf16().count() || count > i32::MAX as usize {
            return false;
        }
        let Some(range) = pattern
            .GetSelection()
            .ok()
            .and_then(|s| s.GetElement(0).ok())
        else {
            return false;
        };
        if old.is_empty() {
            if count != 0 {
                return false;
            }
        } else {
            // UIA Character units need not be UTF-16 units. Count the actual move,
            // then bound the read to the text written by this recording.
            let back = -(count as i32);
            if back == 0
                || range
                    .MoveEndpointByUnit(TextPatternRangeEndpoint_Start, TextUnit_Character, back)
                    .ok()
                    != Some(back)
                || range
                    .GetText(old.encode_utf16().count() as i32 + 1)
                    .ok()
                    .is_none_or(|s| s.as_wide().iter().copied().ne(old.encode_utf16()))
            {
                return false;
            }
        }
        if old == new {
            return true;
        }
        let append = new.strip_prefix(old);
        let input = append.unwrap_or(new);
        let mut info = GUITHREADINFO {
            cbSize: std::mem::size_of::<GUITHREADINFO>() as u32,
            ..Default::default()
        };
        if GetGUIThreadInfo(thread, &mut info).is_err() || info.hwndFocus.0.is_null() {
            return false;
        }
        let mut class = [0u16; 64];
        let len = GetClassNameW(info.hwndFocus, &mut class);
        let native = len > 0
            && String::from_utf16_lossy(&class[..len as usize]).eq_ignore_ascii_case("Edit");
        if !native
            && [VK_CONTROL, VK_LWIN, VK_RWIN, VK_LMENU, VK_RMENU]
                .iter()
                .any(|vk| GetAsyncKeyState(vk.0 as i32) < 0)
        {
            return false;
        }
        if focused().and_then(|e| read_caret_range(&e)) != Some(caret) {
            return false;
        }
        let selected = if append.is_none() {
            if range.Select().is_err() {
                return false;
            }
            CaretRange {
                location: start.location,
                length: count,
            }
        } else {
            caret
        };
        if focused().and_then(|e| read_caret_range(&e)) != Some(selected)
            || foreground_hwnd() != expected.hwnd
        {
            return false;
        }
        if native {
            let wide = to_wide(input);
            let hwnd = info.hwndFocus;
            if GetGUIThreadInfo(thread, &mut info).is_err() || info.hwndFocus != hwnd {
                return false;
            }
            return SendMessageTimeoutW(
                hwnd,
                EM_REPLACESEL,
                WPARAM(1),
                LPARAM(wide.as_ptr() as isize),
                SMTO_ABORTIFHUNG,
                120,
                None,
            )
            .0 != 0;
        }
        let mut events = Vec::new();
        if input.is_empty() {
            if selected.length == 0 {
                return false;
            }
            events.extend([key_input(VK_BACK, false), key_input(VK_BACK, true)]);
        } else {
            for unit in input.encode_utf16() {
                for up in [false, true] {
                    let mut event = key_input(VIRTUAL_KEY(0), up);
                    event.Anonymous.ki.wScan = unit;
                    event.Anonymous.ki.dwFlags |= KEYEVENTF_UNICODE;
                    events.push(event);
                }
            }
        }
        if foreground_hwnd() != expected.hwnd {
            return false;
        }
        let sent = SendInput(&events, std::mem::size_of::<INPUT>() as i32);
        // A partial write must not be repeated. The next operation re-checks
        // the range and will stop on any discrepancy.
        if sent == 0 {
            return false;
        }
        // SendInput queues events. Do not let a rapid correction see half a word.
        let end = start.location + new.encode_utf16().count();
        for _ in 0..12 {
            let Some(e) = focused() else { break };
            if read_caret_range(&e)
                == Some(CaretRange {
                    location: end,
                    length: 0,
                })
            {
                return true;
            }
            std::thread::sleep(Duration::from_millis(4));
        }
        // Treat an unconfirmed write as possibly inserted and recheck it before
        // editing again. A deletion must finish before the final paste.
        !input.is_empty()
    }
}
