use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::sync::OnceLock;

use serde::{Deserialize, Serialize};

const EN_JSON: &str = include_str!("../../../assets/i18n/en.json");
const JA_JSON: &str = include_str!("../../../assets/i18n/ja.json");

static EN_TABLE: OnceLock<HashMap<String, String>> = OnceLock::new();
static JA_TABLE: OnceLock<HashMap<String, String>> = OnceLock::new();

static CURRENT_LANGUAGE: AtomicU8 = AtomicU8::new(0);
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
    match resolved {
        InterfaceLanguage::En => en_table().get(key).map(String::as_str).unwrap_or(key),
        InterfaceLanguage::Ja => ja_table().get(key).map(String::as_str).unwrap_or(key),
        InterfaceLanguage::System | InterfaceLanguage::ZhHans => key,
    }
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
        ("メニューバー", "システムトレイ"),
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
