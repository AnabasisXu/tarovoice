//! A click-through preview, never an input event or an editable window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Anchor {
    Hidden,
    Fallback,
    Caret {
        x: i32,
        y: i32,
        height: i32,
        left: i32,
        right: i32,
    },
}

#[cfg(windows)]
mod native {
    use super::Anchor;
    use windows::core::{w, PCWSTR};
    use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, RECT, SIZE, WPARAM};
    use windows::Win32::Graphics::Gdi::{
        CreateFontW, DeleteObject, GetDC, GetMonitorInfoW, GetTextExtentPoint32W, MonitorFromPoint,
        ReleaseDC, SelectObject, HFONT, MONITORINFO, MONITOR_DEFAULTTONULL,
    };
    use windows::Win32::UI::WindowsAndMessaging::*;

    impl Anchor {
        pub(crate) fn at(x: i32, top: i32, height: i32, field: RECT) -> Self {
            if !(1..=300).contains(&height) {
                return Self::Fallback;
            }
            let y = top.saturating_add(height / 2);
            if y < field.top || y >= field.bottom {
                return Self::Fallback;
            }
            let mut info = MONITORINFO {
                cbSize: std::mem::size_of::<MONITORINFO>() as u32,
                ..Default::default()
            };
            unsafe {
                let mon = MonitorFromPoint(
                    windows::Win32::Foundation::POINT { x, y },
                    MONITOR_DEFAULTTONULL,
                );
                if !GetMonitorInfoW(mon, &mut info).as_bool() {
                    return Self::Fallback;
                }
            }
            let left = field.left.max(info.rcWork.left);
            let right = field.right.min(info.rcWork.right);
            if x < left
                || x > right
                || right.saturating_sub(left) < 48
                || !(info.rcWork.top..info.rcWork.bottom).contains(&y)
            {
                return Self::Fallback;
            }
            Self::Caret {
                x,
                y,
                height,
                left,
                right,
            }
        }
    }

    // Created, updated and dropped on the window event thread.
    pub struct Overlay {
        hwnd: HWND,
        font: HFONT,
        size: i32,
        last: Option<(Anchor, String)>,
    }

    impl Overlay {
        pub fn new() -> Option<Self> {
            unsafe {
                // Native STATIC control: SS_CENTER | SS_CENTERIMAGE | SS_NOPREFIX.
                let style = WS_POPUP | WINDOW_STYLE(0x0001 | 0x0200 | 0x0080);
                // A background process may get success from SetWindowPos(HWND_TOPMOST)
                // but still be below the foreground editor. Create in the topmost band.
                let hwnd = CreateWindowExW(
                    WS_EX_TOPMOST
                        | WS_EX_TOOLWINDOW
                        | WS_EX_NOACTIVATE
                        | WS_EX_TRANSPARENT
                        | WS_EX_LAYERED,
                    w!("STATIC"),
                    w!(""),
                    style,
                    0,
                    0,
                    0,
                    0,
                    None,
                    None,
                    None,
                    None,
                )
                .ok()?;
                let overlay = Self {
                    hwnd,
                    font: HFONT::default(),
                    size: 0,
                    last: None,
                };
                SetLayeredWindowAttributes(hwnd, COLORREF(0), 228, LWA_ALPHA).ok()?;
                Some(overlay)
            }
        }

        pub fn show(&mut self, anchor: Anchor, text: &str) -> bool {
            let Anchor::Caret {
                x,
                y,
                height,
                left,
                right,
            } = anchor
            else {
                self.last = None;
                unsafe {
                    let _ = ShowWindow(self.hwnd, SW_HIDE);
                }
                return false;
            };
            if self
                .last
                .as_ref()
                .is_some_and(|(a, t)| *a == anchor && t == text)
            {
                return true;
            }
            let size = (height * 4 / 5).clamp(14, 40);
            unsafe {
                if self.size != size {
                    let font =
                        CreateFontW(-size, 0, 0, 0, 400, 0, 0, 0, 1, 0, 0, 5, 0, w!("Segoe UI"));
                    if font.0.is_null() {
                        return false;
                    }
                    SendMessageW(self.hwnd, WM_SETFONT, WPARAM(font.0 as usize), LPARAM(0));
                    if !self.font.0.is_null() {
                        let _ = DeleteObject(self.font);
                    }
                    self.font = font;
                    self.size = size;
                }
                let dc = GetDC(self.hwnd);
                if dc.0.is_null() {
                    return false;
                }
                let old = SelectObject(dc, self.font);
                let mut extent = SIZE::default();
                let mut line = text.replace(['\n', '\r', '\0'], " ");
                let limit = (right - left).min(30 * size);
                let ok = loop {
                    let wide: Vec<_> = line.encode_utf16().collect();
                    if !GetTextExtentPoint32W(dc, &wide, &mut extent).as_bool() {
                        break false;
                    }
                    if extent.cx + 12 <= limit {
                        break true;
                    }
                    if line.is_empty() {
                        break false;
                    }
                    line.remove(0);
                };
                let _ = SelectObject(dc, old);
                let _ = ReleaseDC(self.hwnd, dc);
                if !ok {
                    return false;
                }
                let width = extent.cx + 12;
                let h = extent.cy + 6;
                let wide = crate::win_util::to_wide(&line);
                if SetWindowTextW(self.hwnd, PCWSTR(wide.as_ptr())).is_err()
                    || SetWindowPos(
                        self.hwnd,
                        HWND_TOPMOST,
                        x.min(right - width),
                        y - h / 2,
                        width,
                        h,
                        SWP_NOACTIVATE | SWP_SHOWWINDOW,
                    )
                    .is_err()
                {
                    return false;
                }
                self.last = Some((anchor, text.to_owned()));
                true
            }
        }
    }

    impl Drop for Overlay {
        fn drop(&mut self) {
            unsafe {
                let _ = DestroyWindow(self.hwnd);
                if !self.font.0.is_null() {
                    let _ = DeleteObject(self.font);
                }
            }
        }
    }
}

#[cfg(windows)]
pub use native::Overlay;

#[cfg(not(windows))]
pub struct Overlay;
#[cfg(not(windows))]
impl Overlay {
    pub fn new() -> Option<Self> {
        None
    }
    pub fn show(&mut self, _: Anchor, _: &str) -> bool {
        false
    }
}
