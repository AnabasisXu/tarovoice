use std::fs;
use std::path::Path;
use std::sync::OnceLock;
use std::time::{Duration, Instant};

use base64::engine::general_purpose::STANDARD as BASE64;
use base64::Engine as _;
use reqwest::header::{HeaderMap, HeaderName, HeaderValue};
use reqwest::multipart::{Form, Part};
use reqwest::redirect::Policy;
use serde_json::{json, Value};
use url::Url;
use uuid::Uuid;

use crate::i18n::{ui_text, ui_text_fmt};
use crate::models::{
    redact_secrets, ASREngineMode, ASRError, ASRResult, EngineEndpoint, EngineHealth,
    EngineLocation, ResolvedCloudCredentials, VolcengineAuthMode,
};

pub const MAX_AUDIO_BYTES: usize = 25 * 1024 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WavPcm16Info {
    pub sample_rate: u32,
    pub channels: u16,
}

pub struct CloudASRSupport;

impl CloudASRSupport {
    pub fn mime_type(path: &Path) -> (&'static str, &'static str) {
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .map(|s| s.to_ascii_lowercase())
            .unwrap_or_default();
        match ext.as_str() {
            "wav" | "wave" => ("audio/wav", "wav"),
            "mp3" => ("audio/mpeg", "mp3"),
            "m4a" | "mp4" => ("audio/mp4", "m4a"),
            "flac" => ("audio/flac", "flac"),
            "ogg" | "opus" => ("audio/ogg", "ogg"),
            "webm" => ("audio/webm", "webm"),
            "aac" => ("audio/aac", "aac"),
            _ => ("audio/wav", "wav"),
        }
    }

    pub fn read_audio_data(path: &Path) -> Result<Vec<u8>, ASRError> {
        let meta = fs::metadata(path)
            .map_err(|_| ASRError::MissingAudioFile(path.display().to_string()))?;
        if !meta.is_file() {
            return Err(ASRError::MissingAudioFile(path.display().to_string()));
        }
        if meta.len() as usize > MAX_AUDIO_BYTES {
            let actual_mb = ((meta.len() as usize) / (1024 * 1024)).max(1);
            return Err(ASRError::AudioTooLarge(
                actual_mb,
                MAX_AUDIO_BYTES / (1024 * 1024),
            ));
        }
        let data =
            fs::read(path).map_err(|_| ASRError::MissingAudioFile(path.display().to_string()))?;
        if data.len() > MAX_AUDIO_BYTES {
            let actual_mb = (data.len() / (1024 * 1024)).max(1);
            return Err(ASRError::AudioTooLarge(
                actual_mb,
                MAX_AUDIO_BYTES / (1024 * 1024),
            ));
        }
        Ok(data)
    }

    pub fn validated_https_url(raw: &str, mode: ASREngineMode) -> Result<Url, ASRError> {
        let trimmed = raw.trim();
        if !mode.accepts_endpoint(trimmed) {
            return Err(ASRError::InvalidEndpoint(trimmed.to_string()));
        }
        let Some(url) = EngineEndpoint::parse_allowed(trimmed) else {
            return Err(ASRError::InvalidEndpoint(trimmed.to_string()));
        };
        if url.scheme() != "https" || EngineEndpoint::loopback(&url) {
            return Err(ASRError::InvalidEndpoint(trimmed.to_string()));
        }
        Ok(url)
    }

    /// Reads basic RIFF/WAVE PCM16 metadata if present.
    pub fn parse_wav_pcm16(data: &[u8]) -> Option<WavPcm16Info> {
        if data.len() < 44 {
            return None;
        }
        if &data[0..4] != b"RIFF" || &data[8..12] != b"WAVE" || &data[12..16] != b"fmt " {
            return None;
        }
        let audio_format = u16::from_le_bytes([data[20], data[21]]);
        let channels = u16::from_le_bytes([data[22], data[23]]);
        let sample_rate = u32::from_le_bytes([data[24], data[25], data[26], data[27]]);
        let bits_per_sample = u16::from_le_bytes([data[34], data[35]]);
        if audio_format == 1
            && bits_per_sample == 16
            && (8_000..=48_000).contains(&sample_rate)
            && channels >= 1
        {
            Some(WavPcm16Info {
                sample_rate,
                channels,
            })
        } else {
            None
        }
    }

    /// `reqwest`'s timeout covers the entire request (upload + inference), unlike macOS
    /// `URLSession`'s idle timeout. Keep clips up to ~30 s (at 16 kHz mono PCM16, 32 KB/s) at the
    /// exact configured timeout and add 0.5 s per extra second of audio, capped at 600 s.
    pub(crate) fn effective_timeout(base_seconds: f64, audio_bytes: u64) -> f64 {
        let est_secs = audio_bytes as f64 / 32_000.0;
        let extra = (est_secs - 30.0).max(0.0) * 0.5;
        (base_seconds + extra).min(600.0).max(base_seconds)
    }

    pub(crate) fn shared_client(no_proxy: bool) -> Result<&'static reqwest::Client, ASRError> {
        static WITH_PROXY: OnceLock<Result<reqwest::Client, String>> = OnceLock::new();
        static NO_PROXY: OnceLock<Result<reqwest::Client, String>> = OnceLock::new();
        let slot = if no_proxy { &NO_PROXY } else { &WITH_PROXY };
        slot.get_or_init(|| {
            let mut builder = reqwest::Client::builder()
                .connect_timeout(Duration::from_secs(10))
                .pool_idle_timeout(Duration::from_secs(60))
                .redirect(Policy::none());
            if no_proxy {
                builder = builder.no_proxy();
            }
            builder.build().map_err(|e| e.to_string())
        })
        .as_ref()
        .map_err(|e| ASRError::ServiceUnavailable(e.clone()))
    }

    async fn perform(
        req: reqwest::RequestBuilder,
        timeout_seconds: f64,
        secrets: &[&str],
    ) -> Result<(Vec<u8>, HeaderMap, i64), ASRError> {
        let start = Instant::now();
        let resp = match req
            .timeout(Duration::from_secs_f64(timeout_seconds))
            .send()
            .await
        {
            Ok(r) => r,
            Err(err) => {
                if err.is_connect() {
                    return Err(ASRError::ServiceUnavailable(redact_secrets(
                        &err.to_string(),
                        secrets,
                    )));
                }
                if err.is_timeout() {
                    return Err(ASRError::Timeout(timeout_seconds));
                }
                return Err(ASRError::ServiceUnavailable(redact_secrets(
                    &err.to_string(),
                    secrets,
                )));
            }
        };
        let latency = start.elapsed().as_millis() as i64;
        let status = resp.status().as_u16();
        let headers = resp.headers().clone();
        let bytes = resp
            .bytes()
            .await
            .map_err(|e| {
                if e.is_timeout() {
                    ASRError::Timeout(timeout_seconds)
                } else {
                    ASRError::ServiceUnavailable(redact_secrets(&e.to_string(), secrets))
                }
            })?
            .to_vec();
        if !(200..=299).contains(&status) {
            let raw = String::from_utf8_lossy(&bytes);
            let msg = if raw.trim().is_empty() {
                ui_text("无响应内容")
            } else {
                redact_secrets(&raw, secrets)
            };
            return Err(ASRError::ServerError(i64::from(status), msg));
        }
        Ok((bytes, headers, latency))
    }

    fn header_str<'a>(headers: &'a HeaderMap, name: &str) -> Option<&'a str> {
        headers.get(name).and_then(|v| v.to_str().ok())
    }
}

fn make_header_value(val: &str, secrets: &[&str]) -> Result<HeaderValue, ASRError> {
    HeaderValue::from_str(val)
        .map_err(|e| ASRError::ServiceUnavailable(redact_secrets(&e.to_string(), secrets)))
}

#[cfg(test)]
fn rewrite_to_test_origin(target: Url, test_origin: Option<&str>) -> Url {
    let Some(origin) = test_origin else {
        return target;
    };
    let mut base = Url::parse(origin).expect("valid test origin");
    base.set_path(target.path());
    base.set_query(target.query());
    base
}

/// Qwen3-ASR uses Chat Completions; Qwen-Audio ASR uses the native DashScope HTTP API.
#[derive(Clone, Debug)]
pub struct AliyunQwenASRClient {
    pub endpoint: String,
    pub model: String,
    pub default_language: String,
    pub enable_itn: bool,
    pub allow_external_upload: bool,
    pub timeout_seconds: f64,
    credentials: ResolvedCloudCredentials,
    #[cfg(test)]
    test_origin: Option<String>,
}

impl AliyunQwenASRClient {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        endpoint: impl Into<String>,
        model: impl Into<String>,
        language: impl Into<String>,
        enable_itn: bool,
        credentials: ResolvedCloudCredentials,
        allow_external_upload: bool,
        timeout_seconds: f64,
    ) -> Self {
        Self {
            endpoint: endpoint.into().trim().to_string(),
            model: model.into().trim().to_string(),
            default_language: language.into().trim().to_string(),
            enable_itn,
            allow_external_upload,
            timeout_seconds: timeout_seconds.max(5.0),
            credentials,
            #[cfg(test)]
            test_origin: None,
        }
    }

    #[cfg(test)]
    pub(crate) fn with_test_origin(mut self, origin: impl Into<String>) -> Self {
        self.test_origin = Some(origin.into());
        self
    }

    pub fn display_name(&self) -> String {
        ui_text_fmt("阿里千问 ({0})", &[&self.model])
    }

    pub fn uses_native_api(model: &str) -> bool {
        model.starts_with("qwen-audio-3.1-asr-flash")
            || model.starts_with("qwen-audio-3.0-asr-flash")
    }

    pub fn request_url(endpoint: &str, model: &str) -> Result<Url, ASRError> {
        let mut base = CloudASRSupport::validated_https_url(endpoint, ASREngineMode::AliyunQwen)?;
        if Self::uses_native_api(model) {
            base.set_path("/api/v1/services/aigc/multimodal-generation/generation");
        }
        Ok(base)
    }

    pub async fn check_health(&self) -> EngineHealth {
        if CloudASRSupport::validated_https_url(&self.endpoint, ASREngineMode::AliyunQwen).is_err()
        {
            return EngineHealth::new(
                false,
                EngineLocation::Cloud,
                ui_text("地址无效"),
                ui_text("请使用阿里云百炼 HTTPS 接口地址"),
                None,
                None,
            );
        }
        if !self.allow_external_upload {
            return EngineHealth::new(
                false,
                EngineLocation::Cloud,
                ui_text("外发已锁定"),
                ui_text("请开启「允许向阿里千问上传音频」"),
                None,
                None,
            );
        }
        if !self.credentials.has_primary {
            return EngineHealth::new(
                false,
                EngineLocation::Cloud,
                ui_text("缺少密钥"),
                self.credentials.missing_hint.clone(),
                None,
                None,
            );
        }
        EngineHealth::new(
            true,
            EngineLocation::Cloud,
            ui_text("云端待调用"),
            format!("{} · {}", self.credentials.source_label, self.model),
            None,
            None,
        )
    }

    pub async fn transcribe(
        &self,
        audio_file: &Path,
        _context_hints: &[String],
        language: Option<&str>,
    ) -> Result<ASRResult, ASRError> {
        if !self.allow_external_upload {
            return Err(ASRError::ExternalUploadDisabled);
        }
        let url = Self::request_url(&self.endpoint, &self.model)?;
        #[cfg(test)]
        let (url, no_proxy) = (
            rewrite_to_test_origin(url, self.test_origin.as_deref()),
            self.test_origin.is_some(),
        );
        #[cfg(not(test))]
        let no_proxy = false;

        let Some(ref key) = self.credentials.primary else {
            return Err(ASRError::MissingAPIKey {
                provider: ui_text("阿里千问"),
                hint: self.credentials.missing_hint.clone(),
            });
        };
        let audio_data = CloudASRSupport::read_audio_data(audio_file)?;
        let (mime, format) = CloudASRSupport::mime_type(audio_file);
        let data_uri = format!("data:{mime};base64,{}", BASE64.encode(&audio_data));
        let lang = language
            .filter(|l| !l.trim().is_empty())
            .unwrap_or(&self.default_language);
        let native = Self::uses_native_api(&self.model);

        // External cloud providers never receive personal dictionary context_hints.
        let messages = json!([{
            "role": "user",
            "content": [{"type": "input_audio", "input_audio": {"data": data_uri}}]
        }]);

        let body = if native {
            let mut params = serde_json::Map::new();
            params.insert("format".to_string(), json!(format));
            if let Some(wav) = CloudASRSupport::parse_wav_pcm16(&audio_data) {
                params.insert("sample_rate".to_string(), json!(wav.sample_rate.to_string()));
            }
            if !lang.is_empty() {
                params.insert("language_hints".to_string(), json!([lang]));
            }
            json!({
                "model": self.model,
                "input": { "messages": messages },
                "parameters": params
            })
        } else {
            let mut options = serde_json::Map::new();
            options.insert("enable_itn".to_string(), json!(self.enable_itn));
            if !lang.is_empty() {
                options.insert("language".to_string(), json!(lang));
            }
            json!({
                "model": self.model,
                "messages": messages,
                "stream": false,
                "asr_options": options
            })
        };

        let secrets = [key.as_str()];
        let timeout = CloudASRSupport::effective_timeout(self.timeout_seconds, audio_data.len() as u64);
        let client = CloudASRSupport::shared_client(no_proxy)?;
        let auth = make_header_value(&format!("Bearer {key}"), &secrets)?;
        let req = client
            .post(url)
            .header(reqwest::header::AUTHORIZATION, auth)
            .header(reqwest::header::CONTENT_TYPE, "application/json")
            .json(&body);

        let (data, _, latency) = CloudASRSupport::perform(req, timeout, &secrets).await?;
        let root: Value = serde_json::from_slice(&data).map_err(|_| ASRError::InvalidResponse)?;

        if native {
            let output = root.get("output").and_then(Value::as_object).ok_or(ASRError::InvalidResponse)?;
            let combined: String = output
                .get("sentences")
                .and_then(Value::as_array)
                .map(|arr| {
                    arr.iter()
                        .filter_map(|s| s.get("text").and_then(Value::as_str))
                        .collect()
                })
                .unwrap_or_default();
            let raw = if combined.is_empty() {
                output
                    .get("sentence")
                    .and_then(|s| s.get("text"))
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_string()
            } else {
                combined
            };
            let clean = raw.trim();
            if clean.is_empty() {
                return Err(ASRError::EmptyTranscript);
            }
            return Ok(ASRResult::new(
                clean,
                latency,
                self.display_name(),
                EngineLocation::Cloud,
            ));
        }

        let content = root
            .get("choices")
            .and_then(Value::as_array)
            .and_then(|a| a.first())
            .and_then(|c| c.get("message"))
            .and_then(|m| m.get("content"))
            .ok_or(ASRError::InvalidResponse)?;
        let extracted = if let Some(s) = content.as_str() {
            s.to_string()
        } else if let Some(parts) = content.as_array() {
            parts
                .iter()
                .filter_map(|p| p.get("text").and_then(Value::as_str))
                .collect()
        } else {
            String::new()
        };
        let clean = extracted.trim();
        if clean.is_empty() {
            return Err(ASRError::EmptyTranscript);
        }
        Ok(ASRResult::new(
            clean,
            latency,
            self.display_name(),
            EngineLocation::Cloud,
        ))
    }
}

/// Volcengine / ByteDance Doubao ASR v3 Flash (`recognize/flash`).
#[derive(Clone, Debug)]
pub struct VolcengineDoubaoASRClient {
    pub endpoint: String,
    pub resource_id: String,
    pub auth_mode: VolcengineAuthMode,
    pub enable_itn: bool,
    pub enable_ddc: bool,
    pub default_language: String,
    pub allow_external_upload: bool,
    pub timeout_seconds: f64,
    credentials: ResolvedCloudCredentials,
    #[cfg(test)]
    test_origin: Option<String>,
}

impl VolcengineDoubaoASRClient {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        endpoint: impl Into<String>,
        resource_id: impl Into<String>,
        auth_mode: VolcengineAuthMode,
        enable_itn: bool,
        language: impl Into<String>,
        credentials: ResolvedCloudCredentials,
        allow_external_upload: bool,
        timeout_seconds: f64,
    ) -> Self {
        let rid = resource_id.into();
        let rid_trimmed = rid.trim();
        Self {
            endpoint: endpoint.into().trim().to_string(),
            resource_id: if rid_trimmed.is_empty() {
                "volc.bigasr.auc_turbo".to_string()
            } else {
                rid_trimmed.to_string()
            },
            auth_mode,
            enable_itn,
            enable_ddc: false,
            default_language: language.into().trim().to_string(),
            allow_external_upload,
            timeout_seconds: timeout_seconds.max(5.0),
            credentials,
            #[cfg(test)]
            test_origin: None,
        }
    }

    pub fn with_enable_ddc(mut self, enable_ddc: bool) -> Self {
        self.enable_ddc = enable_ddc;
        self
    }

    #[cfg(test)]
    pub(crate) fn with_test_origin(mut self, origin: impl Into<String>) -> Self {
        self.test_origin = Some(origin.into());
        self
    }

    pub fn display_name(&self) -> String {
        ui_text_fmt("火山豆包 ({0})", &[&self.resource_id])
    }

    fn has_required_keys(&self) -> bool {
        match self.auth_mode {
            VolcengineAuthMode::ApiKey => self.credentials.has_primary,
            VolcengineAuthMode::AppKeyPair => {
                self.credentials.has_primary && self.credentials.has_secondary
            }
        }
    }

    pub async fn check_health(&self) -> EngineHealth {
        if CloudASRSupport::validated_https_url(&self.endpoint, ASREngineMode::VolcengineDoubao)
            .is_err()
        {
            return EngineHealth::new(
                false,
                EngineLocation::Cloud,
                ui_text("地址无效"),
                ui_text("请使用火山引擎 HTTPS 接口地址"),
                None,
                None,
            );
        }
        if !self.allow_external_upload {
            return EngineHealth::new(
                false,
                EngineLocation::Cloud,
                ui_text("外发已锁定"),
                ui_text("请开启「允许向火山豆包上传音频」"),
                None,
                None,
            );
        }
        if !self.has_required_keys() {
            let msg = if self.auth_mode == VolcengineAuthMode::AppKeyPair {
                ui_text("需同时填写 App ID 与 Access Token")
            } else {
                self.credentials.missing_hint.clone()
            };
            return EngineHealth::new(false, EngineLocation::Cloud, ui_text("缺少密钥"), msg, None, None);
        }
        EngineHealth::new(
            true,
            EngineLocation::Cloud,
            ui_text("云端待调用"),
            format!("{} · {}", self.credentials.source_label, self.resource_id),
            None,
            None,
        )
    }

    pub async fn transcribe(
        &self,
        audio_file: &Path,
        _context_hints: &[String],
        language: Option<&str>,
    ) -> Result<ASRResult, ASRError> {
        if !self.allow_external_upload {
            return Err(ASRError::ExternalUploadDisabled);
        }
        let url =
            CloudASRSupport::validated_https_url(&self.endpoint, ASREngineMode::VolcengineDoubao)?;
        #[cfg(test)]
        let (url, no_proxy) = (
            rewrite_to_test_origin(url, self.test_origin.as_deref()),
            self.test_origin.is_some(),
        );
        #[cfg(not(test))]
        let no_proxy = false;

        let mut secrets: Vec<&str> = Vec::new();
        if let Some(ref p) = self.credentials.primary {
            secrets.push(p.as_str());
        }
        if let Some(ref s) = self.credentials.secondary {
            secrets.push(s.as_str());
        }

        let Some(ref primary) = self.credentials.primary.as_ref().filter(|_| self.has_required_keys()) else {
            let hint = if self.auth_mode == VolcengineAuthMode::AppKeyPair {
                ui_text("请填写 App ID 与 Access Token")
            } else {
                self.credentials.missing_hint.clone()
            };
            return Err(ASRError::MissingAPIKey {
                provider: ui_text("火山豆包"),
                hint,
            });
        };

        let audio_data = CloudASRSupport::read_audio_data(audio_file)?;
        let (_, format) = CloudASRSupport::mime_type(audio_file);
        let mut audio = serde_json::Map::new();
        audio.insert("format".to_string(), json!(format));
        audio.insert("data".to_string(), json!(BASE64.encode(&audio_data)));
        let lang = language
            .filter(|l| !l.trim().is_empty())
            .unwrap_or(&self.default_language);
        if !lang.is_empty() {
            let mapped = match lang.to_ascii_lowercase().as_str() {
                "zh" => "zh-CN",
                "en" => "en-US",
                "ja" => "ja-JP",
                "ko" => "ko-KR",
                "fr" => "fr-FR",
                "de" => "de-DE",
                "es" => "es-MX",
                "pt" => "pt-BR",
                _ => lang,
            };
            audio.insert("language".to_string(), json!(mapped));
        }
        let mut req_obj = json!({
            "model_name": "bigmodel",
            "enable_itn": self.enable_itn,
            "enable_punc": true
        });
        if self.enable_ddc {
            if let Some(map) = req_obj.as_object_mut() {
                map.insert("enable_ddc".to_string(), json!(true));
            }
        }
        let body = json!({
            "user": { "uid": "qingyu-user" },
            "audio": audio,
            "request": req_obj
        });

        let timeout = CloudASRSupport::effective_timeout(self.timeout_seconds, audio_data.len() as u64);
        let client = CloudASRSupport::shared_client(no_proxy)?;
        let mut req = client
            .post(url)
            .header(reqwest::header::CONTENT_TYPE, "application/json")
            .header(
                HeaderName::from_static("x-api-resource-id"),
                make_header_value(&self.resource_id, &secrets)?,
            )
            .header(
                HeaderName::from_static("x-api-request-id"),
                Uuid::new_v4().to_string(),
            )
            .header(HeaderName::from_static("x-api-sequence"), "-1");

        match self.auth_mode {
            VolcengineAuthMode::ApiKey => {
                req = req.header(
                    HeaderName::from_static("x-api-key"),
                    make_header_value(primary, &secrets)?,
                );
            }
            VolcengineAuthMode::AppKeyPair => {
                let Some(ref app_id) = self.credentials.secondary else {
                    return Err(ASRError::MissingAPIKey {
                        provider: ui_text("火山豆包"),
                        hint: ui_text("请填写 App ID"),
                    });
                };
                req = req
                    .header(
                        HeaderName::from_static("x-api-app-key"),
                        make_header_value(app_id, &secrets)?,
                    )
                    .header(
                        HeaderName::from_static("x-api-access-key"),
                        make_header_value(primary, &secrets)?,
                    );
            }
        }

        let (data, headers, latency) =
            CloudASRSupport::perform(req.json(&body), timeout, &secrets).await?;
        let status_code = CloudASRSupport::header_str(&headers, "x-api-status-code")
            .filter(|s| !s.is_empty())
            .ok_or(ASRError::InvalidResponse)?;
        if status_code == "20000003" {
            return Err(ASRError::EmptyTranscript); // Documented as silent audio
        }
        if status_code != "20000000" {
            let fallback_body = String::from_utf8_lossy(&data);
            let api_msg = CloudASRSupport::header_str(&headers, "x-api-message")
                .unwrap_or(fallback_body.as_ref());
            let numeric = status_code.parse::<i64>().unwrap_or(200);
            let detail = if api_msg.trim().is_empty() {
                format!("X-Api-Status-Code {status_code}")
            } else {
                redact_secrets(api_msg, &secrets)
            };
            return Err(ASRError::ServerError(numeric, detail));
        }

        let root: Value = serde_json::from_slice(&data).map_err(|_| ASRError::InvalidResponse)?;
        let result = root
            .get("result")
            .and_then(Value::as_object)
            .ok_or(ASRError::InvalidResponse)?;
        let mut extracted = result
            .get("text")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        if extracted.trim().is_empty() {
            if let Some(utterances) = result.get("utterances").and_then(Value::as_array) {
                extracted = utterances
                    .iter()
                    .filter_map(|u| u.get("text").and_then(Value::as_str))
                    .collect();
            }
        }
        let clean = extracted.trim();
        if clean.is_empty() {
            return Err(ASRError::EmptyTranscript);
        }
        Ok(ASRResult::new(
            clean,
            latency,
            self.display_name(),
            EngineLocation::Cloud,
        ))
    }
}

/// Google Gemini Audio transcription via `generateContent` using `x-goog-api-key` header.
#[derive(Clone, Debug)]
pub struct GoogleGeminiASRClient {
    pub endpoint_template: String,
    pub model: String,
    pub default_language: String,
    pub allow_external_upload: bool,
    pub timeout_seconds: f64,
    credentials: ResolvedCloudCredentials,
    #[cfg(test)]
    test_origin: Option<String>,
}

impl GoogleGeminiASRClient {
    pub fn new(
        endpoint_template: impl Into<String>,
        model: impl Into<String>,
        language: impl Into<String>,
        credentials: ResolvedCloudCredentials,
        allow_external_upload: bool,
        timeout_seconds: f64,
    ) -> Self {
        Self {
            endpoint_template: endpoint_template.into().trim().to_string(),
            model: model.into().trim().to_string(),
            default_language: language.into().trim().to_string(),
            allow_external_upload,
            timeout_seconds: timeout_seconds.max(5.0),
            credentials,
            #[cfg(test)]
            test_origin: None,
        }
    }

    #[cfg(test)]
    pub(crate) fn with_test_origin(mut self, origin: impl Into<String>) -> Self {
        self.test_origin = Some(origin.into());
        self
    }

    pub fn display_name(&self) -> String {
        format!("Google Gemini ({})", self.model)
    }

    pub fn resolved_url(&self) -> Result<Url, ASRError> {
        let model_ok = !self.model.is_empty()
            && !self.model.contains("..")
            && self
                .model
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'));
        if !ASREngineMode::GoogleGemini.accepts_endpoint(&self.endpoint_template) || !model_ok {
            return Err(ASRError::InvalidEndpoint("Gemini".to_string()));
        }
        let expanded = self.endpoint_template.replace("{model}", &self.model);
        EngineEndpoint::parse_allowed(&expanded)
            .filter(|u| u.scheme() == "https" && !EngineEndpoint::loopback(u))
            .ok_or_else(|| ASRError::InvalidEndpoint("Gemini".to_string()))
    }

    pub async fn check_health(&self) -> EngineHealth {
        if self.resolved_url().is_err() {
            return EngineHealth::new(
                false,
                EngineLocation::Cloud,
                ui_text("地址或模型无效"),
                ui_text("请检查 HTTPS 地址与 Gemini 模型名"),
                None,
                None,
            );
        }
        if !self.allow_external_upload {
            return EngineHealth::new(
                false,
                EngineLocation::Cloud,
                ui_text("外发已锁定"),
                ui_text("请开启「允许向 Google Gemini 上传音频」"),
                None,
                None,
            );
        }
        if !self.credentials.has_primary {
            return EngineHealth::new(
                false,
                EngineLocation::Cloud,
                ui_text("缺少密钥"),
                self.credentials.missing_hint.clone(),
                None,
                None,
            );
        }
        EngineHealth::new(
            true,
            EngineLocation::Cloud,
            ui_text("云端待调用"),
            format!("{} · {}", self.credentials.source_label, self.model),
            None,
            None,
        )
    }

    pub async fn transcribe(
        &self,
        audio_file: &Path,
        _context_hints: &[String],
        language: Option<&str>,
    ) -> Result<ASRResult, ASRError> {
        if !self.allow_external_upload {
            return Err(ASRError::ExternalUploadDisabled);
        }
        let url = self.resolved_url()?;
        #[cfg(test)]
        let (url, no_proxy) = (
            rewrite_to_test_origin(url, self.test_origin.as_deref()),
            self.test_origin.is_some(),
        );
        #[cfg(not(test))]
        let no_proxy = false;

        let Some(ref key) = self.credentials.primary else {
            return Err(ASRError::MissingAPIKey {
                provider: "Google Gemini".to_string(),
                hint: self.credentials.missing_hint.clone(),
            });
        };
        let audio_data = CloudASRSupport::read_audio_data(audio_file)?;
        let (mime, _) = CloudASRSupport::mime_type(audio_file);

        let mut prompt = "按音频原语种逐字转写，混合语言也保持原样，不翻译。保留专有名词，不回答问题，不扩写或添加解释，只输出转写后的纯文本。".to_string();
        let lang = language
            .filter(|l| !l.trim().is_empty())
            .unwrap_or(&self.default_language);
        if !lang.is_empty() {
            prompt.push_str(&format!("\n主要语种提示：{lang}。"));
        }

        let body = json!({
            "contents": [{
                "parts": [
                    { "text": prompt },
                    { "inline_data": {
                        "mime_type": mime,
                        "data": BASE64.encode(&audio_data)
                    }}
                ]
            }],
            "generationConfig": { "temperature": 0.0 }
        });

        let secrets = [key.as_str()];
        let timeout = CloudASRSupport::effective_timeout(self.timeout_seconds, audio_data.len() as u64);
        let client = CloudASRSupport::shared_client(no_proxy)?;
        let req = client
            .post(url)
            .header(reqwest::header::CONTENT_TYPE, "application/json")
            .header(
                HeaderName::from_static("x-goog-api-key"),
                make_header_value(key, &secrets)?,
            )
            .json(&body);

        let (data, _, latency) = CloudASRSupport::perform(req, timeout, &secrets).await?;
        let root: Value = serde_json::from_slice(&data).map_err(|_| ASRError::InvalidResponse)?;
        let parts = root
            .get("candidates")
            .and_then(Value::as_array)
            .and_then(|c| c.first())
            .and_then(|c| c.get("content"))
            .and_then(|c| c.get("parts"))
            .and_then(Value::as_array)
            .ok_or(ASRError::InvalidResponse)?;

        let text: String = parts
            .iter()
            .filter(|p| p.get("thought").and_then(Value::as_bool) != Some(true))
            .filter_map(|p| p.get("text").and_then(Value::as_str))
            .collect();
        let clean = text.trim();
        if clean.is_empty() {
            return Err(ASRError::EmptyTranscript);
        }
        Ok(ASRResult::new(
            clean,
            latency,
            self.display_name(),
            EngineLocation::Cloud,
        ))
    }
}

/// Google Cloud Speech-to-Text v1 (`speech:recognize`) using `x-goog-api-key` header.
#[derive(Clone, Debug)]
pub struct GoogleCloudSTTASRClient {
    pub endpoint: String,
    pub model: String,
    pub default_language: String,
    pub allow_external_upload: bool,
    pub timeout_seconds: f64,
    credentials: ResolvedCloudCredentials,
    #[cfg(test)]
    test_origin: Option<String>,
}

impl GoogleCloudSTTASRClient {
    pub fn new(
        endpoint: impl Into<String>,
        model: impl Into<String>,
        language: impl Into<String>,
        credentials: ResolvedCloudCredentials,
        allow_external_upload: bool,
        timeout_seconds: f64,
    ) -> Self {
        let m = model.into();
        let m_trim = m.trim();
        let l = language.into();
        let l_trim = l.trim();
        Self {
            endpoint: endpoint.into().trim().to_string(),
            model: if m_trim.is_empty() {
                "default".to_string()
            } else {
                m_trim.to_string()
            },
            default_language: if l_trim.is_empty() {
                "cmn-Hans-CN".to_string()
            } else {
                l_trim.to_string()
            },
            allow_external_upload,
            timeout_seconds: timeout_seconds.max(5.0),
            credentials,
            #[cfg(test)]
            test_origin: None,
        }
    }

    #[cfg(test)]
    pub(crate) fn with_test_origin(mut self, origin: impl Into<String>) -> Self {
        self.test_origin = Some(origin.into());
        self
    }

    pub fn display_name(&self) -> String {
        "Google Cloud STT".to_string()
    }

    pub async fn check_health(&self) -> EngineHealth {
        let ok_url =
            CloudASRSupport::validated_https_url(&self.endpoint, ASREngineMode::GoogleCloudSTT)
                .ok()
                .filter(|u| !u.query().unwrap_or("").to_ascii_lowercase().contains("key="));
        if ok_url.is_none() {
            return EngineHealth::new(
                false,
                EngineLocation::Cloud,
                ui_text("地址无效"),
                ui_text("请使用 Google Cloud Speech HTTPS 地址（勿在 URL 中附带 key）"),
                None,
                None,
            );
        }
        if !self.allow_external_upload {
            return EngineHealth::new(
                false,
                EngineLocation::Cloud,
                ui_text("外发已锁定"),
                ui_text("请开启「允许向 Google STT 上传音频」"),
                None,
                None,
            );
        }
        if !self.credentials.has_primary {
            return EngineHealth::new(
                false,
                EngineLocation::Cloud,
                ui_text("缺少密钥"),
                self.credentials.missing_hint.clone(),
                None,
                None,
            );
        }
        EngineHealth::new(
            true,
            EngineLocation::Cloud,
            ui_text("云端待调用"),
            format!("{} · {}", self.credentials.source_label, self.default_language),
            None,
            None,
        )
    }

    pub async fn transcribe(
        &self,
        audio_file: &Path,
        _context_hints: &[String],
        language: Option<&str>,
    ) -> Result<ASRResult, ASRError> {
        if !self.allow_external_upload {
            return Err(ASRError::ExternalUploadDisabled);
        }
        let url =
            CloudASRSupport::validated_https_url(&self.endpoint, ASREngineMode::GoogleCloudSTT)?;
        if url
            .query()
            .is_some_and(|q| q.to_ascii_lowercase().contains("key="))
        {
            return Err(ASRError::InvalidEndpoint(ui_text(
                "不允许在 URL 查询参数中传递 key",
            )));
        }
        #[cfg(test)]
        let (url, no_proxy) = (
            rewrite_to_test_origin(url, self.test_origin.as_deref()),
            self.test_origin.is_some(),
        );
        #[cfg(not(test))]
        let no_proxy = false;

        let Some(ref key) = self.credentials.primary else {
            return Err(ASRError::MissingAPIKey {
                provider: "Google Cloud STT".to_string(),
                hint: self.credentials.missing_hint.clone(),
            });
        };
        let audio_data = CloudASRSupport::read_audio_data(audio_file)?;
        let lang = language
            .filter(|l| !l.trim().is_empty())
            .unwrap_or(&self.default_language);

        let mut config = serde_json::Map::new();
        config.insert("languageCode".to_string(), json!(lang));
        config.insert("enableAutomaticPunctuation".to_string(), json!(true));
        if lang.eq_ignore_ascii_case("cmn-Hans-CN") {
            config.insert("alternativeLanguageCodes".to_string(), json!(["en-US", "ja-JP"]));
        } else if !lang.to_ascii_lowercase().starts_with("en") {
            config.insert("alternativeLanguageCodes".to_string(), json!(["en-US"]));
        }
        if self.model != "default" {
            config.insert("model".to_string(), json!(self.model));
        }
        if let Some(wav) = CloudASRSupport::parse_wav_pcm16(&audio_data) {
            config.insert("encoding".to_string(), json!("LINEAR16"));
            config.insert("sampleRateHertz".to_string(), json!(wav.sample_rate));
            if wav.channels > 1 {
                config.insert("audioChannelCount".to_string(), json!(wav.channels));
            }
        } else {
            let ext = audio_file
                .extension()
                .and_then(|e| e.to_str())
                .map(|s| s.to_ascii_lowercase())
                .unwrap_or_default();
            let enc = match ext.as_str() {
                "flac" => "FLAC",
                "ogg" | "opus" => "OGG_OPUS",
                "mp3" => "MP3",
                _ => "ENCODING_UNSPECIFIED",
            };
            config.insert("encoding".to_string(), json!(enc));
        }

        let body = json!({
            "config": config,
            "audio": { "content": BASE64.encode(&audio_data) }
        });

        let secrets = [key.as_str()];
        let timeout = CloudASRSupport::effective_timeout(self.timeout_seconds, audio_data.len() as u64);
        let client = CloudASRSupport::shared_client(no_proxy)?;
        let req = client
            .post(url)
            .header(reqwest::header::CONTENT_TYPE, "application/json")
            .header(
                HeaderName::from_static("x-goog-api-key"),
                make_header_value(key, &secrets)?,
            )
            .json(&body);

        let (data, _, latency) = CloudASRSupport::perform(req, timeout, &secrets).await?;
        let root: Value = serde_json::from_slice(&data).map_err(|_| ASRError::InvalidResponse)?;
        let Some(obj) = root.as_object() else {
            return Err(ASRError::InvalidResponse);
        };
        let joined: String = obj
            .get("results")
            .and_then(Value::as_array)
            .map(|arr| {
                arr.iter()
                    .filter_map(|res| {
                        res.get("alternatives")
                            .and_then(Value::as_array)
                            .and_then(|a| a.first())
                            .and_then(|a| a.get("transcript"))
                            .and_then(Value::as_str)
                    })
                    .collect()
            })
            .unwrap_or_default();
        let clean = joined.trim();
        if clean.is_empty() {
            return Err(ASRError::EmptyTranscript);
        }
        Ok(ASRResult::new(
            clean,
            latency,
            self.display_name(),
            EngineLocation::Cloud,
        ))
    }
}

/// Deepgram pre-recorded audio transcription (`/v1/listen`).
#[derive(Clone, Debug)]
pub struct DeepgramASRClient {
    pub endpoint: String,
    pub model: String,
    pub default_language: String,
    pub smart_format: bool,
    pub allow_external_upload: bool,
    pub timeout_seconds: f64,
    prefers_simplified: bool,
    credentials: ResolvedCloudCredentials,
    #[cfg(test)]
    test_origin: Option<String>,
}

impl DeepgramASRClient {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        endpoint: impl Into<String>,
        model: impl Into<String>,
        language: impl Into<String>,
        smart_format: bool,
        credentials: ResolvedCloudCredentials,
        allow_external_upload: bool,
        timeout_seconds: f64,
    ) -> Self {
        let m = model.into();
        let m_trim = m.trim();
        let l = language.into();
        let l_trim = l.trim();
        Self {
            endpoint: endpoint.into().trim().to_string(),
            model: if m_trim.is_empty() {
                "nova-3".to_string()
            } else {
                m_trim.to_string()
            },
            default_language: if l_trim.is_empty() {
                "multi".to_string()
            } else {
                l_trim.to_string()
            },
            smart_format,
            allow_external_upload,
            timeout_seconds: timeout_seconds.max(5.0),
            prefers_simplified: crate::i18n::prefers_simplified_chinese(),
            credentials,
            #[cfg(test)]
            test_origin: None,
        }
    }

    #[cfg(test)]
    pub(crate) fn with_test_origin(mut self, origin: impl Into<String>) -> Self {
        self.test_origin = Some(origin.into());
        self
    }

    #[cfg(test)]
    pub(crate) fn preferring_simplified(mut self, on: bool) -> Self {
        self.prefers_simplified = on;
        self
    }

    pub fn display_name(&self) -> String {
        format!("Deepgram ({})", self.model)
    }

    pub fn resolved_url(&self, language: Option<&str>) -> Result<Url, ASRError> {
        self.url(language, true)
    }

    fn url(&self, language: Option<&str>, hinted: bool) -> Result<Url, ASRError> {
        let mut url =
            CloudASRSupport::validated_https_url(&self.endpoint, ASREngineMode::Deepgram)?;
        let existing: std::collections::HashSet<String> =
            url.query_pairs().map(|(k, _)| k.into_owned()).collect();
        {
            let mut pairs = url.query_pairs_mut();
            if !existing.contains("model") && !self.model.is_empty() {
                pairs.append_pair("model", &self.model);
            }
            let lang = language
                .filter(|l| !l.trim().is_empty())
                .unwrap_or(&self.default_language);
            if !existing.contains("language") && !lang.is_empty() {
                pairs.append_pair("language", lang);
            }
            if !existing.contains("smart_format") && self.smart_format {
                pairs.append_pair("smart_format", "true");
            }
        }
        // `multi` alone may write Mandarin in Traditional characters. A hint steers it without shutting out
        // other languages, which `language=zh-CN` would. Only the general Nova-3 model takes these hints.
        let has = |name: &str, values: &[&str]| {
            url.query_pairs().any(|(k, v)| k == name && values.iter().any(|x| v.eq_ignore_ascii_case(x)))
        };
        if hinted
            && self.prefers_simplified
            && !existing.contains("language_hint")
            && has("language", &["multi"])
            && has("model", &["nova-3", "nova-3-general"])
        {
            url.query_pairs_mut().append_pair("language_hint", "zh-CN").append_pair("language_hint", "en");
        }
        if !EngineEndpoint::allowed(&url) {
            return Err(ASRError::InvalidEndpoint(self.endpoint.clone()));
        }
        Ok(url)
    }

    pub async fn check_health(&self) -> EngineHealth {
        if self.resolved_url(None).is_err() {
            return EngineHealth::new(
                false,
                EngineLocation::Cloud,
                ui_text("地址无效"),
                ui_text("请使用 Deepgram HTTPS 接口地址"),
                None,
                None,
            );
        }
        if !self.allow_external_upload {
            return EngineHealth::new(
                false,
                EngineLocation::Cloud,
                ui_text("外发已锁定"),
                ui_text("请开启「允许向 Deepgram 上传音频」"),
                None,
                None,
            );
        }
        if !self.credentials.has_primary {
            return EngineHealth::new(
                false,
                EngineLocation::Cloud,
                ui_text("缺少密钥"),
                self.credentials.missing_hint.clone(),
                None,
                None,
            );
        }
        EngineHealth::new(
            true,
            EngineLocation::Cloud,
            ui_text("云端待调用"),
            format!("{} · {}", self.credentials.source_label, self.model),
            None,
            None,
        )
    }

    pub async fn transcribe(
        &self,
        audio_file: &Path,
        _context_hints: &[String],
        language: Option<&str>,
    ) -> Result<ASRResult, ASRError> {
        if !self.allow_external_upload {
            return Err(ASRError::ExternalUploadDisabled);
        }
        let url = self.url(language, true)?;
        let plain = self.url(language, false)?;
        #[cfg(test)]
        let (url, plain, no_proxy) = (
            rewrite_to_test_origin(url, self.test_origin.as_deref()),
            rewrite_to_test_origin(plain, self.test_origin.as_deref()),
            self.test_origin.is_some(),
        );
        #[cfg(not(test))]
        let no_proxy = false;

        let Some(ref key) = self.credentials.primary else {
            return Err(ASRError::MissingAPIKey {
                provider: "Deepgram".to_string(),
                hint: self.credentials.missing_hint.clone(),
            });
        };
        let audio_data = CloudASRSupport::read_audio_data(audio_file)?;
        let (mime, _) = CloudASRSupport::mime_type(audio_file);

        let secrets = [key.as_str()];
        let timeout = CloudASRSupport::effective_timeout(self.timeout_seconds, audio_data.len() as u64);
        let client = CloudASRSupport::shared_client(no_proxy)?;
        let request = |url: Url, audio: Vec<u8>| -> Result<reqwest::RequestBuilder, ASRError> {
            Ok(client
                .post(url)
                .header(
                    reqwest::header::AUTHORIZATION,
                    make_header_value(&format!("Token {key}"), &secrets)?,
                )
                .header(reqwest::header::CONTENT_TYPE, mime)
                .body(audio))
        };

        let sent = CloudASRSupport::perform(request(url.clone(), audio_data)?, timeout, &secrets).await;
        let (data, _, latency) = match sent {
            // A hint the service refuses must not cost the user the dictation.
            Err(ASRError::ServerError(400, _)) if plain != url => {
                let again = request(plain, CloudASRSupport::read_audio_data(audio_file)?)?;
                CloudASRSupport::perform(again, timeout, &secrets).await?
            }
            other => other?,
        };
        let root: Value = serde_json::from_slice(&data).map_err(|_| ASRError::InvalidResponse)?;
        let transcript = root
            .get("results")
            .and_then(|r| r.get("channels"))
            .and_then(Value::as_array)
            .and_then(|c| c.first())
            .and_then(|c| c.get("alternatives"))
            .and_then(Value::as_array)
            .and_then(|a| a.first())
            .and_then(|a| a.get("transcript"))
            .and_then(Value::as_str)
            .ok_or(ASRError::InvalidResponse)?;
        let clean = transcript.trim();
        if clean.is_empty() {
            return Err(ASRError::EmptyTranscript);
        }
        Ok(ASRResult::new(
            clean,
            latency,
            self.display_name(),
            EngineLocation::Cloud,
        ))
    }
}

/// Guarded OpenAI-compatible audio transcription client (OpenAI, Groq, or custom compatible server).
/// Blocks external uploads unless explicitly consented and never sends API keys over plaintext loopback HTTP.
#[derive(Clone, Debug)]
pub struct OpenAICompatibleASRClient {
    pub endpoint: String,
    pub model: String,
    pub api_key_env_var: String,
    pub allow_external_upload: bool,
    pub timeout_seconds: f64,
    pub provider_title: String,
    pub default_language: Option<String>,
    pub allow_loopback_without_key: bool,
    fixed_provider: Option<ASREngineMode>,
    credentials: Option<ResolvedCloudCredentials>,
}

impl OpenAICompatibleASRClient {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        endpoint: impl Into<String>,
        model: impl Into<String>,
        api_key_env_var: impl Into<String>,
        allow_external_upload: bool,
        timeout_seconds: f64,
        provider_title: impl Into<String>,
        default_language: Option<String>,
        credentials: Option<ResolvedCloudCredentials>,
        allow_loopback_without_key: bool,
        fixed_provider: Option<ASREngineMode>,
    ) -> Self {
        Self {
            endpoint: endpoint.into().trim().to_string(),
            model: model.into().trim().to_string(),
            api_key_env_var: api_key_env_var.into().trim().to_string(),
            allow_external_upload,
            timeout_seconds: timeout_seconds.max(5.0),
            provider_title: provider_title.into(),
            default_language: default_language
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty()),
            allow_loopback_without_key,
            fixed_provider,
            credentials,
        }
    }

    pub fn display_name(&self) -> String {
        if self.model.is_empty() {
            self.provider_title.clone()
        } else {
            format!("{} ({})", self.provider_title, self.model)
        }
    }

    pub fn engine_location(&self) -> EngineLocation {
        if self.allow_loopback_without_key
            && EngineEndpoint::is_literal_loopback(&self.endpoint)
            && Url::parse(&self.endpoint).is_ok_and(|u| EngineEndpoint::loopback(&u))
        {
            EngineLocation::Local
        } else {
            EngineLocation::Cloud
        }
    }

    fn resolve_key(&self) -> (String, bool, String, String, bool) {
        if let Some(ref creds) = self.credentials {
            return (
                creds.primary.clone().unwrap_or_default(),
                creds.has_primary,
                creds.source_label.clone(),
                creds.missing_hint.clone(),
                false,
            );
        }
        let val = std::env::var(&self.api_key_env_var)
            .ok()
            .map(|s| s.trim().to_string())
            .unwrap_or_default();
        let has = !val.is_empty();
        (
            val,
            has,
            ui_text_fmt("环境变量 {0}", &[&self.api_key_env_var]),
            ui_text_fmt("未检测到环境变量 {0}", &[&self.api_key_env_var]),
            true,
        )
    }

    fn validated_url(&self) -> Option<Url> {
        let mode = self
            .fixed_provider
            .unwrap_or(ASREngineMode::OpenAICompatibleCloud);
        if !mode.accepts_endpoint(&self.endpoint) {
            return None;
        }
        let url = EngineEndpoint::parse_config_endpoint(&self.endpoint)?;
        if self.allow_loopback_without_key
            || (!EngineEndpoint::loopback(&url) && url.scheme() == "https")
        {
            Some(url)
        } else {
            None
        }
    }

    pub async fn check_health(&self) -> EngineHealth {
        let Some(url) = self.validated_url() else {
            let hint = if self.allow_loopback_without_key {
                ui_text("请使用 HTTPS 接口地址（或回环 127.0.0.1）")
            } else {
                ui_text("请使用 HTTPS 接口地址")
            };
            return EngineHealth::new(
                false,
                self.engine_location(),
                ui_text("地址无效"),
                hint,
                None,
                None,
            );
        };
        if EngineEndpoint::loopback(&url) && self.allow_loopback_without_key {
            return EngineHealth::new(
                true,
                EngineLocation::Local,
                ui_text("本机兼容待调用"),
                format!(
                    "{} · {}",
                    url.host_str().unwrap_or("127.0.0.1"),
                    self.model
                ),
                None,
                None,
            );
        }
        if !self.allow_external_upload {
            return EngineHealth::new(
                false,
                EngineLocation::Cloud,
                ui_text("外发已锁定"),
                ui_text_fmt("请开启「允许向 {0} 上传音频」", &[&self.provider_title]),
                None,
                None,
            );
        }
        let (_, has_key, source, hint, _) = self.resolve_key();
        if has_key {
            EngineHealth::new(
                true,
                EngineLocation::Cloud,
                ui_text("云端待调用"),
                format!("{source} · {}", self.model),
                None,
                None,
            )
        } else {
            EngineHealth::new(false, EngineLocation::Cloud, ui_text("缺少密钥"), hint, None, None)
        }
    }

    pub async fn transcribe(
        &self,
        audio_file: &Path,
        _context_hints: &[String],
        language: Option<&str>,
    ) -> Result<ASRResult, ASRError> {
        let Some(url) = self.validated_url() else {
            if !self.allow_external_upload {
                return Err(ASRError::ExternalUploadDisabled);
            }
            return Err(ASRError::InvalidEndpoint(self.endpoint.clone()));
        };
        let is_loopback = self.allow_loopback_without_key && EngineEndpoint::loopback(&url);
        if !is_loopback && !self.allow_external_upload {
            return Err(ASRError::ExternalUploadDisabled);
        }

        let mut key = String::new();
        if !is_loopback {
            let (resolved_key, _, _, hint, legacy_env) = self.resolve_key();
            if resolved_key.is_empty() {
                if legacy_env {
                    return Err(ASRError::MissingAPIKeyEnv(self.api_key_env_var.clone()));
                }
                return Err(ASRError::MissingAPIKey {
                    provider: self.provider_title.clone(),
                    hint,
                });
            }
            key = resolved_key;
        }

        let audio_data = CloudASRSupport::read_audio_data(audio_file)?;
        let timeout = CloudASRSupport::effective_timeout(self.timeout_seconds, audio_data.len() as u64);
        let (mime, format) = CloudASRSupport::mime_type(audio_file);
        let safe_filename = format!("audio.{format}");

        let mut form = Form::new().text("model", self.model.clone());
        let effective_lang = language
            .filter(|l| !l.trim().is_empty())
            .or(self.default_language.as_deref());
        if let Some(lang) = effective_lang {
            form = form.text("language", lang.to_string());
        }
        let file_part = Part::bytes(audio_data)
            .file_name(safe_filename)
            .mime_str(mime)
            .map_err(|e| ASRError::ServiceUnavailable(e.to_string()))?;
        form = form.part("file", file_part);

        let secrets_slice: Vec<&str> = if key.is_empty() {
            Vec::new()
        } else {
            vec![key.as_str()]
        };
        let client = CloudASRSupport::shared_client(is_loopback)?;
        let mut req = client.post(url).multipart(form);
        if !key.is_empty() {
            req = req.header(
                reqwest::header::AUTHORIZATION,
                make_header_value(&format!("Bearer {key}"), &secrets_slice)?,
            );
        }

        let (data, _, latency) =
            CloudASRSupport::perform(req, timeout, &secrets_slice).await?;
        let root: Value = serde_json::from_slice(&data).map_err(|_| ASRError::InvalidResponse)?;
        let text = root
            .get("text")
            .and_then(Value::as_str)
            .ok_or(ASRError::InvalidResponse)?;
        let clean = text.trim();
        if clean.is_empty() {
            return Err(ASRError::EmptyTranscript);
        }
        Ok(ASRResult::new(
            clean,
            latency,
            self.display_name(),
            if is_loopback {
                EngineLocation::Local
            } else {
                EngineLocation::Cloud
            },
        ))
    }
}
