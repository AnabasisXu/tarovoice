use std::collections::BTreeMap;
use std::sync::OnceLock;

use serde::{Deserialize, Deserializer, Serialize};
use serde_json::{Map, Value};

use crate::i18n::ui_text;
use crate::models::{ASREngineMode, CredentialStorageMode, EngineEndpoint};

const EMBEDDED_PRESETS_JSON: &str = include_str!("../../../assets/rewrite-presets.json");

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum RewritePresetGroup {
    Online,
    Local,
    Custom,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RewriteProbeSpec {
    pub ports: Vec<u16>,
    pub models_path: String,
    pub models_format: String,
    #[serde(default)]
    pub keep_alive_path: Option<String>,
    #[serde(default)]
    pub keep_alive: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RewritePreset {
    pub id: String,
    pub group: RewritePresetGroup,
    pub title: String,
    pub short_title: String,
    pub subtitle: String,
    pub is_local: bool,
    pub endpoint: String,
    pub default_model: String,
    #[serde(default)]
    pub suggested_models: Vec<String>,
    #[serde(default)]
    pub model_note: Option<String>,
    #[serde(default)]
    pub env_var: String,
    #[serde(default, rename = "reusableASRMode")]
    pub reusable_asr_mode: Option<String>,
    #[serde(default, rename = "consoleURL")]
    pub console_url: Option<String>,
    #[serde(default)]
    pub console_label: Option<String>,
    #[serde(default)]
    pub body_patch: Map<String, Value>,
    #[serde(default)]
    pub model_overrides: BTreeMap<String, Map<String, Value>>,
    #[serde(default)]
    pub probe: Option<RewriteProbeSpec>,
}

impl RewritePreset {
    pub fn reusable_asr(&self) -> Option<ASREngineMode> {
        let raw = self.reusable_asr_mode.as_deref()?;
        ASREngineMode::ALL.into_iter().find(|m| m.as_str() == raw)
    }

    pub fn default_config(&self) -> RewriteProviderConfig {
        RewriteProviderConfig {
            endpoint: self.endpoint.clone(),
            model: self.default_model.clone(),
            credential_mode: if self.is_local {
                CredentialStorageMode::Environment
            } else {
                CredentialStorageMode::Keychain
            },
            api_key_env_var: self.env_var.clone(),
            reuse_asr_key: false,
            extra_body_json: String::new(),
            disable_thinking: true,
        }
    }

    pub fn resolved_body_patch(&self, model: &str) -> Map<String, Value> {
        let trimmed = model.trim().to_lowercase();
        if !trimmed.is_empty() {
            if let Some(exact) = self.model_overrides.get(&trimmed) {
                return exact.clone();
            }
            if let Some((_, patch)) = self
                .model_overrides
                .iter()
                .filter(|(k, _)| trimmed.starts_with(&k.to_lowercase()))
                .max_by_key(|(k, _)| k.len())
            {
                return patch.clone();
            }
        }
        self.body_patch.clone()
    }

    pub fn localized_title(&self) -> String {
        ui_text(&self.title)
    }

    pub fn localized_short_title(&self) -> String {
        ui_text(&self.short_title)
    }

    pub fn localized_subtitle(&self) -> String {
        ui_text(&self.subtitle)
    }

    pub fn localized_model_note(&self) -> Option<String> {
        self.model_note.as_deref().map(ui_text)
    }

    pub fn localized_console_label(&self) -> Option<String> {
        self.console_label.as_deref().map(ui_text)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RewriteTestSample {
    pub scene: String,
    pub input: String,
    pub expected_hint: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RewritePresetCatalog {
    pub version: u32,
    pub test_sample: RewriteTestSample,
    pub presets: Vec<RewritePreset>,
}

impl RewritePresetCatalog {
    pub fn shared() -> &'static Self {
        static CATALOG: OnceLock<RewritePresetCatalog> = OnceLock::new();
        CATALOG.get_or_init(|| {
            serde_json::from_str(EMBEDDED_PRESETS_JSON)
                .expect("embedded rewrite-presets.json is valid")
        })
    }

    pub fn online_presets(&self) -> Vec<&RewritePreset> {
        self.presets
            .iter()
            .filter(|p| p.group == RewritePresetGroup::Online)
            .collect()
    }

    pub fn local_presets(&self) -> Vec<&RewritePreset> {
        self.presets
            .iter()
            .filter(|p| p.group == RewritePresetGroup::Local)
            .collect()
    }

    pub fn custom_preset(&self) -> &RewritePreset {
        self.presets
            .iter()
            .find(|p| p.id == "custom")
            .unwrap_or(&self.presets[0])
    }

    pub fn preset(&self, id: &str) -> &RewritePreset {
        self.presets
            .iter()
            .find(|p| p.id == id)
            .unwrap_or_else(|| self.custom_preset())
    }

    pub fn match_preset_for_endpoint(&self, endpoint: &str) -> Option<&RewritePreset> {
        let trimmed = endpoint.trim().to_lowercase();
        if trimmed.is_empty() {
            return None;
        }
        self.presets
            .iter()
            .find(|p| !p.endpoint.is_empty() && p.endpoint.to_lowercase() == trimmed)
    }
}

/// Per-preset non-secret configuration for AI text polishing.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RewriteProviderConfig {
    pub endpoint: String,
    pub model: String,
    pub credential_mode: CredentialStorageMode,
    pub api_key_env_var: String,
    #[serde(rename = "reuseASRKey")]
    pub reuse_asr_key: bool,
    #[serde(rename = "extraBodyJSON")]
    pub extra_body_json: String,
    pub disable_thinking: bool,
}

impl Default for RewriteProviderConfig {
    fn default() -> Self {
        Self {
            endpoint: String::new(),
            model: String::new(),
            credential_mode: CredentialStorageMode::Keychain,
            api_key_env_var: String::new(),
            reuse_asr_key: false,
            extra_body_json: String::new(),
            disable_thinking: true,
        }
    }
}

impl<'de> Deserialize<'de> for RewriteProviderConfig {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let v = Value::deserialize(deserializer)?;
        let Some(obj) = v.as_object() else {
            return Err(serde::de::Error::custom("expected RewriteProviderConfig object"));
        };
        let mut cfg = Self::default();
        if let Some(x) = obj.get("endpoint").and_then(Value::as_str) {
            cfg.endpoint = x.to_string();
        }
        if let Some(x) = obj.get("model").and_then(Value::as_str) {
            cfg.model = x.to_string();
        }
        if let Some(v) = obj.get("credentialMode") {
            if let Ok(m) = serde_json::from_value::<CredentialStorageMode>(v.clone()) {
                cfg.credential_mode = m;
            }
        }
        if let Some(x) = obj.get("apiKeyEnvVar").and_then(Value::as_str) {
            cfg.api_key_env_var = x.to_string();
        }
        if let Some(x) = obj.get("reuseASRKey").and_then(Value::as_bool) {
            cfg.reuse_asr_key = x;
        }
        if let Some(x) = obj.get("extraBodyJSON").and_then(Value::as_str) {
            cfg.extra_body_json = x.to_string();
        }
        if let Some(x) = obj.get("disableThinking").and_then(Value::as_bool) {
            cfg.disable_thinking = x;
        }
        Ok(cfg)
    }
}

impl RewriteProviderConfig {
    pub fn is_loopback_endpoint(&self) -> bool {
        EngineEndpoint::parse_allowed(self.endpoint.trim())
            .is_some_and(|u| EngineEndpoint::loopback(&u))
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum RewriteTriggerMode {
    Always,
    #[default]
    Chars,
    Duration,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RewriteThresholdPreset {
    Short,
    Standard,
    Long,
}

impl RewriteThresholdPreset {
    pub const ALL: [Self; 3] = [Self::Short, Self::Standard, Self::Long];

    pub fn chars(self) -> usize {
        match self {
            Self::Short => 40,
            Self::Standard => 60,
            Self::Long => 100,
        }
    }

    pub fn title(self) -> String {
        match self {
            Self::Short => ui_text("短 · 40 字（约 10 秒）"),
            Self::Standard => ui_text("标准 · 60 字（约 15 秒）"),
            Self::Long => ui_text("长 · 100 字（约 25 秒）"),
        }
    }

    pub fn nearest(count: usize) -> Self {
        if count <= 50 {
            Self::Short
        } else if count <= 80 {
            Self::Standard
        } else {
            Self::Long
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ResolvedLLMCredentials {
    pub api_key: Option<String>,
    pub has_key: bool,
    pub source_label: String,
    pub missing_hint: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RewriteTestOutcome {
    pub ok: bool,
    pub model: String,
    pub latency_ms: i64,
    pub sample_input: String,
    pub sample_output: String,
    pub thinking_detected: bool,
    pub thinking_patch_dropped: bool,
    pub quality_note: Option<String>,
    pub error_message: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LocalLLMProbeResult {
    pub reachable: bool,
    pub endpoint: Option<String>,
    pub models: Vec<String>,
    pub detail: String,
}
