#[cfg(unix)]
mod linux;

use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::{Arc, Mutex};

use qingyu_core::{
    ASREngineMode, CandidateSession, ChineseFormatter, DictationPipeline, LexiconStore,
    LocalQwenASRClient, ProcessTextRequest, SceneMode, TranscribeRequest,
};
use qingyu_platform::{default_secret_store, is_persistent_store_available};
use serde_json::{json, Value};

const VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Debug, PartialEq, Eq)]
enum Command {
    Help,
    Version,
    Providers,
    Health,
    Format { text: String },
    Transcribe { path: String },
    Search { query: String },
    Conflicts,
    StopLocalService,
    Predict { text: String },
    #[cfg(unix)]
    Linux(linux::LinuxCommand),
}

#[derive(Debug, PartialEq, Eq)]
struct ParsedArgs {
    command: Command,
    data_dir: Option<PathBuf>,
    local_agent: bool,
    local_engine: Option<&'static str>,
    scene: SceneMode,
    json: bool,
}

fn parse_scene(raw: &str) -> Result<SceneMode, String> {
    match raw.trim() {
        "auto" => Ok(SceneMode::Auto),
        "general" => Ok(SceneMode::General),
        "chat" => Ok(SceneMode::Chat),
        "coding" => Ok(SceneMode::Coding),
        "email" => Ok(SceneMode::Email),
        "notes" => Ok(SceneMode::Notes),
        other => Err(format!(
            "未知场景: {other}（可选: auto|general|chat|coding|email|notes）"
        )),
    }
}

fn parse_args<I, S>(iter: I) -> Result<ParsedArgs, String>
where
    I: IntoIterator<Item = S>,
    S: Into<String>,
{
    let raw: Vec<String> = iter.into_iter().map(Into::into).collect();
    let mut args = ParsedArgs {
        command: Command::Help,
        data_dir: None,
        local_agent: false,
        local_engine: None,
        scene: SceneMode::General,
        json: false,
    };
    let mut positionals: Vec<String> = Vec::new();
    #[cfg(unix)]
    let mut options = linux::Options::default();

    let mut i = 0;
    while i < raw.len() {
        match raw[i].as_str() {
            "--help" | "-h" => return Ok(ParsedArgs { command: Command::Help, ..args }),
            "--version" | "-V" => return Ok(ParsedArgs { command: Command::Version, ..args }),
            "--json" => args.json = true,
            "--local-agent" => args.local_agent = true,
            "--local-engine" => {
                i += 1;
                args.local_engine = Some(match raw.get(i).map(|v| v.to_ascii_lowercase()).as_deref() {
                    Some("xasr") => LocalQwenASRClient::XASR_ADDRESS,
                    Some("sensevoice") => LocalQwenASRClient::SENSE_VOICE_ADDRESS,
                    Some("paraformer") => LocalQwenASRClient::PARAFORMER_ADDRESS,
                    Some("tinyasr") => LocalQwenASRClient::TINY_ASR_ADDRESS,
                    Some("qwen") => LocalQwenASRClient::SHARED_ADDRESS,
                    _ => return Err("请指定 --local-engine qwen|sensevoice|paraformer|xasr|tinyasr".into()),
                });
            }
            "--data-dir" => {
                i += 1;
                let val = raw
                    .get(i)
                    .ok_or_else(|| "缺少 --data-dir 的目录参数".to_string())?;
                args.data_dir = Some(PathBuf::from(val));
            }
            "--scene" => {
                i += 1;
                let val = raw
                    .get(i)
                    .ok_or_else(|| "缺少 --scene 的场景参数".to_string())?;
                args.scene = parse_scene(val)?;
            }
            "--" => {
                positionals.extend(raw[i + 1..].iter().cloned());
                break;
            }
            other if other.starts_with("--scene=") => {
                args.scene = parse_scene(&other["--scene=".len()..])?;
            }
            other if other.starts_with("--data-dir=") => {
                args.data_dir = Some(PathBuf::from(&other["--data-dir=".len()..]));
            }
            #[cfg(unix)]
            other if options.take(other, || {
                i += 1;
                raw.get(i)
            })? => {}
            other if other.starts_with('-') => {
                return Err(format!("未知参数: {other}"));
            }
            other => positionals.push(other.to_string()),
        }
        i += 1;
    }

    #[cfg(unix)]
    if let Some(command) = options.finish(&positionals)? {
        return Ok(ParsedArgs { command: Command::Linux(command), ..args });
    }
    let Some(cmd) = positionals.first().map(String::as_str) else {
        return Ok(args);
    };

    let command = match cmd {
        "providers" => Command::Providers,
        "health" => Command::Health,
        "format" => {
            let text = positionals
                .get(1)
                .cloned()
                .ok_or_else(|| "缺少文本参数".to_string())?;
            Command::Format { text }
        }
        "transcribe" => {
            let path = positionals
                .get(1)
                .cloned()
                .ok_or_else(|| "缺少音频路径参数".to_string())?;
            Command::Transcribe { path }
        }
        "search" => Command::Search {
            query: positionals.get(1).cloned().unwrap_or_default(),
        },
        "conflicts" => Command::Conflicts,
        "stop-local-service" => Command::StopLocalService,
        "predict" => Command::Predict {
            text: positionals.get(1).cloned().unwrap_or_default(),
        },
        other => return Err(format!("未知命令: {other}")),
    };

    Ok(ParsedArgs { command, ..args })
}

fn usage_text() -> &'static str {
    "\
清语输入法 CLI (qingyu-cli)
用法:
  qingyu-cli providers [--json]
  qingyu-cli health [--json] [--local-agent]
  qingyu-cli format \"<听写文本>\" [--scene auto|general|chat|coding|email|notes] [--json]
  qingyu-cli transcribe /path/to/audio.wav [--scene auto|general|chat|coding|email|notes] [--json]
  qingyu-cli search \"<词条或拼音>\"
  qingyu-cli conflicts [--json]
  qingyu-cli predict \"<上文>\"
  qingyu-cli stop-local-service   停止清语的本机识别常驻服务
可选参数:
  --data-dir <目录>   指定独立词库与配置目录
  --local-engine qwen|sensevoice|paraformer|xasr|tinyasr  仅对本次 health 或 transcribe 生效
  --local-agent       本机默认地址不可用时检测清语常驻服务
  -h, --help          显示帮助信息
  -V, --version       显示版本号"
}

fn print_json(value: &Value) {
    if let Ok(text) = serde_json::to_string(value) {
        println!("{text}");
    }
}

fn session_to_json(s: &CandidateSession) -> Value {
    let applied: Vec<Value> = s
        .applied_edits()
        .into_iter()
        .map(|e| {
            json!({
                "id": e.id,
                "kind": e.kind,
                "risk": e.risk,
                "original": e.original,
                "replacement": e.replacement,
                "reason": e.reason,
            })
        })
        .collect();
    let suggested: Vec<Value> = s
        .suggested_edits()
        .into_iter()
        .map(|e| {
            json!({
                "id": e.id,
                "kind": e.kind,
                "risk": e.risk,
                "original": e.original,
                "replacement": e.replacement,
                "reason": e.reason,
                "protectionNote": e.protection_note.as_deref().unwrap_or(""),
            })
        })
        .collect();
    json!({
        "ok": true,
        "engine": s.asr_engine_label,
        "location": s.engine_location.as_str(),
        "scene": s.scene.as_str(),
        "rawText": s.raw_text,
        "primaryText": s.edited_text,
        "primaryStyle": s.primary_style.as_str(),
        "asrLatencyMs": s.asr_latency_ms,
        "polishLatencyMs": s.polish_latency_ms,
        "appliedEdits": applied,
        "suggestedEdits": suggested,
        "alternativeCount": s.alternative_candidates().len(),
        "associationCount": s.associations.len(),
    })
}

fn print_session(s: &CandidateSession) {
    println!(
        "引擎: [{}] {} | 润色: {} | 场景: {}",
        s.engine_location.label(),
        s.asr_engine_label,
        s.rewrite_engine_label,
        s.scene.title()
    );
    println!("耗时: ASR {} ms / 整理 {} ms", s.asr_latency_ms, s.polish_latency_ms);
    println!("原文: {}", s.raw_text);
    println!("首选: [{}] {}", s.primary_style.title(), s.edited_text);
    let applied = s.applied_edits();
    if !applied.is_empty() {
        println!("已自动改动（可逐项撤销）:");
        for e in applied {
            println!("  - [{}/{}] {}", e.kind.label(), e.risk.label(), e.reason);
        }
    }
    let suggested = s.suggested_edits();
    if !suggested.is_empty() {
        println!("待确认建议（未静默覆盖）:");
        for e in suggested {
            let note = e
                .protection_note
                .as_deref()
                .map(|n| format!(" — {n}"))
                .unwrap_or_default();
            println!(
                "  ? [{}/{}] {} -> {}{note}",
                e.kind.label(),
                e.risk.label(),
                e.original,
                e.replacement
            );
        }
    }
    let alts = s.alternative_candidates();
    if !alts.is_empty() {
        println!("其他候选:");
        for c in alts {
            println!("  · [{}] {}", c.style.title(), c.text);
        }
    }
    if !s.associations.is_empty() {
        let joined = s
            .associations
            .iter()
            .map(|a| format!("{} [{}]", a.display_text, a.source.label()))
            .collect::<Vec<_>>()
            .join(" | ");
        println!("联想: {joined}");
    }
}

fn resolve_audio_path(raw: &str) -> PathBuf {
    let p = PathBuf::from(raw);
    if p.is_absolute() {
        p
    } else {
        std::env::current_dir()
            .map(|cwd| cwd.join(&p))
            .unwrap_or(p)
    }
}

#[tokio::main]
async fn main() -> ExitCode {
    let parsed = match parse_args(std::env::args().skip(1)) {
        Ok(p) => p,
        Err(msg) => {
            eprintln!("{msg}");
            if msg.starts_with("未知命令:") {
                eprintln!("{}", usage_text());
            }
            return ExitCode::from(2);
        }
    };

    match parsed.command {
        Command::Help => {
            println!("{}", usage_text());
            #[cfg(unix)]
            println!("{}", linux::USAGE);
            return ExitCode::SUCCESS;
        }
        Command::Version => {
            println!("qingyu-cli {VERSION}");
            return ExitCode::SUCCESS;
        }
        Command::StopLocalService => {
            return match qingyu_platform::LocalServiceController::stop() {
                Ok(()) => ExitCode::SUCCESS,
                Err(err) => {
                    eprintln!("{err}");
                    ExitCode::FAILURE
                }
            };
        }
        Command::Providers => {
            if parsed.json {
                let list: Vec<Value> = ASREngineMode::ALL
                    .iter()
                    .map(|&mode| {
                        let cfg = mode.default_config();
                        json!({
                            "id": mode.as_str(),
                            "title": mode.title(),
                            "isCloud": mode.is_cloud(),
                            "endpoint": cfg.endpoint,
                            "model": cfg.model,
                            "envVar": cfg.api_key_env_var,
                        })
                    })
                    .collect();
                print_json(&json!({ "providers": list, "localPresets": {
                    "qwen": LocalQwenASRClient::SHARED_ADDRESS,
                    "sensevoice": LocalQwenASRClient::SENSE_VOICE_ADDRESS,
                    "paraformer": LocalQwenASRClient::PARAFORMER_ADDRESS,
                    "tinyasr": LocalQwenASRClient::TINY_ASR_ADDRESS,
                    "xasr": LocalQwenASRClient::XASR_ADDRESS
                }}));
            } else {
                println!("本机选项 --local-engine qwen | sensevoice | paraformer | tinyasr | xasr（中英流式，暂不支持日语）");
                for mode in ASREngineMode::ALL {
                    let cfg = mode.default_config();
                    let kind = if mode.is_cloud() { "云端" } else { "本机" };
                    let env_note = if cfg.api_key_env_var.is_empty() {
                        String::new()
                    } else {
                        format!(" | env={}", cfg.api_key_env_var)
                    };
                    println!(
                        "- [{kind}] {}: {} ({}{env_note})",
                        mode.as_str(),
                        mode.title(),
                        cfg.model
                    );
                }
            }
            return ExitCode::SUCCESS;
        }
        #[cfg(unix)]
        Command::Linux(command) => {
            let context = linux::Context {
                data_dir: parsed.data_dir,
                local_engine: parsed.local_engine,
                local_agent: parsed.local_agent,
                scene: parsed.scene,
                json: parsed.json,
            };
            return linux::run(command, context).await;
        }
        _ => {}
    }

    let mut store = LexiconStore::open(parsed.data_dir, true);
    if let (Some(address), Command::Health | Command::Transcribe { .. }) =
        (parsed.local_engine, &parsed.command)
    {
        store.settings.asr_mode = ASREngineMode::LocalQwenHTTP;
        store.settings.local_qwen_url = address.to_owned();
    }
    let store = Arc::new(Mutex::new(store));
    let secrets = is_persistent_store_available().then(default_secret_store);
    let pipeline = DictationPipeline::new(Arc::clone(&store), secrets);
    pipeline.set_local_agent_enabled(parsed.local_agent);

    match parsed.command {
        Command::Health => {
            let health = pipeline.make_asr_client(None, None, true).check_health().await;
            if parsed.json {
                print_json(&json!({
                    "ok": health.is_healthy,
                    "location": health.location.as_str(),
                    "title": health.title,
                    "detail": health.detail,
                    "latencyMs": health.latency_ms,
                }));
            } else {
                let lat = health
                    .latency_ms
                    .map(|ms| format!(" ({ms} ms)"))
                    .unwrap_or_default();
                let status = if health.is_healthy { "OK" } else { "FAIL" };
                println!(
                    "{status} · [{}] {}{lat} · {}",
                    health.location.label(),
                    health.title,
                    health.detail
                );
            }
            if health.is_healthy {
                ExitCode::SUCCESS
            } else {
                ExitCode::from(1)
            }
        }
        Command::Format { text } => {
            let mut req = ProcessTextRequest::new(text);
            req.scene_override = Some(parsed.scene);
            let session = pipeline.process_text(req).await;
            if parsed.json {
                print_json(&session_to_json(&session));
            } else {
                print_session(&session);
            }
            ExitCode::SUCCESS
        }
        Command::Transcribe { path } => {
            let abs_path = resolve_audio_path(&path);
            let mut req = TranscribeRequest::new(&abs_path);
            req.active_app_name = "CLI".to_string();
            req.active_bundle_id = "local.qingyu.cli".to_string();
            req.scene_override = Some(parsed.scene);
            match pipeline.transcribe_and_process(req).await {
                Ok(session) => {
                    if parsed.json {
                        print_json(&session_to_json(&session));
                    } else {
                        print_session(&session);
                    }
                    ExitCode::SUCCESS
                }
                Err(err) => {
                    if parsed.json {
                        print_json(&json!({ "ok": false, "error": err.to_string() }));
                    } else {
                        eprintln!("错误: {err}");
                    }
                    ExitCode::from(1)
                }
            }
        }
        Command::Search { query } => {
            let guard = store.lock().expect("store lock");
            for e in guard.search_entries(&query, None).into_iter().take(15) {
                let alias_str = if e.aliases.is_empty() {
                    String::new()
                } else {
                    format!("  别名: {}", e.aliases.join(", "))
                };
                println!(
                    "- {} [{}] ({} / {}) freq={}{alias_str}",
                    e.term,
                    e.category.title(),
                    e.pinyin,
                    e.initials,
                    e.frequency
                );
            }
            ExitCode::SUCCESS
        }
        Command::Conflicts => {
            let list = store.lock().expect("store lock").all_conflicts();
            if parsed.json {
                let items: Vec<Value> = list
                    .iter()
                    .map(|c| {
                        json!({
                            "id": c.id,
                            "severity": c.severity,
                            "kind": c.kind.as_str(),
                            "message": c.message,
                        })
                    })
                    .collect();
                print_json(&json!({ "conflicts": items, "count": list.len() }));
            } else if list.is_empty() {
                println!("未发现词库冲突或重复。");
            } else {
                for c in list {
                    println!("[{}] {}", c.severity.label(), c.message);
                }
            }
            ExitCode::SUCCESS
        }
        Command::Predict { text } => {
            let guard = store.lock().expect("store lock");
            let items = ChineseFormatter::predict_associations(
                &text,
                &guard.associations,
                &guard.entries,
                &guard.history,
                6,
            );
            for (i, item) in items.iter().enumerate() {
                println!(
                    "{}. [{}] {}  (触发: {})",
                    i + 1,
                    item.source.label(),
                    item.display_text,
                    item.trigger
                );
            }
            ExitCode::SUCCESS
        }
        _ => ExitCode::SUCCESS,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_args_handles_all_commands_and_flags() {
        assert_eq!(parse_args::<[&str; 0], &str>([]).unwrap().command, Command::Help);
        assert_eq!(parse_args(["--help"]).unwrap().command, Command::Help);
        assert_eq!(parse_args(["-h"]).unwrap().command, Command::Help);
        assert_eq!(parse_args(["--version"]).unwrap().command, Command::Version);

        let x = parse_args(["health", "--local-engine", "xasr", "--json"]).unwrap();
        assert_eq!(x.local_engine, Some(LocalQwenASRClient::XASR_ADDRESS));
        let small = parse_args(["transcribe", "a.wav", "--local-engine", "paraformer"]).unwrap();
        assert_eq!(small.local_engine, Some(LocalQwenASRClient::PARAFORMER_ADDRESS));
        let tiny = parse_args(["health", "--local-engine", "TinyASR"]).unwrap();
        assert_eq!(tiny.local_engine, Some(LocalQwenASRClient::TINY_ASR_ADDRESS));
        assert!(parse_args(["transcribe", "a.wav", "--local-engine", "other"]).is_err());
        assert_eq!(parse_args(["stop-local-service"]).unwrap().command, Command::StopLocalService);
        let p = parse_args(["providers", "--json"]).unwrap();
        assert_eq!(p.command, Command::Providers);
        assert!(p.json);

        let h = parse_args(["health", "--json", "--local-agent"]).unwrap();
        assert_eq!(h.command, Command::Health);
        assert!(h.json);
        assert!(h.local_agent);

        let f = parse_args(["format", "测试文本", "--scene", "coding", "--json"]).unwrap();
        assert_eq!(
            f.command,
            Command::Format {
                text: "测试文本".to_string()
            }
        );
        assert_eq!(f.scene, SceneMode::Coding);
        assert!(f.json);

        let f2 = parse_args(["format", "--scene=auto", "你好"]).unwrap();
        assert_eq!(f2.scene, SceneMode::Auto);

        let t = parse_args(["transcribe", "sample.wav", "--scene", "email"]).unwrap();
        assert_eq!(
            t.command,
            Command::Transcribe {
                path: "sample.wav".to_string()
            }
        );
        assert_eq!(t.scene, SceneMode::Email);

        let c = parse_args(["conflicts", "--data-dir", "/tmp/qy"]).unwrap();
        assert_eq!(c.command, Command::Conflicts);
        assert_eq!(c.data_dir, Some(PathBuf::from("/tmp/qy")));
    }

    #[test]
    fn parse_args_rejects_missing_or_invalid_inputs() {
        assert!(parse_args(["format"]).is_err());
        assert!(parse_args(["transcribe"]).is_err());
        assert!(parse_args(["format", "hi", "--scene", "bogus"]).is_err());
        assert!(parse_args(["unknown"]).is_err());
        assert!(parse_args(["providers", "--unknown-flag"]).is_err());
    }

    #[tokio::test]
    async fn format_pipeline_produces_session_json() {
        let dir = std::env::temp_dir().join(format!("qingyu-cli-test-{}", std::process::id()));
        let store = Arc::new(Mutex::new(LexiconStore::open(Some(dir.clone()), true)));
        let pipeline = DictationPipeline::new(store, None);
        let mut req = ProcessTextRequest::new("嗯 那个 今天 我们 来 看看");
        req.scene_override = Some(SceneMode::Chat);
        let session = pipeline.process_text(req).await;
        let val = session_to_json(&session);
        assert_eq!(val["ok"], json!(true));
        assert_eq!(val["scene"], json!("chat"));
        assert!(val["primaryText"].is_string());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
