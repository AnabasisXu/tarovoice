use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::sync::OnceLock;

use serde::{Deserialize, Serialize};

use crate::i18n_windows::WINDOWS_TEXT;

const EN_JSON: &str = include_str!("../../../assets/i18n/en.json");
const JA_JSON: &str = include_str!("../../../assets/i18n/ja.json");

static EN_TABLE: OnceLock<HashMap<String, String>> = OnceLock::new();
static JA_TABLE: OnceLock<HashMap<String, String>> = OnceLock::new();

static EN_WINDOWS: OnceLock<HashMap<&'static str, &'static str>> = OnceLock::new();
static JA_WINDOWS: OnceLock<HashMap<&'static str, &'static str>> = OnceLock::new();

/// What "follow system" means on this machine, 0 until the platform layer has reported it.
static SYSTEM_LANGUAGE: AtomicU8 = AtomicU8::new(0);
static CURRENT_LANGUAGE: AtomicU8 = AtomicU8::new(0);
/// The first Chinese among the system languages is Traditional.
static SYSTEM_TRADITIONAL: AtomicBool = AtomicBool::new(false);
static WINDOWS_TERMINOLOGY: AtomicBool = AtomicBool::new(true);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum InterfaceLanguage {
    #[default]
    #[serde(rename = "system")]
    System,
    #[serde(rename = "zh-Hans")]
    ZhHans,
    #[serde(rename = "en")]
    En,
    #[serde(rename = "ja")]
    Ja,
}

impl InterfaceLanguage {
    pub const ALL: [Self; 4] = [Self::System, Self::ZhHans, Self::En, Self::Ja];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::System => "system",
            Self::ZhHans => "zh-Hans",
            Self::En => "en",
            Self::Ja => "ja",
        }
    }

    pub fn from_code(code: &str) -> Self {
        match code.trim() {
            "zh-Hans" => Self::ZhHans,
            "en" => Self::En,
            "ja" => Self::Ja,
            _ => Self::System,
        }
    }

    pub fn display_name(self) -> String {
        match self {
            Self::System => ui_text("跟随系统"),
            Self::ZhHans => "简体中文".to_string(),
            Self::En => "English".to_string(),
            Self::Ja => "日本語".to_string(),
        }
    }

    pub fn resolved_with(self, preferences: &[&str]) -> Self {
        if self != Self::System {
            return self;
        }
        for lang in preferences {
            let trimmed = lang.trim();
            if trimmed.is_empty() || trimmed.eq_ignore_ascii_case("C") || trimmed.eq_ignore_ascii_case("POSIX") {
                continue;
            }
            let primary = trimmed
                .split(['-', '_', '.', '@'])
                .next()
                .unwrap_or("")
                .to_ascii_lowercase();
            match primary.as_str() {
                "zh" => return Self::ZhHans,
                "en" => return Self::En,
                "ja" => return Self::Ja,
                _ => continue,
            }
        }
        Self::ZhHans
    }

    pub fn resolved(self) -> Self {
        if self != Self::System {
            return self;
        }
        match Self::from_u8(SYSTEM_LANGUAGE.load(Ordering::Relaxed)) {
            Self::System => {}
            reported => return reported,
        }
        // Not reported (command line tool, tests): fall back to the POSIX locale variables.
        let mut prefs: Vec<String> = Vec::new();
        for key in ["LC_ALL", "LC_MESSAGES", "LANGUAGE", "LANG"] {
            if let Ok(val) = std::env::var(key) {
                if !val.trim().is_empty() {
                    if key == "LANGUAGE" {
                        prefs.extend(val.split(':').map(str::to_string));
                    } else {
                        prefs.push(val);
                    }
                }
            }
        }
        let refs: Vec<&str> = prefs.iter().map(String::as_str).collect();
        self.resolved_with(&refs)
    }

    fn to_u8(self) -> u8 {
        match self {
            Self::System => 0,
            Self::ZhHans => 1,
            Self::En => 2,
            Self::Ja => 3,
        }
    }

    fn from_u8(v: u8) -> Self {
        match v {
            1 => Self::ZhHans,
            2 => Self::En,
            3 => Self::Ja,
            _ => Self::System,
        }
    }
}

fn en_table() -> &'static HashMap<String, String> {
    EN_TABLE.get_or_init(|| serde_json::from_str(EN_JSON).expect("valid embedded en.json"))
}

fn ja_table() -> &'static HashMap<String, String> {
    JA_TABLE.get_or_init(|| serde_json::from_str(JA_JSON).expect("valid embedded ja.json"))
}

fn en_windows() -> &'static HashMap<&'static str, &'static str> {
    EN_WINDOWS.get_or_init(|| WINDOWS_TEXT.iter().map(|&(zh, en, _)| (zh, en)).collect())
}

fn ja_windows() -> &'static HashMap<&'static str, &'static str> {
    JA_WINDOWS.get_or_init(|| WINDOWS_TEXT.iter().map(|&(zh, _, ja)| (zh, ja)).collect())
}

/// Tells "follow system" which languages the user prefers, most preferred first, as BCP 47 tags.
/// Windows does not set the `LANG` family of environment variables, so the app has to ask the OS.
pub fn set_system_languages(preferences: &[String]) {
    if preferences.is_empty() {
        return;
    }
    let refs: Vec<&str> = preferences.iter().map(String::as_str).collect();
    let lang = InterfaceLanguage::System.resolved_with(&refs);
    SYSTEM_LANGUAGE.store(lang.to_u8(), Ordering::Relaxed);
    SYSTEM_TRADITIONAL.store(traditional_first(&refs), Ordering::Relaxed);
}

/// Whether the most preferred Chinese tag is Traditional: `zh-Hant-*`, or a region that writes it.
pub(crate) fn traditional_first(preferences: &[&str]) -> bool {
    preferences
        .iter()
        .map(|tag| tag.to_ascii_lowercase().replace('_', "-"))
        .find(|tag| tag.split('-').next() == Some("zh"))
        .is_some_and(|tag| {
            let has = |part: &str| tag.split('-').any(|p| p == part);
            has("hant") || !has("hans") && (has("tw") || has("hk") || has("mo"))
        })
}

/// The interface is in Simplified Chinese, and the system does not ask for Traditional.
pub fn prefers_simplified_chinese() -> bool {
    resolved_interface_language() == InterfaceLanguage::ZhHans && !SYSTEM_TRADITIONAL.load(Ordering::Relaxed)
}

pub fn translation_count(lang: InterfaceLanguage) -> usize {
    match lang {
        InterfaceLanguage::En => en_table().len(),
        InterfaceLanguage::Ja => ja_table().len(),
        InterfaceLanguage::System | InterfaceLanguage::ZhHans => 0,
    }
}

pub fn set_interface_language(lang: InterfaceLanguage) {
    CURRENT_LANGUAGE.store(lang.to_u8(), Ordering::Relaxed);
}

pub fn current_interface_language() -> InterfaceLanguage {
    InterfaceLanguage::from_u8(CURRENT_LANGUAGE.load(Ordering::Relaxed))
}

pub fn resolved_interface_language() -> InterfaceLanguage {
    current_interface_language().resolved()
}

pub fn set_windows_terminology(enabled: bool) {
    WINDOWS_TERMINOLOGY.store(enabled, Ordering::Relaxed);
}

pub fn windows_terminology_enabled() -> bool {
    WINDOWS_TERMINOLOGY.load(Ordering::Relaxed)
}

fn lookup_raw<'a>(key: &'a str, resolved: InterfaceLanguage) -> &'a str {
    let (shared, windows) = match resolved {
        InterfaceLanguage::En => (en_table(), en_windows()),
        InterfaceLanguage::Ja => (ja_table(), ja_windows()),
        InterfaceLanguage::System | InterfaceLanguage::ZhHans => return key,
    };
    shared
        .get(key)
        .map(String::as_str)
        .or_else(|| windows.get(key).copied())
        .unwrap_or(key)
}

pub fn apply_windows_terminology(text: &str, resolved: InterfaceLanguage) -> String {
    let mut out = text.to_string();
    let pairs: &[(&str, &str)] = &[
        // Shortcuts & modifier keys
        ("Control + Shift + Space", "Ctrl + Shift + Space"),
        ("Control + Shift + 空格键", "Ctrl + Shift + 空格键"),
        ("Control + Shift + スペース", "Ctrl + Shift + スペース"),
        ("Option + Space", "Alt + Space"),
        ("Option + 空格键", "Alt + 空格键"),
        ("Option + スペース", "Alt + スペース"),
        ("Right Option", "Right Alt"),
        ("右 Option", "右 Alt"),
        ("⌃⇧ Space", "Ctrl + Shift + Space"),
        ("⌃⇧ スペース", "Ctrl + Shift + スペース"),
        ("⌥ Space", "Alt + Space"),
        ("⌥ スペース", "Alt + スペース"),
        ("⌘", "Ctrl+"),
        // Credential storage
        ("本机 macOS 钥匙串", "本机凭据管理器"),
        ("macOS 钥匙串", "凭据管理器"),
        ("macOS Keychain", "Credential Manager"),
        ("macOS キーチェーン", "資格情報マネージャー"),
        ("钥匙串", "凭据管理器"),
        ("Keychain", "Credential Manager"),
        ("キーチェーン", "資格情報マネージャー"),
        // System settings & shell terms
        ("辅助功能", "自动输入"),
        ("アクセシビリティ", "自動入力"),
        ("Accessibility", "Auto-insert"),
        ("登录项与扩展", "开机启动"),
        ("登录项", "开机启动"),
        ("Login Items & Extensions", "Startup Apps"),
        ("Login Items", "Startup Apps"),
        ("ログイン項目と機能拡張", "スタートアップ"),
        ("ログイン項目", "スタートアップ"),
        ("菜单栏", "系统托盘"),
        ("Menu bar", "System tray"),
        ("menu bar", "system tray"),
        ("System Settings", "Settings"),
        ("システム設定", "設定"),
        ("メニューバー", "システムトレイ"),
        // Wording about the system itself
        ("follow macOS", "follow Windows"),
        ("macOS input source", "Windows input method"),
        ("Return Edit", "Enter Edit"),
        ("Return 編集", "Enter 編集"),
        // Natural phrasing around standalone Mac
        ("这台 Mac 上", "这台电脑上"),
        ("这台 Mac", "这台电脑"),
        ("在 Mac 上", "在电脑上"),
        ("this Mac", "this PC"),
        ("この Mac", "この PC"),
    ];
    for &(from, to) in pairs {
        if out.contains(from) {
            out = out.replace(from, to);
        }
    }
    if out.contains("Mac") {
        let replacement = match resolved {
            InterfaceLanguage::En | InterfaceLanguage::Ja => "PC",
            InterfaceLanguage::System | InterfaceLanguage::ZhHans => "电脑",
        };
        out = replace_standalone_mac(&out, replacement);
    }
    out
}

fn is_ascii_ident(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_'
}

fn replace_standalone_mac(text: &str, replacement: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = String::with_capacity(text.len());
    let mut last = 0;
    let mut i = 0;
    while i + 3 <= bytes.len() {
        if &bytes[i..i + 3] == b"Mac" {
            let left_ok = i == 0 || !is_ascii_ident(bytes[i - 1]);
            let right_ok = i + 3 == bytes.len() || !is_ascii_ident(bytes[i + 3]);
            if left_ok && right_ok {
                out.push_str(&text[last..i]);
                out.push_str(replacement);
                i += 3;
                last = i;
                continue;
            }
        }
        i += 1;
    }
    out.push_str(&text[last..]);
    out
}

/// Single-pass `{0}`, `{1}`, ... placeholder replacement so substituted values
/// (including dictated text) are never re-interpolated.
fn interpolate_single_pass(template: &str, args: &[&str]) -> String {
    if args.is_empty() || !template.contains('{') {
        return template.to_string();
    }
    let bytes = template.as_bytes();
    let mut out = String::with_capacity(template.len());
    let mut i = 0;
    let mut last = 0;
    while i < bytes.len() {
        if bytes[i] == b'{' {
            let mut j = i + 1;
            while j < bytes.len() && bytes[j].is_ascii_digit() {
                j += 1;
            }
            if j > i + 1 && j < bytes.len() && bytes[j] == b'}' {
                if let Ok(idx) = template[i + 1..j].parse::<usize>() {
                    if let Some(&arg) = args.get(idx) {
                        out.push_str(&template[last..i]);
                        out.push_str(arg);
                        i = j + 1;
                        last = i;
                        continue;
                    }
                }
            }
        }
        i += 1;
    }
    out.push_str(&template[last..]);
    out
}

pub fn ui_text_fmt_for(
    key: &str,
    args: &[&str],
    lang: InterfaceLanguage,
    windows_terms: bool,
) -> String {
    let resolved = lang.resolved();
    let raw = lookup_raw(key, resolved);
    if windows_terms {
        let template = apply_windows_terminology(raw, resolved);
        interpolate_single_pass(&template, args)
    } else {
        interpolate_single_pass(raw, args)
    }
}

pub fn ui_text_for(key: &str, lang: InterfaceLanguage, windows_terms: bool) -> String {
    ui_text_fmt_for(key, &[], lang, windows_terms)
}

pub fn ui_text(key: &str) -> String {
    ui_text_for(
        key,
        current_interface_language(),
        windows_terminology_enabled(),
    )
}

pub fn ui_text_fmt(key: &str, args: &[&str]) -> String {
    ui_text_fmt_for(
        key,
        args,
        current_interface_language(),
        windows_terminology_enabled(),
    )
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    use super::*;

    fn is_han(c: char) -> bool {
        ('\u{4e00}'..='\u{9fff}').contains(&c)
    }

    fn placeholders(s: &str) -> Vec<String> {
        let mut out: Vec<String> = (0..10).map(|i| format!("{{{i}}}")).filter(|p| s.contains(p)).collect();
        out.sort();
        out
    }

    fn rust_files(dir: &Path, out: &mut Vec<PathBuf>) {
        for entry in std::fs::read_dir(dir).unwrap().flatten() {
            let path = entry.path();
            if path.is_dir() {
                rust_files(&path, out);
            } else if path.extension().is_some_and(|e| e == "rs") {
                out.push(path);
            }
        }
    }

    /// Chinese string literals inside the first argument of every `ui_text(..)` / `ui_text_fmt(..)`.
    fn ui_keys(src: &str) -> Vec<String> {
        let normalized = src.replace("\r\n", "\n");
        let src = normalized.as_str();
        let mut keys = Vec::new();
        for call in ["ui_text(", "ui_text_fmt("] {
            for (at, _) in src.match_indices(call) {
                let mut chars = src[at + call.len()..].chars().peekable();
                let mut depth = 0i32;
                while let Some(c) = chars.next() {
                    match c {
                        '(' | '{' | '[' => depth += 1,
                        ')' | '}' | ']' if depth == 0 => break,
                        ')' | '}' | ']' => depth -= 1,
                        ',' if depth == 0 => break,
                        '"' => {
                            let mut lit = String::new();
                            while let Some(c) = chars.next() {
                                match c {
                                    '"' => break,
                                    '\\' => match chars.next() {
                                        Some('n') => lit.push('\n'),
                                        Some('\n') => while chars.next_if(|c| c.is_whitespace()).is_some() {},
                                        Some(other) => lit.push(other),
                                        None => break,
                                    },
                                    _ => lit.push(c),
                                }
                            }
                            if lit.chars().any(is_han) {
                                keys.push(lit);
                            }
                        }
                        _ => {}
                    }
                }
            }
        }
        keys
    }

    #[test]
    fn every_interface_string_is_translated() {
        let crates = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
        let mut files = Vec::new();
        rust_files(crates, &mut files);
        let mut missing = Vec::new();
        let mut seen = 0;
        for file in files {
            if file.ends_with("qingyu-core/src/tests.rs") || file.ends_with("qingyu-core/src/i18n.rs") {
                continue;
            }
            for key in ui_keys(&std::fs::read_to_string(&file).unwrap()) {
                seen += 1;
                // Some keys read the same in Japanese, so check for an entry rather than a difference.
                if !en_table().contains_key(&key) && !en_windows().contains_key(key.as_str()) {
                    missing.push(format!("en: {key}"));
                }
                if !ja_table().contains_key(&key) && !ja_windows().contains_key(key.as_str()) {
                    missing.push(format!("ja: {key}"));
                }
            }
        }
        assert!(seen > 300, "scanner found only {seen} strings");
        missing.sort();
        missing.dedup();
        assert!(missing.is_empty(), "untranslated strings:\n{}", missing.join("\n"));
    }

    #[test]
    fn windows_overlay_is_consistent_with_the_shared_tables() {
        let mut seen = std::collections::HashSet::new();
        for &(zh, en, ja) in WINDOWS_TEXT {
            assert!(seen.insert(zh), "duplicate key {zh}");
            assert!(!en_table().contains_key(zh), "{zh} is already in the shared tables");
            assert!(!en.chars().any(is_han), "English text still has Chinese: {en}");
            for text in [en, ja] {
                assert!(!text.trim().is_empty());
                assert_eq!(placeholders(zh), placeholders(text), "placeholders differ for {zh}");
            }
        }
    }

    #[test]
    fn shared_tables_win_over_the_windows_overlay_and_chinese_is_untouched() {
        assert_eq!(lookup_raw("撤销", InterfaceLanguage::En), "Undo");
        assert_eq!(lookup_raw("恢复默认", InterfaceLanguage::En), "Restore defaults");
        assert_eq!(lookup_raw("恢复默认", InterfaceLanguage::Ja), "初期値に戻す");
        assert_eq!(lookup_raw("恢复默认", InterfaceLanguage::ZhHans), "恢复默认");
        assert_eq!(ui_keys("ui_text(\"第一行\\n\\\r\n    第二行\")"), vec!["第一行\n第二行"]);
    }
}
