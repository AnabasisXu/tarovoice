use std::fmt;
use std::sync::Arc;

use qingyu_core::{ASRProviderKind, SecretStore};

/// Persistent secret store backed by Windows Credential Manager on Windows,
/// and an in-memory store on non-Windows hosts (never touches macOS Keychain).
#[derive(Default)]
pub struct WindowsCredentialStore {
    #[cfg(not(windows))]
    inner: qingyu_core::InMemorySecretStore,
    #[cfg(windows)]
    _private: (),
}

impl fmt::Debug for WindowsCredentialStore {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("WindowsCredentialStore")
            .field("persistent", &is_persistent_store_available())
            .finish()
    }
}

impl WindowsCredentialStore {
    pub fn new() -> Self {
        Self::default()
    }
}

#[allow(dead_code)]
fn target_name(provider: ASRProviderKind, secondary: bool) -> String {
    format!(
        "QingYuIME:{}:{}",
        provider.as_str(),
        if secondary { "secondary" } else { "primary" }
    )
}

#[cfg(windows)]
mod imp {
    use std::ffi::c_void;

    use qingyu_core::{ui_text, ui_text_fmt, ASRProviderKind};
    use windows::core::{PCWSTR, PWSTR};
    use windows::Win32::Foundation::ERROR_NOT_FOUND;
    use windows::Win32::Security::Credentials::{
        CredDeleteW, CredFree, CredReadW, CredWriteW, CREDENTIALW, CRED_PERSIST_LOCAL_MACHINE,
        CRED_TYPE_GENERIC,
    };

    use super::target_name;
    use crate::win_util::to_wide;

    const MAX_CREDENTIAL_BLOB_BYTES: usize = 2560;

    fn zeroize(buf: &mut [u8]) {
        for byte in buf.iter_mut() {
            unsafe {
                std::ptr::write_volatile(byte, 0);
            }
        }
        std::sync::atomic::compiler_fence(std::sync::atomic::Ordering::SeqCst);
    }

    struct CredGuard(*mut CREDENTIALW);

    impl Drop for CredGuard {
        fn drop(&mut self) {
            if !self.0.is_null() {
                unsafe {
                    CredFree(self.0 as *const c_void);
                }
            }
        }
    }

    pub(super) fn get(provider: ASRProviderKind, secondary: bool) -> Option<String> {
        let target_w = to_wide(&target_name(provider, secondary));
        let mut ptr: *mut CREDENTIALW = std::ptr::null_mut();
        unsafe { CredReadW(PCWSTR(target_w.as_ptr()), CRED_TYPE_GENERIC, 0, &mut ptr) }.ok()?;
        let _guard = CredGuard(ptr);
        if ptr.is_null() {
            return None;
        }
        let cred = unsafe { &*ptr };
        if cred.CredentialBlob.is_null() || cred.CredentialBlobSize == 0 {
            return None;
        }
        let bytes = unsafe {
            std::slice::from_raw_parts(cred.CredentialBlob, cred.CredentialBlobSize as usize)
        };
        let text = std::str::from_utf8(bytes).ok()?.trim();
        if text.is_empty() {
            None
        } else {
            Some(text.to_string())
        }
    }

    pub(super) fn has(provider: ASRProviderKind, secondary: bool) -> bool {
        let target_w = to_wide(&target_name(provider, secondary));
        let mut ptr: *mut CREDENTIALW = std::ptr::null_mut();
        if unsafe { CredReadW(PCWSTR(target_w.as_ptr()), CRED_TYPE_GENERIC, 0, &mut ptr) }.is_err()
        {
            return false;
        }
        let _guard = CredGuard(ptr);
        if ptr.is_null() {
            return false;
        }
        let cred = unsafe { &*ptr };
        if cred.CredentialBlob.is_null() || cred.CredentialBlobSize == 0 {
            return false;
        }
        let bytes = unsafe {
            std::slice::from_raw_parts(cred.CredentialBlob, cred.CredentialBlobSize as usize)
        };
        bytes.iter().any(|b| !b.is_ascii_whitespace())
    }

    pub(super) fn set(provider: ASRProviderKind, secondary: bool, value: &str) -> Result<(), String> {
        let trimmed = value.trim();
        if trimmed.is_empty() {
            return delete(provider, secondary);
        }
        let mut blob = trimmed.as_bytes().to_vec();
        if blob.len() > MAX_CREDENTIAL_BLOB_BYTES {
            zeroize(&mut blob);
            return Err(ui_text("密钥长度超出 Windows 凭据管理器限制（最多 2560 字节）"));
        }
        let mut target_w = to_wide(&target_name(provider, secondary));
        let mut user_w = to_wide("QingYuIME");
        let cred = CREDENTIALW {
            Type: CRED_TYPE_GENERIC,
            TargetName: PWSTR(target_w.as_mut_ptr()),
            UserName: PWSTR(user_w.as_mut_ptr()),
            CredentialBlobSize: blob.len() as u32,
            CredentialBlob: blob.as_mut_ptr(),
            Persist: CRED_PERSIST_LOCAL_MACHINE,
            ..Default::default()
        };
        let res = unsafe { CredWriteW(&cred, 0) };
        zeroize(&mut blob);
        res.map_err(|e| {
            let code = format!("0x{:08X}", e.code().0 as u32);
            ui_text_fmt("Windows 凭据管理器保存失败（{0}）", &[&code])
        })
    }

    pub(super) fn delete(provider: ASRProviderKind, secondary: bool) -> Result<(), String> {
        let target_w = to_wide(&target_name(provider, secondary));
        match unsafe { CredDeleteW(PCWSTR(target_w.as_ptr()), CRED_TYPE_GENERIC, 0) } {
            Ok(()) => Ok(()),
            Err(e) if e.code() == ERROR_NOT_FOUND.into() => Ok(()),
            Err(e) => {
                let code = format!("0x{:08X}", e.code().0 as u32);
                Err(ui_text_fmt("Windows 凭据管理器删除失败（{0}）", &[&code]))
            }
        }
    }
}

impl SecretStore for WindowsCredentialStore {
    fn get(&self, provider: ASRProviderKind, secondary: bool) -> Option<String> {
        #[cfg(windows)]
        {
            imp::get(provider, secondary)
        }
        #[cfg(not(windows))]
        {
            self.inner.get(provider, secondary)
        }
    }

    fn set(&self, provider: ASRProviderKind, secondary: bool, value: &str) -> Result<(), String> {
        #[cfg(windows)]
        {
            imp::set(provider, secondary, value)
        }
        #[cfg(not(windows))]
        {
            self.inner.set(provider, secondary, value)
        }
    }

    fn delete(&self, provider: ASRProviderKind, secondary: bool) -> Result<(), String> {
        #[cfg(windows)]
        {
            imp::delete(provider, secondary)
        }
        #[cfg(not(windows))]
        {
            self.inner.delete(provider, secondary)
        }
    }

    fn has(&self, provider: ASRProviderKind, secondary: bool) -> bool {
        #[cfg(windows)]
        {
            imp::has(provider, secondary)
        }
        #[cfg(not(windows))]
        {
            self.inner.has(provider, secondary)
        }
    }
}

pub fn default_secret_store() -> Arc<dyn SecretStore> {
    Arc::new(WindowsCredentialStore::new())
}

pub fn is_persistent_store_available() -> bool {
    cfg!(windows)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn target_name_format_matches_contract() {
        assert_eq!(
            target_name(ASRProviderKind::AliyunQwen, false),
            "QingYuIME:aliyunQwen:primary"
        );
        assert_eq!(
            target_name(ASRProviderKind::VolcengineDoubao, true),
            "QingYuIME:volcengineDoubao:secondary"
        );
    }

    #[cfg(not(windows))]
    #[test]
    fn non_windows_store_is_in_memory_and_never_persistent() {
        assert!(!is_persistent_store_available());
        let store = default_secret_store();
        assert!(!store.has(ASRProviderKind::OpenAI, false));
        store
            .set(ASRProviderKind::OpenAI, false, "  test-token  ")
            .unwrap();
        assert!(store.has(ASRProviderKind::OpenAI, false));
        assert_eq!(
            store.get(ASRProviderKind::OpenAI, false).as_deref(),
            Some("test-token")
        );
        assert!(!store.has(ASRProviderKind::OpenAI, true));
        // Blank value clears the entry.
        store.set(ASRProviderKind::OpenAI, false, "   ").unwrap();
        assert!(!store.has(ASRProviderKind::OpenAI, false));
        store.delete(ASRProviderKind::OpenAI, false).unwrap();
    }
}
