use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use chrono::Utc;
use uuid::Uuid;

use crate::asr::{ASRClient, ASRClientFactory};
use crate::focus_guard::FocusTarget;
use crate::formatter::ChineseFormatter;
use crate::i18n::{ui_text, ui_text_fmt};
use crate::models::{
    ASREngineMode, ASRError, AssociationItem, CandidateSession, CandidateStyle, CloudASRConfig,
    CredentialStorageMode, EngineEndpoint, EngineLocation, InMemorySecretStore,
    ResolvedCloudCredentials, RewriteEngineMode, SceneMode, SecretStore, VolcengineAuthMode,
};
use crate::rewrite::OpenAICompatibleLLMRewriteProvider;
use crate::scene::AppSceneDetector;
use crate::store::LexiconStore;

#[derive(Clone, Debug)]
pub struct ProcessTextRequest {
    pub raw_text: String,
    pub audio_duration_ms: i64,
    pub asr_latency_ms: i64,
    pub asr_engine_label: String,
    pub engine_location: EngineLocation,
    pub active_app_name: String,
    pub active_bundle_id: String,
    pub target: Option<FocusTarget>,
    pub scene_override: Option<SceneMode>,
    pub local_rules_only: bool,
}

impl ProcessTextRequest {
    pub fn new(raw_text: impl Into<String>) -> Self {
        Self {
            raw_text: raw_text.into(),
            audio_duration_ms: 0,
            asr_latency_ms: 0,
            asr_engine_label: ui_text("本地模拟"),
            engine_location: EngineLocation::Simulated,
            active_app_name: ui_text("沙盒试写区"),
            active_bundle_id: "local.qingyu.sandbox".to_string(),
            target: None,
            scene_override: None,
            local_rules_only: false,
        }
    }
}

#[derive(Clone, Debug)]
pub struct TranscribeRequest<'a> {
    pub audio_file: &'a Path,
    pub audio_duration_ms: i64,
    pub active_app_name: String,
    pub active_bundle_id: String,
    pub target: Option<FocusTarget>,
    pub scene_override: Option<SceneMode>,
}

impl<'a> TranscribeRequest<'a> {
    pub fn new(audio_file: &'a Path) -> Self {
        Self {
            audio_file,
            audio_duration_ms: 0,
            active_app_name: ui_text("沙盒试写区"),
            active_bundle_id: "local.qingyu.sandbox".to_string(),
            target: None,
            scene_override: None,
        }
    }
}

pub struct DictationPipeline {
    store: Arc<Mutex<LexiconStore>>,
    keychain_store: Option<Arc<dyn SecretStore>>,
    session_store: Arc<InMemorySecretStore>,
    local_agent_enabled: AtomicBool,
}

impl DictationPipeline {
    pub fn new(
        store: Arc<Mutex<LexiconStore>>,
        keychain_store: Option<Arc<dyn SecretStore>>,
    ) -> Self {
        Self {
            store,
            keychain_store,
            session_store: Arc::new(InMemorySecretStore::new()),
            local_agent_enabled: AtomicBool::new(false),
        }
    }

    pub fn store(&self) -> &Arc<Mutex<LexiconStore>> {
        &self.store
    }

    pub fn session_store(&self) -> &Arc<InMemorySecretStore> {
        &self.session_store
    }

    pub fn keychain_store(&self) -> Option<&Arc<dyn SecretStore>> {
        self.keychain_store.as_ref()
    }

    pub fn local_agent_enabled(&self) -> bool {
        self.local_agent_enabled.load(Ordering::Relaxed)
    }

    pub fn set_local_agent_enabled(&self, enabled: bool) {
        self.local_agent_enabled.store(enabled, Ordering::Relaxed);
    }

    pub fn is_private_app(&self, bundle_id: &str) -> bool {
        let guard = self.store.lock().expect("store lock");
        guard.settings.is_private_app(bundle_id)
    }

    pub fn resolve_credentials(
        &self,
        mode: ASREngineMode,
        config_override: Option<&CloudASRConfig>,
        metadata_only: bool,
    ) -> ResolvedCloudCredentials {
        let (cfg, matches_endpoint) = {
            let guard = self.store.lock().expect("store lock");
            let cfg = config_override
                .cloned()
                .unwrap_or_else(|| guard.settings.cloud_config(mode));
            let matches = guard.settings.credential_matches_endpoint(mode, &cfg);
            (cfg, matches)
        };
        if !matches_endpoint {
            return ResolvedCloudCredentials::missing(ui_text("请为当前自定义接口单独保存密钥"));
        }
        let needs_pair =
            mode == ASREngineMode::VolcengineDoubao && cfg.volc_auth_mode == VolcengineAuthMode::AppKeyPair;
        match cfg.credential_mode {
            CredentialStorageMode::Environment => {
                let p_name = cfg.api_key_env_var.trim();
                let s_name = cfg.secondary_key_env_var.trim();
                let p = if p_name.is_empty() {
                    None
                } else {
                    std::env::var(p_name).ok()
                };
                let s = if !needs_pair || s_name.is_empty() {
                    None
                } else {
                    std::env::var(s_name).ok()
                };
                let has_p = p.as_deref().is_some_and(|v| !v.trim().is_empty());
                let has_s = s.as_deref().is_some_and(|v| !v.trim().is_empty());
                ResolvedCloudCredentials::new(
                    if metadata_only { None } else { p },
                    if metadata_only { None } else { s },
                    Some(has_p),
                    Some(has_s),
                    if p_name.is_empty() {
                        ui_text("环境变量")
                    } else {
                        ui_text_fmt("环境变量 {0}", &[p_name])
                    },
                    if p_name.is_empty() {
                        ui_text("请填写环境变量名")
                    } else {
                        ui_text_fmt("未检测到环境变量 {0}", &[p_name])
                    },
                )
            }
            CredentialStorageMode::SessionOnly => {
                let has_p = self.session_store.has(mode, false);
                let has_s = needs_pair && self.session_store.has(mode, true);
                if metadata_only {
                    return ResolvedCloudCredentials::new(
                        None,
                        None,
                        Some(has_p),
                        Some(has_s),
                        cfg.credential_mode.title(),
                        ui_text("请在「识别与润色」中粘贴并保存 API Key"),
                    );
                }
                ResolvedCloudCredentials::new(
                    self.session_store.get(mode, false),
                    if needs_pair {
                        self.session_store.get(mode, true)
                    } else {
                        None
                    },
                    None,
                    None,
                    cfg.credential_mode.title(),
                    ui_text("请在「识别与润色」中粘贴并保存 API Key"),
                )
            }
            CredentialStorageMode::Keychain => {
                let Some(ref backend) = self.keychain_store else {
                    if metadata_only {
                        return ResolvedCloudCredentials::default();
                    }
                    let fallback_env = if cfg.api_key_env_var.is_empty() {
                        ui_text("对应 API Key")
                    } else {
                        cfg.api_key_env_var.clone()
                    };
                    return ResolvedCloudCredentials::new(
                        None,
                        None,
                        Some(false),
                        Some(false),
                        cfg.credential_mode.title(),
                        ui_text_fmt(
                            "当前环境无法读取应用密钥库，请在设置中切换为环境变量 {0}",
                            &[&fallback_env],
                        ),
                    );
                };
                if metadata_only {
                    return ResolvedCloudCredentials::new(
                        None,
                        None,
                        Some(backend.has(mode, false)),
                        Some(needs_pair && backend.has(mode, true)),
                        cfg.credential_mode.title(),
                        ui_text("请在「识别与润色」中粘贴并保存 API Key"),
                    );
                }
                ResolvedCloudCredentials::new(
                    backend.get(mode, false),
                    if needs_pair {
                        backend.get(mode, true)
                    } else {
                        None
                    },
                    None,
                    None,
                    cfg.credential_mode.title(),
                    ui_text("请在「识别与润色」中粘贴并保存 API Key"),
                )
            }
        }
    }

    pub fn make_asr_client(
        &self,
        bundle_id: Option<&str>,
        mode_override: Option<ASREngineMode>,
        metadata_only: bool,
    ) -> ASRClient {
        let settings = self.store.lock().expect("store lock").settings.clone();
        let is_private = bundle_id.is_some_and(|b| settings.is_private_app(b));
        let mode = if is_private {
            ASREngineMode::LocalQwenHTTP
        } else {
            mode_override.unwrap_or(settings.asr_mode)
        };
        let agent = self.local_agent_enabled();
        if mode == ASREngineMode::LocalQwenHTTP {
            return ASRClientFactory::build(
                &settings,
                mode,
                ResolvedCloudCredentials::default(),
                agent,
            );
        }
        let cfg = settings.cloud_config(mode);
        let allowed = settings.is_upload_consented(mode);
        let local_custom = mode == ASREngineMode::OpenAICompatibleCloud
            && EngineEndpoint::parse_config_endpoint(&cfg.endpoint)
                .is_some_and(|u| EngineEndpoint::loopback(&u));
        let creds = if allowed && mode.accepts_endpoint(&cfg.endpoint) && !local_custom {
            self.resolve_credentials(mode, Some(&cfg), metadata_only)
        } else {
            ResolvedCloudCredentials::default()
        };
        ASRClientFactory::build(&settings, mode, creds, agent)
    }

    /// Transcribes `req.audio_file` with the resolved ASR engine, enforcing privacy-app
    /// local fallback and restricting `context_hints` strictly to `LocalQwenHTTP`.
    pub async fn transcribe_and_process(
        &self,
        req: TranscribeRequest<'_>,
    ) -> Result<CandidateSession, ASRError> {
        let effective_bundle_id = req
            .target
            .as_ref()
            .map(|t| t.bundle_id.as_str())
            .unwrap_or(&req.active_bundle_id)
            .to_string();
        let client = self.make_asr_client(Some(&effective_bundle_id), None, false);
        let (initial_settings, hints) = {
            let guard = self.store.lock().expect("store lock");
            let hints = if client.is_local_qwen() {
                guard.context_hints(40)
            } else {
                Vec::new()
            };
            (guard.settings.clone(), hints)
        };
        let lang = if client.is_local_qwen() {
            Some("zh")
        } else {
            None
        };
        let asr = client.transcribe(req.audio_file, &hints, lang).await?;
        let settings_changed = {
            let guard = self.store.lock().expect("store lock");
            guard.settings != initial_settings
        };
        Ok(self
            .process_text(ProcessTextRequest {
                raw_text: asr.text,
                audio_duration_ms: req.audio_duration_ms,
                asr_latency_ms: asr.latency_ms,
                asr_engine_label: asr.engine_label,
                engine_location: asr.location,
                active_app_name: req.active_app_name,
                active_bundle_id: effective_bundle_id,
                target: req.target,
                scene_override: req.scene_override,
                local_rules_only: settings_changed,
            })
            .await)
    }

    pub async fn process_text(&self, req: ProcessTextRequest) -> CandidateSession {
        let active_bundle_id = req
            .target
            .as_ref()
            .map(|t| t.bundle_id.clone())
            .unwrap_or(req.active_bundle_id);
        let settings = self.store.lock().expect("store lock").settings.clone();
        let requested_scene = req.scene_override.unwrap_or(settings.default_scene);
        let effective_scene = if requested_scene == SceneMode::Auto {
            AppSceneDetector::detect(&active_bundle_id, &req.active_app_name)
        } else {
            requested_scene
        };
        let private_app = settings.is_private_app(&active_bundle_id);

        let start = Instant::now();
        let mut external_text: Option<String> = None;
        let mut rewrite_label = ui_text("本地安全规则");

        if !req.local_rules_only
            && !private_app
            && settings.rewrite_mode == RewriteEngineMode::OpenAICompatibleLLM
        {
            let rewriter = OpenAICompatibleLLMRewriteProvider::new(settings.clone());
            match rewriter
                .rewrite(&req.raw_text, effective_scene, &[], &active_bundle_id)
                .await
            {
                Ok(Some(res)) => {
                    if res.bypassed_for_privacy {
                        rewrite_label = res.engine_label;
                    } else if !res.text.is_empty() {
                        external_text = Some(res.text);
                        rewrite_label = res.engine_label;
                    }
                }
                Ok(None) => {}
                Err(_) => {
                    rewrite_label = ui_text("本地规则（外置润色降级）");
                }
            }
        }

        let (entries, rules, history) = {
            let guard = self.store.lock().expect("store lock");
            (
                guard.entries.clone(),
                guard.associations.clone(),
                if private_app {
                    Vec::new()
                } else {
                    guard.history.clone()
                },
            )
        };

        let raw_clone = req.raw_text.clone();
        let settings_clone = settings.clone();
        let ext_clone = external_text.clone();
        let (formatted, associations) = tokio::task::spawn_blocking(move || {
            let formatted = ChineseFormatter::format(
                &raw_clone,
                effective_scene,
                &settings_clone,
                &entries,
                ext_clone.as_deref(),
            );
            let associations = if settings_clone.enable_associations {
                ChineseFormatter::predict_associations(
                    &formatted.primary_text,
                    &rules,
                    &entries,
                    &history,
                    settings_clone.max_associations,
                )
            } else {
                Vec::new()
            };
            (formatted, associations)
        })
        .await
        .expect("formatter task");

        let polish_ms = (start.elapsed().as_millis() as i64).max(1);
        let selected_index = formatted
            .recommended_index
            .min(formatted.candidates.len().saturating_sub(1));
        let primary_style = formatted
            .candidates
            .first()
            .map(|c| c.style)
            .unwrap_or(if formatted.primary_text.is_empty() {
                CandidateStyle::Raw
            } else {
                formatted.primary_style
            });

        CandidateSession {
            id: Uuid::new_v4(),
            raw_text: req.raw_text,
            edited_text: formatted.primary_text,
            primary_style,
            has_manual_edits: false,
            audio_duration_ms: req.audio_duration_ms,
            asr_latency_ms: req.asr_latency_ms,
            polish_latency_ms: polish_ms,
            scene: effective_scene,
            active_app_name: req.active_app_name,
            active_bundle_id,
            target: req.target,
            is_private_app: private_app,
            candidates: formatted.candidates,
            edits: formatted.edits,
            diff_segments: formatted.diff_segments,
            applied_replacements: formatted.applied_replacements,
            corrections: formatted.corrections,
            associations,
            selected_index,
            asr_engine_label: req.asr_engine_label,
            engine_location: req.engine_location,
            rewrite_engine_label: rewrite_label,
            created_at: Utc::now(),
        }
    }

    pub async fn rebuild_session(
        &self,
        session: &CandidateSession,
        new_scene: SceneMode,
    ) -> CandidateSession {
        self.process_text(ProcessTextRequest {
            raw_text: session.raw_text.clone(),
            audio_duration_ms: session.audio_duration_ms,
            asr_latency_ms: session.asr_latency_ms,
            asr_engine_label: session.asr_engine_label.clone(),
            engine_location: session.engine_location,
            active_app_name: session.active_app_name.clone(),
            active_bundle_id: session.active_bundle_id.clone(),
            target: session.target.clone(),
            scene_override: Some(new_scene),
            local_rules_only: false,
        })
        .await
    }

    pub fn suggest_associations(&self, text: &str, is_private_app: bool) -> Vec<AssociationItem> {
        let guard = self.store.lock().expect("store lock");
        if !guard.settings.enable_associations {
            return Vec::new();
        }
        let history = if is_private_app {
            &[][..]
        } else {
            guard.history.as_slice()
        };
        ChineseFormatter::predict_associations(
            text,
            &guard.associations,
            &guard.entries,
            history,
            guard.settings.max_associations,
        )
    }
}
