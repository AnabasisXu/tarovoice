//! Settings, keys and words. The Mac and Windows apps have pages for these.
use std::io::{IsTerminal, Read};

use qingyu_core::{
    ASREngineMode, CredentialStorageMode, EngineEndpoint, LexiconCategory, LexiconEntry, LexiconStore, LocalQwenASRClient,
    RewriteIntensity, RewritePresetCatalog, RewriteToneStyle,
};
use qingyu_platform::{default_secret_store, is_persistent_store_available, linux_capture};
use serde_json::json;

use super::desktop::Desktop;
use super::{Context, KeySlot};

type Said = Result<String, String>;

const LOCAL_ENGINES: [(&str, &str); 5] = [
    ("sensevoice", LocalQwenASRClient::SENSE_VOICE_ADDRESS),
    ("paraformer", LocalQwenASRClient::PARAFORMER_ADDRESS),
    ("xasr", LocalQwenASRClient::XASR_ADDRESS),
    ("tinyasr", LocalQwenASRClient::TINY_ASR_ADDRESS),
    ("qwen", LocalQwenASRClient::SHARED_ADDRESS),
];

/// `DeepSeek`, `deepseek` and the values printed by serde all name the same thing.
fn named<T: Copy + serde::Serialize>(all: &[T], raw: &str) -> Option<T> {
    all.iter().copied().find(|item| {
        serde_json::to_value(item).ok().and_then(|v| v.as_str().map(|s| s.eq_ignore_ascii_case(raw))).unwrap_or(false)
    })
}

fn switch(raw: &str) -> Result<bool, String> {
    match raw.to_ascii_lowercase().as_str() {
        "on" => Ok(true),
        "off" => Ok(false),
        _ => Err("请写 on 或 off".to_owned()),
    }
}

/// Host the text or the recording goes to. None on this computer.
fn online_host(endpoint: &str) -> Option<String> {
    let url = EngineEndpoint::parse_allowed(endpoint).filter(|url| !EngineEndpoint::loopback(url))?;
    url.host_str().map(str::to_owned)
}

pub fn set(context: &Context, name: &str, value: &str) -> Said {
    let mut store = LexiconStore::open(context.data_dir.clone(), true);
    let said = change(&mut store, name, value.trim())?;
    saved(store.save_settings())?;
    if !name.starts_with("polish") || !store.settings.ai_polish_enabled {
        return Ok(said);
    }
    let pipeline = context.pipeline();
    let missing = if store.settings.rewrite_config(None).model.trim().is_empty() {
        "还没填模型：qingyu-cli config set polish-model 模型名"
    } else if !pipeline.is_rewrite_configured(None, None) {
        "还没有密钥：qingyu-cli key polish"
    } else {
        return Ok(said);
    };
    Ok(format!("{said}\n{missing}"))
}

fn saved(ok: bool) -> Result<(), String> {
    ok.then_some(()).ok_or_else(|| "设置没有保存成功，请检查配置目录能不能写入".to_owned())
}

fn change(store: &mut LexiconStore, name: &str, value: &str) -> Said {
    let settings = &mut store.settings;
    let mode = settings.asr_mode;
    let mut engine = settings.cloud_config(mode);
    let mut polish = settings.rewrite_config(None);
    let cloud = |what: &str| {
        mode.is_cloud().then_some(()).ok_or(format!("现在用的是本机识别，不需要{what}。先用 config set engine 选一个在线服务"))
    };
    let consent = |host: Option<String>| {
        host.map(|host| format!("录音会发到 {host}。同意的话请运行：qingyu-cli config set upload on")).unwrap_or_default()
    };
    match name {
        "engine" => {
            if let Some((name, address)) = LOCAL_ENGINES.iter().find(|(name, _)| name.eq_ignore_ascii_case(value)) {
                settings.asr_mode = ASREngineMode::LocalQwenHTTP;
                settings.local_qwen_url = (*address).to_owned();
                return Ok(format!("识别改用本机的 {name}（{address}），录音不离开这台电脑"));
            }
            let mode = named(&ASREngineMode::CLOUD_PROVIDERS, value)
                .ok_or_else(|| format!("不认识识别服务 {value}。可选 sensevoice|paraformer|xasr|tinyasr|qwen，或 qingyu-cli providers 列出的名称"))?;
            settings.asr_mode = mode;
            let endpoint = settings.cloud_config(mode).endpoint;
            let next = if settings.is_upload_consented(mode) { String::new() } else { consent(online_host(&endpoint)) };
            Ok(format!("识别改用 {}\n{next}", mode.title()).trim_end().to_owned())
        }
        "engine-url" if !mode.is_cloud() => {
            if !mode.accepts_endpoint(value) {
                return Err("本机识别只能填这台电脑的地址，例如 http://127.0.0.1:18413".to_owned());
            }
            settings.set_local_qwen_url(value).map_err(|e| e.to_string())?;
            Ok(format!("识别地址改为 {value}"))
        }
        "engine-url" => {
            if !mode.accepts_endpoint(value) {
                return Err(format!("{} 不能用这个地址", mode.title()));
            }
            let key_stays_behind = mode == ASREngineMode::OpenAICompatibleCloud
                && engine.endpoint != value
                && (!engine.api_key_env_var.is_empty() || !settings.custom_credential_endpoints.is_empty());
            engine.endpoint = value.to_owned();
            settings.set_cloud_config(mode, engine);
            let next = if settings.is_upload_consented(mode) { String::new() } else { consent(online_host(value)) };
            let key = if key_stays_behind { "原来的密钥只用于原来的地址，请重新设置：qingyu-cli key engine，或 config set engine-key-env\n" } else { "" };
            Ok(format!("识别地址改为 {value}\n{key}{next}").trim_end().to_owned())
        }
        "engine-model" => {
            cloud("选模型")?;
            engine.model = value.to_owned();
            settings.set_cloud_config(mode, engine);
            Ok(format!("识别模型改为 {value}"))
        }
        "engine-key-env" => {
            cloud("密钥")?;
            engine.credential_mode = CredentialStorageMode::Environment;
            engine.api_key_env_var = variable(value)?;
            settings.set_cloud_config(mode, engine);
            Ok(environment_note(value))
        }
        "upload" => {
            let on = switch(value)?;
            cloud("同意上传")?;
            settings.set_upload_consent(mode, on);
            if on && !settings.is_upload_consented(mode) {
                return Err("请先用 config set engine-url 填好识别服务的地址".to_owned());
            }
            Ok(if on { format!("已同意把录音发给 {}", mode.title()) } else { format!("不再把录音发给 {}", mode.title()) })
        }
        "polish" => {
            settings.ai_polish_enabled = switch(value)?;
            settings.sync_legacy_rewrite_fields(None);
            if !settings.ai_polish_enabled {
                return Ok("大模型润色已关闭，只用本机规则整理".to_owned());
            }
            Ok(match online_host(&settings.effective_rewrite_endpoint(None, None)) {
                Some(host) => format!("大模型润色已打开，识别出的文字会发到 {host}"),
                None => "大模型润色已打开，用的是这台电脑上的服务".to_owned(),
            })
        }
        "polish-service" => {
            let preset = RewritePresetCatalog::shared().presets.iter().find(|p| p.id.eq_ignore_ascii_case(value)).ok_or_else(|| {
                let all: Vec<&str> = RewritePresetCatalog::shared().presets.iter().map(|p| p.id.as_str()).collect();
                format!("不认识润色服务 {value}（可选: {}）", all.join("|"))
            })?;
            settings.select_rewrite_preset(&preset.id);
            Ok(format!("润色改用 {}", preset.localized_title()))
        }
        "polish-url" => {
            if value.contains(['?', '#', '@']) || EngineEndpoint::parse_allowed(value).is_none() {
                return Err("润色地址要以 https:// 开头，或者是这台电脑的地址，例如 http://127.0.0.1:11434/v1".to_owned());
            }
            polish.endpoint = value.to_owned();
            settings.set_rewrite_config(polish, None);
            Ok(format!("润色地址改为 {value}，实际请求 {}", EngineEndpoint::chat_completions(value)))
        }
        "polish-model" => {
            polish.model = value.to_owned();
            settings.set_rewrite_config(polish, None);
            Ok(format!("润色模型改为 {value}"))
        }
        "polish-key-env" => {
            polish.credential_mode = CredentialStorageMode::Environment;
            polish.api_key_env_var = variable(value)?;
            settings.set_rewrite_config(polish, None);
            Ok(environment_note(value))
        }
        "polish-level" => {
            settings.rewrite_intensity = named(&RewriteIntensity::ALL, value).ok_or("可选 light|natural|concise")?;
            Ok(format!("润色程度改为{}", settings.rewrite_intensity.title()))
        }
        "polish-tone" => {
            settings.rewrite_tone_style = named(&RewriteToneStyle::ALL, value)
                .ok_or("可选 none|warm|counseling|poetic|cold|strict|romantic|humorous")?;
            Ok(format!("润色风格改为{}", settings.rewrite_tone_style.title()))
        }
        other => Err(format!("没有叫 {other} 的设置。运行 qingyu-cli --help 查看全部名称")),
    }
}

/// A key pasted here by mistake would end up in the settings file.
fn variable(raw: &str) -> Result<String, String> {
    let valid = raw.len() <= 64
        && raw.starts_with(|c: char| c.is_ascii_uppercase() || c == '_')
        && raw.chars().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_');
    valid.then(|| raw.to_owned()).ok_or_else(|| "这里填环境变量的名字（大写字母、数字和下划线），不是密钥本身".to_owned())
}

fn environment_note(name: &str) -> String {
    let now = if std::env::var_os(name).is_some_and(|v| !v.is_empty()) { "现在能读到" } else { "现在还读不到" };
    format!("密钥从环境变量 {name} 读取，{now}。用快捷键启动时，变量要写在 ~/.config/environment.d/ 里")
}

pub fn key(context: &Context, slot: KeySlot, delete: bool) -> Said {
    let mut store = LexiconStore::open(context.data_dir.clone(), true);
    let settings = &mut store.settings;
    let mode = settings.asr_mode;
    if slot == KeySlot::Engine && !mode.is_cloud() {
        return Err("现在用的是本机识别，不需要密钥。先用 config set engine 选一个在线服务".to_owned());
    }
    if !is_persistent_store_available() {
        return Err("系统密钥环需要 secret-tool，请先安装（Debian/Ubuntu：libsecret-tools，Fedora/Arch：libsecret）。\n\
                    也可以把密钥放进环境变量：qingyu-cli config set engine-key-env 变量名，或 polish-key-env 变量名"
            .to_owned());
    }
    let secrets = default_secret_store();
    let mut engine = settings.cloud_config(mode);
    let mut polish = settings.rewrite_config(None);
    let service = match slot {
        KeySlot::Engine => mode.title(),
        KeySlot::Polish => settings.active_rewrite_preset().localized_title(),
    };
    if delete {
        match slot {
            KeySlot::Engine => {
                secrets.delete(mode, false)?;
                if mode == ASREngineMode::OpenAICompatibleCloud {
                    settings.clear_custom_credential_endpoint(CredentialStorageMode::Keychain);
                }
            }
            KeySlot::Polish => secrets.delete_llm(&polish.account(&settings.rewrite_preset_id))?,
        }
        saved(store.save_settings())?;
        return Ok(format!("已删除 {service} 的密钥"));
    }
    let value = read_key(&service)?;
    match slot {
        KeySlot::Engine => {
            secrets.set(mode, false, &value)?;
            engine.credential_mode = CredentialStorageMode::Keychain;
            let endpoint = engine.endpoint.clone();
            settings.set_cloud_config(mode, engine);
            if mode == ASREngineMode::OpenAICompatibleCloud {
                settings.bind_custom_credential_endpoint(CredentialStorageMode::Keychain, endpoint);
            }
        }
        KeySlot::Polish => {
            secrets.set_llm(&polish.account(&settings.rewrite_preset_id), &value)?;
            polish.credential_mode = CredentialStorageMode::Keychain;
            settings.set_rewrite_config(polish, None);
        }
    }
    saved(store.save_settings())?;
    Ok(format!("{service} 的密钥已存进系统密钥环"))
}

fn read_key(service: &str) -> Said {
    let mut value = String::new();
    if std::io::stdin().is_terminal() {
        eprint!("粘贴 {service} 的密钥，按回车（不会显示）：");
        let _hidden = Hidden::new();
        std::io::stdin().read_line(&mut value).map_err(|e| e.to_string())?;
        eprintln!();
    } else {
        std::io::stdin().take(8192).read_to_string(&mut value).map_err(|e| e.to_string())?;
    }
    let value = value.trim().to_owned();
    if value.is_empty() || value.contains(char::is_whitespace) {
        return Err("没有读到密钥".to_owned());
    }
    Ok(value)
}

/// Turns off the echo of the terminal, and on again when it goes away.
struct Hidden(Option<libc::termios>);

impl Hidden {
    fn new() -> Self {
        let mut before = std::mem::MaybeUninit::uninit();
        // SAFETY: `tcgetattr` fills the structure when it returns 0.
        let before = unsafe {
            if libc::tcgetattr(libc::STDIN_FILENO, before.as_mut_ptr()) != 0 {
                return Self(None);
            }
            before.assume_init()
        };
        let mut silent = before;
        silent.c_lflag &= !libc::ECHO;
        // SAFETY: both structures came from `tcgetattr` for the same terminal.
        unsafe { libc::tcsetattr(libc::STDIN_FILENO, libc::TCSAFLUSH, &silent) };
        Self(Some(before))
    }
}

impl Drop for Hidden {
    fn drop(&mut self) {
        if let Some(before) = &self.0 {
            // SAFETY: as above.
            unsafe { libc::tcsetattr(libc::STDIN_FILENO, libc::TCSAFLUSH, before) };
        }
    }
}

pub fn show(context: &Context) -> Said {
    let pipeline = context.pipeline();
    let (settings, folder) = {
        let store = pipeline.store().lock().map_err(|_| "设置读取失败")?;
        (store.settings.clone(), store.data_directory.clone())
    };
    let mode = settings.asr_mode;
    let engine = settings.cloud_config(mode);
    let (name, address) = if mode.is_cloud() {
        (mode.as_str(), engine.endpoint.as_str())
    } else {
        let address = settings.local_qwen_url.as_str();
        (LOCAL_ENGINES.iter().find(|(_, a)| *a == address).map_or("local", |(n, _)| n), address)
    };
    let engine_key = mode.is_cloud() && pipeline.resolve_credentials(mode, None, true).has_primary;
    let polish = settings.rewrite_config(None);
    let polish_url = EngineEndpoint::chat_completions(&settings.effective_rewrite_endpoint(None, None));
    let polish_key = pipeline.resolve_llm_credentials(None, None, true).has_key;
    let recorders = linux_capture::installed();
    let desktop = Desktop::detect(false).describe();
    if context.json {
        return Ok(json!({
            "dataDir": folder, "engine": name, "engineURL": address, "engineLocal": !mode.is_cloud(),
            "engineModel": if mode.is_cloud() { engine.model.as_str() } else { "" }, "engineKey": engine_key,
            "upload": settings.is_upload_consented(mode), "polish": settings.ai_polish_enabled,
            "polishService": settings.rewrite_preset_id, "polishURL": polish_url, "polishModel": polish.model,
            "polishKey": polish_key, "polishLevel": settings.rewrite_intensity, "polishTone": settings.rewrite_tone_style,
            "recorders": recorders, "desktop": desktop,
        })
        .to_string());
    }
    let found = |yes: bool| if yes { "有密钥" } else { "没有密钥" };
    let mut lines = vec![format!("识别    {name} · {address}")];
    if mode.is_cloud() {
        let consent = if settings.is_upload_consented(mode) { "已同意上传录音" } else { "还没同意上传录音" };
        lines.push(format!("        {} · {} · {consent}", engine.model, found(engine_key)));
    } else {
        lines.push("        在这台电脑上识别，录音不外传".to_owned());
    }
    if settings.ai_polish_enabled {
        lines.push(format!("润色    {} · {polish_url}", settings.rewrite_preset_id));
        let key = if online_host(&polish_url).is_some() { found(polish_key) } else { "本机服务" };
        lines.push(format!(
            "        {} · {key} · {} · {}",
            if polish.model.is_empty() { "还没填模型" } else { &polish.model },
            settings.rewrite_intensity.title(),
            settings.rewrite_tone_style.title()
        ));
    } else {
        lines.push("润色    关闭，只用本机规则整理".to_owned());
    }
    lines.push(format!("录音    {}", if recorders.is_empty() { "缺少 parec 或 arecord".to_owned() } else { recorders.join("、") }));
    lines.push(format!("桌面    {desktop}"));
    lines.push(format!("密钥环  {}", if is_persistent_store_available() { "secret-tool" } else { "没有 secret-tool，只能用环境变量" }));
    lines.push(format!("目录    {}", folder.display()));
    Ok(lines.join("\n"))
}

pub fn add_word(context: &Context, term: &str, aliases: Vec<String>) -> Said {
    let term = term.trim();
    if term.is_empty() {
        return Err("请写要加的词".to_owned());
    }
    let mut store = LexiconStore::open(context.data_dir.clone(), true);
    let mut entry = LexiconEntry::new(term);
    entry.category = LexiconCategory::Custom;
    entry.aliases = aliases;
    store.upsert_entry(entry);
    saved(store.last_persistence_error.is_none())?;
    Ok(format!("已加进词库：{term}"))
}

pub fn remove_word(context: &Context, term: &str) -> Said {
    let mut store = LexiconStore::open(context.data_dir.clone(), true);
    let term = term.trim();
    let id = store.entries.iter().find(|e| e.term == term).or_else(|| store.entries.iter().find(|e| e.term.eq_ignore_ascii_case(term))).map(|e| e.id);
    let id = id.ok_or_else(|| format!("词库里没有 {term}"))?;
    store.delete_entry(id);
    saved(store.last_persistence_error.is_none())?;
    Ok(format!("已从词库删除：{term}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn store(name: &str) -> LexiconStore {
        let dir = std::env::temp_dir().join(format!("qingyu-settings-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        LexiconStore::open(Some(dir), true)
    }

    #[test]
    fn choosing_an_online_engine_does_not_agree_to_uploads() {
        let mut s = store("engine");
        let said = change(&mut s, "engine", "Groq").unwrap();
        assert!(said.contains("api.groq.com") && said.contains("upload on"), "{said}");
        assert_eq!(s.settings.asr_mode, ASREngineMode::Groq);
        assert!(!s.settings.is_upload_consented(ASREngineMode::Groq));
        change(&mut s, "upload", "on").unwrap();
        assert!(s.settings.is_upload_consented(ASREngineMode::Groq));

        change(&mut s, "engine", "paraformer").unwrap();
        assert_eq!(s.settings.asr_mode, ASREngineMode::LocalQwenHTTP);
        assert_eq!(s.settings.local_qwen_url, LocalQwenASRClient::PARAFORMER_ADDRESS);
        change(&mut s, "engine", "TinyASR").unwrap();
        assert_eq!(s.settings.local_qwen_url, LocalQwenASRClient::TINY_ASR_ADDRESS);
        assert!(change(&mut s, "upload", "on").is_err());
        assert!(change(&mut s, "engine-url", "http://192.168.1.5:18413").is_err());
        assert!(change(&mut s, "engine", "whisper").is_err());
        std::fs::remove_dir_all(&s.data_directory).unwrap();
    }

    #[test]
    fn a_new_address_asks_for_consent_again() {
        let mut s = store("address");
        change(&mut s, "engine", "openAICompatibleCloud").unwrap();
        change(&mut s, "engine-url", "https://speech.example.com/v1/audio/transcriptions").unwrap();
        change(&mut s, "upload", "on").unwrap();
        let said = change(&mut s, "engine-url", "https://other.example.com/v1/audio/transcriptions").unwrap();
        assert!(said.contains("other.example.com") && said.contains("upload on") && !said.contains("密钥"), "{said}");
        assert!(!s.settings.is_upload_consented(ASREngineMode::OpenAICompatibleCloud));
        change(&mut s, "engine-key-env", "SPEECH_KEY").unwrap();
        let said = change(&mut s, "engine-url", "https://speech.example.com/v1/audio/transcriptions").unwrap();
        assert!(said.contains("key engine"), "{said}");
        assert!(s.settings.cloud_config(ASREngineMode::OpenAICompatibleCloud).api_key_env_var.is_empty());
        std::fs::remove_dir_all(&s.data_directory).unwrap();
    }

    #[test]
    fn polish_settings_follow_the_chosen_service() {
        let mut s = store("polish");
        change(&mut s, "polish-service", "custom").unwrap();
        let said = change(&mut s, "polish-url", "http://127.0.0.1:3425/v1").unwrap();
        assert!(said.ends_with("http://127.0.0.1:3425/v1/chat/completions"), "{said}");
        change(&mut s, "polish-model", "small").unwrap();
        assert!(change(&mut s, "polish", "on").unwrap().contains("这台电脑"));
        assert!(s.settings.ai_polish_enabled);
        change(&mut s, "polish-level", "concise").unwrap();
        change(&mut s, "polish-tone", "strict").unwrap();
        assert_eq!(s.settings.rewrite_intensity, RewriteIntensity::Concise);
        assert_eq!(s.settings.rewrite_tone_style, RewriteToneStyle::Strict);
        change(&mut s, "polish-service", "deepseek").unwrap();
        assert!(change(&mut s, "polish", "on").unwrap().contains("api.deepseek.com"));
        for (name, value) in [("polish-service", "nobody"), ("polish-url", "http://example.com/v1"), ("polish", "yes"), ("volume", "3")] {
            assert!(change(&mut s, name, value).is_err(), "{name}");
        }
        std::fs::remove_dir_all(&s.data_directory).unwrap();
    }

    #[test]
    fn a_key_is_never_taken_for_the_name_of_a_variable() {
        let mut s = store("variable");
        change(&mut s, "polish-key-env", "MY_RELAY_KEY").unwrap();
        assert_eq!(s.settings.rewrite_config(None).api_key_env_var, "MY_RELAY_KEY");
        for key in ["sk-abc123", "gsk_live", "1KEY", ""] {
            assert!(change(&mut s, "polish-key-env", key).is_err(), "{key}");
        }
        std::fs::remove_dir_all(&s.data_directory).unwrap();
    }

    #[test]
    fn words_are_added_with_their_misheard_forms_and_removed() {
        let s = store("words");
        let context = Context {
            data_dir: Some(s.data_directory.clone()),
            local_engine: None,
            local_agent: false,
            scene: qingyu_core::SceneMode::General,
            json: false,
        };
        add_word(&context, "云栖木", vec!["云西木".into()]).unwrap();
        let entries = LexiconStore::open(context.data_dir.clone(), true).entries;
        let entry = entries.iter().find(|e| e.term == "云栖木").unwrap();
        assert_eq!(entry.aliases, ["云西木"]);
        assert_eq!(entry.category, LexiconCategory::Custom);
        remove_word(&context, "云栖木").unwrap();
        assert!(remove_word(&context, "云栖木").is_err());
        assert!(add_word(&context, " ", Vec::new()).is_err());
        std::fs::remove_dir_all(&s.data_directory).unwrap();
    }
}
