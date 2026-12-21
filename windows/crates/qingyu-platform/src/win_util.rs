use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;

use windows::core::{PCWSTR, PWSTR};
use windows::Win32::Foundation::{
    CloseHandle, ERROR_ACCESS_DENIED, ERROR_FILE_NOT_FOUND, ERROR_MORE_DATA, ERROR_SUCCESS, HANDLE,
    STILL_ACTIVE,
};
use windows::Win32::Security::{GetTokenInformation, TokenElevation, TOKEN_ELEVATION, TOKEN_QUERY};
use windows::Win32::System::Registry::{
    RegCloseKey, RegCreateKeyExW, RegDeleteValueW, RegOpenKeyExW, RegQueryValueExW, RegSetValueExW,
    HKEY, HKEY_CURRENT_USER, KEY_READ, KEY_SET_VALUE, REG_DWORD, REG_OPTION_NON_VOLATILE, REG_SZ,
    REG_VALUE_TYPE,
};
use windows::Win32::System::Threading::{
    GetCurrentProcess, GetExitCodeProcess, OpenProcess, OpenProcessToken,
    QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
};

pub(crate) const HKCU_RUN_SUBKEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";

pub(crate) fn to_wide(s: &str) -> Vec<u16> {
    OsStr::new(s).encode_wide().chain(std::iter::once(0)).collect()
}

pub(crate) fn from_wide_slice(buf: &[u16]) -> String {
    let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..len])
}

pub(crate) struct OwnedHandle(pub(crate) HANDLE);

impl Drop for OwnedHandle {
    fn drop(&mut self) {
        if !self.0.is_invalid() && !self.0 .0.is_null() {
            unsafe {
                let _ = CloseHandle(self.0);
            }
        }
    }
}

struct OwnedRegKey(HKEY);

impl Drop for OwnedRegKey {
    fn drop(&mut self) {
        if !self.0.is_invalid() && !self.0 .0.is_null() {
            unsafe {
                let _ = RegCloseKey(self.0);
            }
        }
    }
}

pub(crate) fn reg_read_string_hkcu(subkey: &str, value_name: &str) -> Option<String> {
    let sub_w = to_wide(subkey);
    let name_w = to_wide(value_name);
    let mut hkey = HKEY::default();
    let status = unsafe {
        RegOpenKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(sub_w.as_ptr()),
            0,
            KEY_READ,
            &mut hkey,
        )
    };
    if status != ERROR_SUCCESS {
        return None;
    }
    let _guard = OwnedRegKey(hkey);

    let mut kind = REG_VALUE_TYPE::default();
    let mut size: u32 = 0;
    let st = unsafe {
        RegQueryValueExW(
            hkey,
            PCWSTR(name_w.as_ptr()),
            None,
            Some(&mut kind),
            None,
            Some(&mut size),
        )
    };
    if st != ERROR_SUCCESS && st != ERROR_MORE_DATA {
        return None;
    }
    if kind != REG_SZ && kind != windows::Win32::System::Registry::REG_EXPAND_SZ {
        return None;
    }
    let mut buf = vec![0u16; (size as usize).div_ceil(2).max(1)];
    let mut byte_len = (buf.len() * 2) as u32;
    let st = unsafe {
        RegQueryValueExW(
            hkey,
            PCWSTR(name_w.as_ptr()),
            None,
            Some(&mut kind),
            Some(buf.as_mut_ptr() as *mut u8),
            Some(&mut byte_len),
        )
    };
    if st != ERROR_SUCCESS {
        return None;
    }
    let units = (byte_len as usize) / 2;
    Some(from_wide_slice(&buf[..units.min(buf.len())]))
}

pub(crate) fn reg_read_dword_hkcu(subkey: &str, value_name: &str) -> Option<u32> {
    let sub_w = to_wide(subkey);
    let name_w = to_wide(value_name);
    let mut hkey = HKEY::default();
    let status = unsafe {
        RegOpenKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(sub_w.as_ptr()),
            0,
            KEY_READ,
            &mut hkey,
        )
    };
    if status != ERROR_SUCCESS {
        return None;
    }
    let _guard = OwnedRegKey(hkey);

    let mut kind = REG_VALUE_TYPE::default();
    let mut value: u32 = 0;
    let mut size = std::mem::size_of::<u32>() as u32;
    let st = unsafe {
        RegQueryValueExW(
            hkey,
            PCWSTR(name_w.as_ptr()),
            None,
            Some(&mut kind),
            Some(&mut value as *mut u32 as *mut u8),
            Some(&mut size),
        )
    };
    if st == ERROR_SUCCESS && kind == REG_DWORD {
        Some(value)
    } else {
        None
    }
}

pub(crate) fn reg_write_string_hkcu(
    subkey: &str,
    value_name: &str,
    value: &str,
) -> Result<(), String> {
    let sub_w = to_wide(subkey);
    let name_w = to_wide(value_name);
    let val_w = to_wide(value);
    let mut hkey = HKEY::default();
    let status = unsafe {
        RegCreateKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(sub_w.as_ptr()),
            0,
            None,
            REG_OPTION_NON_VOLATILE,
            KEY_SET_VALUE,
            None,
            &mut hkey,
            None,
        )
    };
    if status != ERROR_SUCCESS {
        return Err(qingyu_core::ui_text_fmt("无法打开注册表项（错误码 {0}）", &[&status.0.to_string()]));
    }
    let _guard = OwnedRegKey(hkey);

    let bytes = unsafe {
        std::slice::from_raw_parts(val_w.as_ptr() as *const u8, val_w.len() * std::mem::size_of::<u16>())
    };
    let st = unsafe { RegSetValueExW(hkey, PCWSTR(name_w.as_ptr()), 0, REG_SZ, Some(bytes)) };
    if st == ERROR_SUCCESS {
        Ok(())
    } else {
        Err(qingyu_core::ui_text_fmt("写入注册表失败（错误码 {0}）", &[&st.0.to_string()]))
    }
}

pub(crate) fn reg_delete_value_hkcu(subkey: &str, value_name: &str) -> Result<(), String> {
    let sub_w = to_wide(subkey);
    let name_w = to_wide(value_name);
    let mut hkey = HKEY::default();
    let status = unsafe {
        RegOpenKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(sub_w.as_ptr()),
            0,
            KEY_SET_VALUE,
            &mut hkey,
        )
    };
    if status == ERROR_FILE_NOT_FOUND {
        return Ok(());
    }
    if status != ERROR_SUCCESS {
        return Err(qingyu_core::ui_text_fmt("无法打开注册表项（错误码 {0}）", &[&status.0.to_string()]));
    }
    let _guard = OwnedRegKey(hkey);

    let st = unsafe { RegDeleteValueW(hkey, PCWSTR(name_w.as_ptr())) };
    if st == ERROR_SUCCESS || st == ERROR_FILE_NOT_FOUND {
        Ok(())
    } else {
        Err(qingyu_core::ui_text_fmt("删除注册表项失败（错误码 {0}）", &[&st.0.to_string()]))
    }
}

pub(crate) fn query_process_exe_basename(handle: HANDLE) -> Option<String> {
    let mut buf = vec![0u16; 1024];
    loop {
        let mut len = buf.len() as u32;
        let res = unsafe {
            QueryFullProcessImageNameW(handle, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut len)
        };
        match res {
            Ok(()) => {
                let full = String::from_utf16_lossy(&buf[..len as usize]);
                let base = full.rsplit(['\\', '/']).next().unwrap_or(&full);
                return Some(base.to_ascii_lowercase());
            }
            Err(e)
                if e.code() == windows::Win32::Foundation::ERROR_INSUFFICIENT_BUFFER.into()
                    && buf.len() < 32768 =>
            {
                buf.resize(buf.len() * 2, 0);
            }
            Err(_) => return None,
        }
    }
}

pub(crate) fn open_process_query_limited(pid: u32) -> Result<OwnedHandle, bool> {
    match unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) } {
        Ok(h) => Ok(OwnedHandle(h)),
        Err(e) => Err(e.code() == ERROR_ACCESS_DENIED.into()),
    }
}

/// Returns whether the process referenced by `handle` runs with an elevated token.
/// Unlike checking `OpenProcess` failure alone, this accurately detects same-user elevated
/// processes where `PROCESS_QUERY_LIMITED_INFORMATION` still succeeds under Windows UIPI.
/// Returns `Err(true)` on `ERROR_ACCESS_DENIED` (e.g. Win11 Administrator protection where
/// the elevated process runs under a separate managed account).
pub(crate) fn is_process_elevated(handle: HANDLE) -> Result<bool, bool> {
    let mut token = HANDLE::default();
    if let Err(e) = unsafe { OpenProcessToken(handle, TOKEN_QUERY, &mut token) } {
        return Err(e.code() == ERROR_ACCESS_DENIED.into());
    }
    let _token_guard = OwnedHandle(token);
    let mut elev = TOKEN_ELEVATION::default();
    let mut out_len = 0u32;
    if let Err(e) = unsafe {
        GetTokenInformation(
            token,
            TokenElevation,
            Some(&mut elev as *mut TOKEN_ELEVATION as *mut std::ffi::c_void),
            std::mem::size_of::<TOKEN_ELEVATION>() as u32,
            &mut out_len,
        )
    } {
        return Err(e.code() == ERROR_ACCESS_DENIED.into());
    }
    Ok(elev.TokenIsElevated != 0)
}

pub(crate) fn is_current_process_elevated() -> bool {
    static SELF_ELEVATED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *SELF_ELEVATED.get_or_init(|| {
        let current = unsafe { GetCurrentProcess() };
        is_process_elevated(current).unwrap_or(false)
    })
}

pub(crate) fn is_pid_alive(pid: u32) -> bool {
    if pid == 0 {
        return false;
    }
    let Ok(handle) = open_process_query_limited(pid) else {
        return false;
    };
    let mut code: u32 = 0;
    unsafe { GetExitCodeProcess(handle.0, &mut code) }.is_ok() && code == STILL_ACTIVE.0 as u32
}

/// FILETIME units, comparable with a file's last write time.
pub(crate) fn process_creation_time(process: HANDLE) -> Option<u64> {
    use windows::Win32::Foundation::FILETIME;
    let mut times = [FILETIME::default(); 4];
    let [created, exited, kernel, user] = &mut times;
    unsafe { windows::Win32::System::Threading::GetProcessTimes(process, created, exited, kernel, user) }.ok()?;
    Some((u64::from(created.dwHighDateTime) << 32) | u64::from(created.dwLowDateTime))
}

pub(crate) fn process_exe_basename_if_alive(pid: u32) -> Option<String> {
    if pid == 0 {
        return None;
    }
    let handle = open_process_query_limited(pid).ok()?;
    let mut code: u32 = 0;
    if unsafe { GetExitCodeProcess(handle.0, &mut code) }.is_err() || code != STILL_ACTIVE.0 as u32
    {
        return None;
    }
    query_process_exe_basename(handle.0)
}
