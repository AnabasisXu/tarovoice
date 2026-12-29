//! Keys in the desktop's own keyring (GNOME Keyring, KWallet, KeePassXC) through `secret-tool`.
use std::collections::HashMap;
use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::Mutex;

use qingyu_core::{ASRProviderKind, SecretStore};

use crate::secrets::{llm_target_name, target_name};

pub struct SecretToolStore {
    program: PathBuf,
    /// Asking starts a program every time, and one dictation asks more than once.
    known: Mutex<HashMap<String, Option<String>>>,
}

impl SecretToolStore {
    pub fn new(program: PathBuf) -> Self {
        Self { program, known: Mutex::new(HashMap::new()) }
    }

    fn command(&self, verb: &str, account: &str) -> Command {
        let mut command = Command::new(&self.program);
        command.arg(verb);
        if verb == "store" {
            command.arg("--label=清语 QingYu");
        }
        command.args(["service", "QingYuIME", "account", account]);
        command
    }

    fn read(&self, account: &str) -> Option<String> {
        if let Some(known) = self.known.lock().ok()?.get(account) {
            return known.clone();
        }
        let output = self.command("lookup", account).stdin(Stdio::null()).stderr(Stdio::null()).output().ok()?;
        let value = output
            .status
            .success()
            .then(|| String::from_utf8(output.stdout).ok())
            .flatten()
            .map(|v| v.trim().to_owned())
            .filter(|v| !v.is_empty());
        self.known.lock().ok()?.insert(account.to_owned(), value.clone());
        value
    }

    fn write(&self, account: &str, value: &str) -> Result<(), String> {
        let value = value.trim();
        if value.is_empty() {
            return self.clear(account);
        }
        let failed = |why: &str| format!("系统密钥环没有保存成功：{why}");
        // The key goes through standard input, where other programs cannot see it.
        let mut child = self
            .command("store", account)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| failed(&e.to_string()))?;
        if let Some(mut input) = child.stdin.take() {
            let _ = input.write_all(value.as_bytes());
        }
        let output = child.wait_with_output().map_err(|e| failed(&e.to_string()))?;
        if !output.status.success() {
            let said = String::from_utf8_lossy(&output.stderr);
            return Err(failed(said.lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or("secret-tool 没有说明原因")));
        }
        self.remember(account, Some(value.to_owned()));
        Ok(())
    }

    /// `secret-tool clear` also fails when there was nothing to remove, so the keyring is asked again.
    fn clear(&self, account: &str) -> Result<(), String> {
        let _ = self.command("clear", account).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status();
        if let Ok(mut known) = self.known.lock() {
            known.remove(account);
        }
        match self.read(account) {
            None => Ok(()),
            Some(_) => Err("系统密钥环没有删掉这个密钥".to_owned()),
        }
    }

    fn remember(&self, account: &str, value: Option<String>) {
        if let Ok(mut known) = self.known.lock() {
            known.insert(account.to_owned(), value);
        }
    }
}

impl SecretStore for SecretToolStore {
    fn get(&self, provider: ASRProviderKind, secondary: bool) -> Option<String> {
        self.read(&target_name(provider, secondary))
    }

    fn set(&self, provider: ASRProviderKind, secondary: bool, value: &str) -> Result<(), String> {
        self.write(&target_name(provider, secondary), value)
    }

    fn delete(&self, provider: ASRProviderKind, secondary: bool) -> Result<(), String> {
        self.clear(&target_name(provider, secondary))
    }

    fn get_llm(&self, preset_id: &str) -> Option<String> {
        self.read(&llm_target_name(preset_id))
    }

    fn set_llm(&self, preset_id: &str, value: &str) -> Result<(), String> {
        self.write(&llm_target_name(preset_id), value)
    }

    fn delete_llm(&self, preset_id: &str) -> Result<(), String> {
        self.clear(&llm_target_name(preset_id))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Stands in for `secret-tool`: one file per account in the folder of the script.
    #[test]
    fn keys_go_through_standard_input_and_come_back() {
        use std::os::unix::fs::PermissionsExt;
        let dir = std::env::temp_dir().join(format!("qingyu-secrets-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let program = dir.join("secret-tool");
        std::fs::write(
            &program,
            r#"#!/bin/sh
cd "$(dirname "$0")"; echo "$@" >> asked
verb=$1; for account; do :; done; file="key-$(printf %s "$account" | tr '|:/' '___')"
case $verb in
  store) [ -e locked ] && { echo 'Cannot autolaunch D-Bus' >&2; exit 1; }; cat > "$file" ;;
  lookup) cat "$file" 2>/dev/null ;;
  clear) rm "$file" ;;
esac
"#,
        )
        .unwrap();
        std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();

        let store = SecretToolStore::new(program.clone());
        assert!(!store.has(ASRProviderKind::Groq, false));
        store.set(ASRProviderKind::Groq, false, " spoken \n").unwrap();
        store.set_llm("custom|http://127.0.0.1:3425/v1", "relay").unwrap();
        let later = SecretToolStore::new(program.clone());
        assert_eq!(later.get(ASRProviderKind::Groq, false).as_deref(), Some("spoken"));
        assert_eq!(later.get_llm("custom|http://127.0.0.1:3425/v1").as_deref(), Some("relay"));
        assert_eq!(later.get_llm("custom"), None);
        let asked = std::fs::read_to_string(dir.join("asked")).unwrap();
        assert!(!asked.contains("spoken") && !asked.contains("relay"), "{asked}");
        let lookups = asked.lines().count();
        assert!(later.has(ASRProviderKind::Groq, false));
        assert_eq!(std::fs::read_to_string(dir.join("asked")).unwrap().lines().count(), lookups, "asked only once");

        later.delete(ASRProviderKind::Groq, false).unwrap();
        later.delete(ASRProviderKind::Groq, false).unwrap();
        assert!(!later.has(ASRProviderKind::Groq, false));
        std::fs::write(dir.join("locked"), "").unwrap();
        assert!(later.set(ASRProviderKind::Groq, false, "x").unwrap_err().contains("Cannot autolaunch D-Bus"));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
