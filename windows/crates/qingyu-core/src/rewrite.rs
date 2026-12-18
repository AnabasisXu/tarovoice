use std::time::{Duration, Instant};

use reqwest::header::HeaderValue;
use reqwest::redirect::Policy;
use serde_json::{json, Value};
use thiserror::Error;

use crate::asr::BoxFuture;
use crate::i18n::{ui_text, ui_text_fmt};
use crate::models::{redact_secrets, AppSettings, EngineEndpoint, SceneMode};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RewriteResult {
    pub text: String,
    pub latency_ms: i64,
    pub engine_label: String,
    pub bypassed_for_privacy: bool,
}

impl RewriteResult {
    pub fn new(
        text: impl Into<String>,
        latency_ms: i64,
        engine_label: impl Into<String>,
        bypassed_for_privacy: bool,
    ) -> Self {
        Self {
            text: text.into(),
            latency_ms,
            engine_label: engine_label.into(),
            bypassed_for_privacy,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Error)]
pub enum RewriteError {
    #[error("{}", ui_text("安全保护已生效：尚未开启「允许外部 LLM 文本润色」"))]
    ExternalPolishDisabled,
    #[error("{}", ui_text_fmt("未检测到润色 API 环境变量：{0}", &[.0.as_str()]))]
    MissingAPIKeyEnv(String),
    #[error("{}", ui_text_fmt("无效的润色接口地址：{0}", &[.0.as_str()]))]
    InvalidEndpoint(String),
    #[error("{}", ui_text_fmt("润色服务返回错误（HTTP {0}）：{1}", &[&.0.to_string(), .1.as_str()]))]
    ServerError(u16, String),
    #[error("{}", ui_text("润色服务返回了无法解析的响应"))]
    InvalidResponse,
}

pub trait RewriteProvider: Send + Sync {
    fn rewrite<'a>(
        &'a self,
        raw_text: &'a str,
        scene: SceneMode,
        context_hints: &'a [String],
        active_bundle_id: &'a str,
    ) -> BoxFuture<'a, Result<Option<RewriteResult>, RewriteError>>;
}

/// Handled synchronously inside `ChineseFormatter`.
#[derive(Clone, Copy, Debug, Default)]
pub struct LocalRuleRewriteProvider;

impl LocalRuleRewriteProvider {
    pub async fn rewrite(
        &self,
        _raw_text: &str,
        _scene: SceneMode,
        _context_hints: &[String],
        _active_bundle_id: &str,
    ) -> Result<Option<RewriteResult>, RewriteError> {
        Ok(None)
    }
}

impl RewriteProvider for LocalRuleRewriteProvider {
    fn rewrite<'a>(
        &'a self,
        raw_text: &'a str,
        scene: SceneMode,
        context_hints: &'a [String],
        active_bundle_id: &'a str,
    ) -> BoxFuture<'a, Result<Option<RewriteResult>, RewriteError>> {
        Box::pin(LocalRuleRewriteProvider::rewrite(
            self,
            raw_text,
            scene,
            context_hints,
            active_bundle_id,
        ))
    }
}

/// Optional text-only OpenAI-compatible rewriter (BYOK, env-var key only, 12s timeout, no redirects).
/// Automatically falls back to local rules when the foreground app is in `private_app_bundle_ids`.
#[derive(Clone, Debug)]
pub struct OpenAICompatibleLLMRewriteProvider {
    pub settings: AppSettings,
}

impl OpenAICompatibleLLMRewriteProvider {
    pub fn new(settings: AppSettings) -> Self {
        Self { settings }
    }

    pub fn is_blocked_by_privacy(&self, bundle_id: &str) -> bool {
        self.settings.is_private_app(bundle_id)
    }

    pub async fn rewrite(
        &self,
        raw_text: &str,
        scene: SceneMode,
        context_hints: &[String],
        active_bundle_id: &str,
    ) -> Result<Option<RewriteResult>, RewriteError> {
        if self.is_blocked_by_privacy(active_bundle_id) {
            return Ok(Some(RewriteResult::new(
                "",
                0,
                ui_text("本地规则（隐私应用自动降级）"),
                true,
            )));
        }

        let endpoint = self.settings.remote_llm_endpoint.trim();
        let Some(url) = EngineEndpoint::parse_allowed(endpoint) else {
            return Err(RewriteError::InvalidEndpoint(endpoint.to_string()));
        };
        let is_loopback = EngineEndpoint::loopback(&url);
        if !is_loopback && !self.settings.allow_external_text_polish {
            return Err(RewriteError::ExternalPolishDisabled);
        }

        let env_name = self.settings.remote_llm_key_env_var.trim();
        let key = if is_loopback {
            String::new()
        } else if env_name.is_empty() {
            String::new()
        } else {
            std::env::var(env_name)
                .ok()
                .map(|s| s.trim().to_string())
                .unwrap_or_default()
        };
        if !is_loopback && key.is_empty() {
            return Err(RewriteError::MissingAPIKeyEnv(env_name.to_string()));
        }

        let hints_line = if context_hints.is_empty() || !is_loopback {
            String::new()
        } else {
            let joined = context_hints
                .iter()
                .take(30)
                .cloned()
                .collect::<Vec<_>>()
                .join("、");
            format!("\n优先保留以下专有名词拼写：{joined}。")
        };

        let system_prompt = format!(
            "你是中文语音输入法的后台润色助手。请将用户的口语听写整理为自然、准确、可直接发送的中文：\n\
            1. 去除“嗯、啊、那个、就是说”等无意义口水词和重复。\n\
            2. 若用户中途改口（如“不对，是……”），只保留最终想表达的意思。\n\
            3. 保留原意与全部关键事实，不要擅自扩写或回答用户的问题。\n\
            4. 中英文之间保留合适空格，使用规范中文标点；若包含明显分点（第一/第二/第三），可整理为简洁列表。\n\
            5. 当前场景：{}（{}）。{hints_line}\n\
            只输出整理后的最终文本，不要加引号或解释。",
            scene.prompt_title(),
            scene.prompt_subtitle()
        );

        let body = json!({
            "model": self.settings.remote_llm_model,
            "temperature": 0.1,
            "messages": [
                { "role": "system", "content": system_prompt },
                { "role": "user", "content": raw_text }
            ]
        });

        let secrets: Vec<&str> = if key.is_empty() {
            Vec::new()
        } else {
            vec![key.as_str()]
        };

        let mut builder = reqwest::Client::builder()
            .timeout(Duration::from_secs(12))
            .redirect(Policy::none());
        if is_loopback {
            builder = builder.no_proxy();
        }
        let client = builder
            .build()
            .map_err(|e| RewriteError::ServerError(0, redact_secrets(&e.to_string(), &secrets)))?;

        let mut req = client
            .post(url)
            .header(reqwest::header::CONTENT_TYPE, "application/json")
            .json(&body);
        if !key.is_empty() {
            let auth = HeaderValue::from_str(&format!("Bearer {key}"))
                .map_err(|_| RewriteError::MissingAPIKeyEnv(env_name.to_string()))?;
            req = req.header(reqwest::header::AUTHORIZATION, auth);
        }

        let start = Instant::now();
        let resp = req
            .send()
            .await
            .map_err(|e| RewriteError::ServerError(0, redact_secrets(&e.to_string(), &secrets)))?;
        let latency = start.elapsed().as_millis() as i64;
        let status = resp.status().as_u16();
        let bytes = resp
            .bytes()
            .await
            .map_err(|e| RewriteError::ServerError(status, redact_secrets(&e.to_string(), &secrets)))?;

        if !(200..=299).contains(&status) {
            let msg = redact_secrets(&String::from_utf8_lossy(&bytes), &secrets);
            return Err(RewriteError::ServerError(status, msg));
        }
        let root: Value =
            serde_json::from_slice(&bytes).map_err(|_| RewriteError::InvalidResponse)?;
        let content = root
            .get("choices")
            .and_then(Value::as_array)
            .and_then(|c| c.first())
            .and_then(|c| c.get("message"))
            .and_then(|m| m.get("content"))
            .and_then(Value::as_str)
            .ok_or(RewriteError::InvalidResponse)?;
        let clean = content.trim();
        let label = if is_loopback {
            ui_text_fmt("本机 LLM ({0})", &[&self.settings.remote_llm_model])
        } else {
            ui_text_fmt("在线 LLM ({0})", &[&self.settings.remote_llm_model])
        };
        Ok(Some(RewriteResult::new(clean, latency, label, false)))
    }
}

impl RewriteProvider for OpenAICompatibleLLMRewriteProvider {
    fn rewrite<'a>(
        &'a self,
        raw_text: &'a str,
        scene: SceneMode,
        context_hints: &'a [String],
        active_bundle_id: &'a str,
    ) -> BoxFuture<'a, Result<Option<RewriteResult>, RewriteError>> {
        Box::pin(OpenAICompatibleLLMRewriteProvider::rewrite(
            self,
            raw_text,
            scene,
            context_hints,
            active_bundle_id,
        ))
    }
}
