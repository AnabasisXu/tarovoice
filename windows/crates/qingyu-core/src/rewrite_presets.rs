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
            legacy_endpoint: None,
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
    #[serde(skip_serializing_if = "Option::is_none")]
    pub legacy_endpoint: Option<String>,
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
            legacy_endpoint: None,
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
        cfg.legacy_endpoint = obj.get("legacyEndpoint").and_then(Value::as_str).map(str::to_owned);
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
    pub fn account(&self, id: &str) -> String {
        let endpoint = if self.endpoint.trim().is_empty() {
            RewritePresetCatalog::shared().preset(id).endpoint.trim()
        } else { self.endpoint.trim() };
        // A key saved for an online service must never reach a server on this computer.
        let on_this_computer = EngineEndpoint::parse_allowed(endpoint).is_some_and(|u| EngineEndpoint::loopback(&u));
        if on_this_computer || self.legacy_endpoint.as_deref().is_some_and(|old| old != endpoint) {
            format!("{id}|{endpoint}")
        } else { id.to_owned() }
    }
    /// The variable that holds the key. One that belongs to an online service is not read for a server on this computer.
    pub fn key_variable(&self) -> &str {
        let name = self.api_key_env_var.trim();
        let belongs_online = || RewritePresetCatalog::shared().presets.iter().any(|p| p.env_var == name);
        if self.is_loopback_endpoint() && belongs_online() { "" } else { name }
    }
    pub fn is_loopback_endpoint(&self) -> bool {
        EngineEndpoint::parse_allowed(self.endpoint.trim())
            .is_some_and(|u| EngineEndpoint::loopback(&u))
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum RewriteTriggerMode {
    #[default]
    Always,
    Chars,
    Duration,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum RewriteIntensity {
    Light,
    #[default]
    Natural,
    Concise,
}

impl RewriteIntensity {
    pub const ALL: [Self; 3] = [Self::Light, Self::Natural, Self::Concise];

    pub fn title(self) -> String {
        match self {
            Self::Light => ui_text("轻度保真"),
            Self::Natural => ui_text("自然润色"),
            Self::Concise => ui_text("精炼总结"),
        }
    }

    pub fn badge(self) -> String {
        match self {
            Self::Light => ui_text("原汁原味"),
            Self::Natural => ui_text("推荐默认"),
            Self::Concise => ui_text("大幅压短"),
        }
    }

    pub fn summary(self) -> String {
        match self {
            Self::Light => ui_text("仅去口水词、修改口与英文拼写，几乎不删减原句。"),
            Self::Natural => ui_text("去掉绕弯和重复，顺成利落书面语，有层次时自动分段。"),
            Self::Concise => ui_text("合并啰嗦铺垫与发散表述，直接提炼核心结论和分点待办。"),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum RewriteToneStyle {
    #[default]
    None,
    Warm,
    Counseling,
    Poetic,
    Cold,
    Strict,
    Romantic,
    Humorous,
}

impl RewriteToneStyle {
    pub const ALL: [Self; 8] = [
        Self::None,
        Self::Warm,
        Self::Counseling,
        Self::Poetic,
        Self::Cold,
        Self::Strict,
        Self::Romantic,
        Self::Humorous,
    ];

    pub fn title(self) -> String {
        match self {
            Self::None => ui_text("默认（无风格）"),
            Self::Warm => ui_text("温暖亲和"),
            Self::Counseling => ui_text("心理咨询"),
            Self::Poetic => ui_text("诗情画意"),
            Self::Cold => ui_text("高冷克制"),
            Self::Strict => ui_text("严谨专业"),
            Self::Romantic => ui_text("浪漫情话"),
            Self::Humorous => ui_text("幽默风趣"),
        }
    }

    pub fn short_title(self) -> String {
        match self {
            Self::None => ui_text("默认"),
            _ => self.title(),
        }
    }

    pub fn sample_preview(self) -> Option<String> {
        match self {
            Self::None | Self::Counseling => None, // Counseling uses a full before/after example.
            Self::Warm => Some(ui_text("「今晚早点睡」 → 「忙了一天辛苦啦，今晚早点歇息，好好睡一觉。」")),
            Self::Poetic => Some(ui_text("「今晚早点睡」 → 「今夜清辉正好，愿你卸下疲惫，早些安眠。」")),
            Self::Cold => Some(ui_text("「今晚早点睡」 → 「早点休息。」")),
            Self::Strict => Some(ui_text("「今晚早点睡」 → 「建议您今晚尽早休息，保证充足睡眠。」")),
            Self::Romantic => Some(ui_text("「今晚早点睡」 → 「夜深了，早点睡吧，愿你在梦里也能被温柔拥抱。」")),
            Self::Humorous => Some(ui_text("「今晚早点睡」 → 「电量告急，请速速躺平充电，今晚早点睡！」")),
        }
    }

    pub fn prompt_guidance(self) -> Option<&'static str> {
        match self {
            Self::None => None,
            Self::Warm => Some("语气风格：温暖亲和——必须明显改写为温和体贴、真诚带人情味的口吻（可自然加入轻柔关怀语），同时严格保留核心事实、数字、时间与否定含义。"),
            Self::Counseling => Some("语气风格：心理咨询——以人本关怀和情绪聚焦（EFT）为基调，真诚、接纳、不评判。用自然的口语贴近原话已有的感受与需要，尊重说话人的节奏，保留人称、犹豫和界限。只润色原话，不代答，不揣测、诊断或擅加建议。"),
            Self::Poetic => Some("语气风格：诗情画意——必须明显改写为雅致凝练、富有画面感与古典/现代诗意的表达，同时严格保留核心事实、数字、时间与否定含义（如用「勿/莫/别」保留否定）。"),
            Self::Cold => Some("语气风格：高冷克制——必须明显压缩客套与寒暄，改写为简短利落、冷静克制、直奔重点的口吻，同时保留核心事实、数字、时间与否定含义。"),
            Self::Strict => Some("语气风格：严谨专业——必须明显改写为正式严谨、得体规范、条理清晰的职场/商务书面表达，同时严格保留核心事实、数字、时间与否定含义。"),
            Self::Romantic => Some("语气风格：浪漫情话——必须明显改写为深情温柔、细腻浪漫、带爱意与牵挂感而不油腻的情话口吻，同时严格保留核心事实、数字、时间与否定含义。"),
            Self::Humorous => Some("语气风格：幽默风趣——必须明显改写为轻松俏皮、生动带机灵梗或善意调侃感的口吻，同时严格保留核心事实、数字、时间与否定含义。"),
        }
    }

    pub fn few_shot_example(self) -> Option<(&'static str, &'static str)> {
        match self {
            Self::None => None,
            Self::Warm => Some((
                "明天下午三点开会，记得带资料，别迟到了。",
                "明天下午三点开会哦，记得带上资料，路上注意时间别迟到啦。",
            )),
            Self::Counseling => Some((
                "我其实挺想跟你亲近的，可我又有点怕你会推开我。",
                "我很想靠近你，可心里也有点怕，怕你会推开我。",
            )),
            Self::Poetic => Some((
                "明天下午三点开会，记得带资料，别迟到了。",
                "明日午后三时共议要事，请携卷宗同行，切莫迟到。",
            )),
            Self::Cold => Some((
                "那个不好意思，明天下午三点开会，麻烦记得带资料，别迟到了。",
                "明天下午三点开会，带好资料，别迟到。",
            )),
            Self::Strict => Some((
                "咱们明天下午三点开个会，记得带资料，别迟到了。",
                "请于明日下午三点准时参会，务必携带相关资料，切勿迟到。",
            )),
            Self::Romantic => Some((
                "明天下午三点开会，记得带资料，别迟到了。",
                "明天下午三点开会可别迟到哦，记得带好资料，一想到能见到你连开会都变期待了。",
            )),
            Self::Humorous => Some((
                "明天下午三点开会，记得带资料，别迟到了。",
                "明天下午三点开会大点名，记得抱紧资料，可别迟到被抓包啦！",
            )),
        }
    }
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
    pub intensity: RewriteIntensity,
    pub tone_style: RewriteToneStyle,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LocalLLMProbeResult {
    pub reachable: bool,
    pub endpoint: Option<String>,
    pub models: Vec<String>,
    pub detail: String,
}
