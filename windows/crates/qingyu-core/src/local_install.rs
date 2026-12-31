use std::collections::HashSet;
use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};

use serde_json::Value;

use crate::i18n::ui_text_fmt;

pub const MODEL_DOWNLOAD_URL: &str = "https://huggingface.co/Qwen/Qwen3-ASR-0.6B/tree/main";
pub const XASR_MODEL_URL: &str = "https://github.com/k2-fsa/sherpa-onnx/releases/download/asr-models/sherpa-onnx-x-asr-480ms-streaming-zipformer-transducer-zh-en-punct-int8-2026-06-05.tar.bz2";
pub const PARAFORMER_MODEL_URL: &str = "https://github.com/k2-fsa/sherpa-onnx/releases/download/asr-models/sherpa-onnx-paraformer-zh-small-2024-03-09.tar.bz2";
pub const TINY_ASR_MODEL_URL: &str = "https://huggingface.co/TelegramMessenger/TinyASR/tree/0b8ad96c026b90e3d47e20fa2b3d7b0c87a68239/models";
pub const SENSE_VOICE_MODEL_URL: &str = "https://huggingface.co/csukuangfj/sherpa-onnx-sense-voice-zh-en-ja-ko-yue-2024-07-17/tree/2365baeacb507f821a0c8120fcee3d484dba7a07";
pub const LOCAL_ASR_GUIDE_URL: &str =
    "https://github.com/cloveric/tarovoice/blob/main/docs/LOCAL_ASR.md";

const LFS_POINTER_PREFIX: &[u8] = b"version https://git-lfs.github.com";
const LFS_SHORT_PREFIX: &[u8] = b"version https://git-lfs";
const LFS_MAX_BYTES: u64 = 200;

/// Detected local Qwen3-ASR Python environment and model directory.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LocalASRInstallation {
    pub python: Option<PathBuf>,
    pub model: Option<PathBuf>,
}

impl LocalASRInstallation {
    pub fn is_complete(&self) -> bool {
        self.python.is_some() && self.model.is_some()
    }

    pub fn default_roots() -> (Option<PathBuf>, Option<PathBuf>) {
        let local_app_data = std::env::var_os("LOCALAPPDATA")
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
            .or_else(dirs::data_local_dir);
        let user_profile = std::env::var_os("USERPROFILE")
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
            .or_else(dirs::home_dir);
        (local_app_data, user_profile)
    }

    pub fn selection_file(local_app_data: &Path) -> PathBuf {
        local_app_data
            .join("QingYuIME")
            .join("LocalASR")
            .join("selected-model.txt")
    }

    pub fn discover() -> Self {
        let (local_app_data, user_profile) = Self::default_roots();
        Self::discover_in(local_app_data.as_deref(), user_profile.as_deref())
    }

    /// Inspects documented Windows Qwen3-ASR installation roots and model caches.
    /// Accepts explicit `local_app_data` and `user_profile` paths for deterministic testing.
    pub fn discover_in(local_app_data: Option<&Path>, user_profile: Option<&Path>) -> Self {
        let local_root = local_app_data.map(|p| p.join("QingYuIME").join("LocalASR"));
        let guide_root = user_profile.map(|p| p.join("qwen3-asr-server"));

        let mut env_roots: Vec<&Path> = Vec::new();
        if let Some(ref r) = local_root {
            env_roots.push(r.as_path());
        }
        if let Some(ref r) = guide_root {
            env_roots.push(r.as_path());
        }
        let python = env_roots.into_iter().find_map(find_venv_python);

        let mut locations: Vec<PathBuf> = Vec::new();
        if let Some(lad) = local_app_data {
            let sel = Self::selection_file(lad);
            if let Ok(chosen) = fs::read_to_string(&sel) {
                let trimmed = chosen.trim();
                if !trimmed.is_empty() && looks_like_absolute_path(trimmed) {
                    locations.push(PathBuf::from(trimmed));
                }
            }
        }
        if let Some(ref r) = local_root {
            locations.push(r.join("model"));
        }
        if let Some(ref r) = guide_root {
            locations.push(r.join("models").join("Qwen3-ASR-0.6B"));
            locations.push(r.join("Qwen3-ASR-0.6B"));
        }
        if let Some(home) = user_profile {
            locations.push(
                home.join(".cache")
                    .join("modelscope")
                    .join("hub")
                    .join("models")
                    .join("Qwen")
                    .join("Qwen3-ASR-0.6B"),
            );
            let hf_snapshots = home
                .join(".cache")
                .join("huggingface")
                .join("hub")
                .join("models--Qwen--Qwen3-ASR-0.6B")
                .join("snapshots");
            let mut snaps = visible_children(&hf_snapshots);
            snaps.sort();
            locations.extend(snaps);
        }

        let model = locations.into_iter().find(|p| is_valid_model_dir(p));
        Self { python, model }
    }

    pub fn save_selected_model(folder: &Path) -> Result<PathBuf, String> {
        let (local_app_data, _) = Self::default_roots();
        let lad = local_app_data.ok_or_else(|| "cannot resolve LOCALAPPDATA directory".to_string())?;
        Self::save_selected_model_in(&lad, folder)
    }

    pub fn save_selected_model_in(local_app_data: &Path, folder: &Path) -> Result<PathBuf, String> {
        if !is_valid_model_dir(folder) {
            return Err("invalid Qwen3-ASR model directory".to_string());
        }
        let file = Self::selection_file(local_app_data);
        if let Some(parent) = file.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let text = folder.to_string_lossy();
        let tmp = file.with_extension("txt.tmp");
        fs::write(&tmp, text.as_bytes()).map_err(|e| e.to_string())?;
        replace_file_atomically(&tmp, &file).map_err(|e| {
            let _ = fs::remove_file(&tmp);
            e.to_string()
        })?;
        Ok(file)
    }
}

fn find_venv_python(root: &Path) -> Option<PathBuf> {
    let venv = root.join(".venv");
    let win_python = venv.join("Scripts").join("python.exe");
    let site_packages = venv.join("Lib").join("site-packages");
    if win_python.is_file() && has_asr_package(&site_packages) {
        return Some(win_python);
    }
    None
}

fn has_asr_package(site_packages: &Path) -> bool {
    let qwen = site_packages.join("qwen_asr");
    let transformers = site_packages.join("transformers");
    qwen.is_dir() || transformers.is_dir()
}

fn visible_children(dir: &Path) -> Vec<PathBuf> {
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };
    entries
        .filter_map(Result::ok)
        .filter(|e| {
            !e.file_name()
                .to_str()
                .map(|s| s.starts_with('.'))
                .unwrap_or(false)
        })
        .map(|e| e.path())
        .collect()
}

fn looks_like_absolute_path(path: &str) -> bool {
    let p = Path::new(path);
    if p.is_absolute() {
        return true;
    }
    let bytes = path.as_bytes();
    (bytes.len() >= 3
        && bytes[0].is_ascii_alphabetic()
        && bytes[1] == b':'
        && (bytes[2] == b'\\' || bytes[2] == b'/'))
        || path.starts_with(r"\\")
}

/// Validates that `folder` holds a complete, non-LFS Qwen ASR model:
/// - `config.json` contains both `"qwen"` and `"asr"` in `model_type` + `architectures`.
/// - At least one `.safetensors` file is present, non-empty, and not a Git LFS pointer.
/// - If `model.safetensors.index.json` is present, every shard referenced in `weight_map` exists.
pub fn is_valid_model_dir(folder: &Path) -> bool {
    let Ok(config_bytes) = fs::read(folder.join("config.json")) else {
        return false;
    };
    let Ok(metadata) = serde_json::from_slice::<Value>(&config_bytes) else {
        return false;
    };
    let Some(obj) = metadata.as_object() else {
        return false;
    };

    let mut family = String::new();
    if let Some(mt) = obj.get("model_type").and_then(Value::as_str) {
        family.push_str(mt);
    }
    if let Some(archs) = obj.get("architectures").and_then(Value::as_array) {
        for arch in archs {
            if let Some(s) = arch.as_str() {
                family.push_str(s);
            }
        }
    }
    let family_lower = family.to_ascii_lowercase();
    if !(family_lower.contains("qwen") && family_lower.contains("asr")) {
        return false;
    }

    let Ok(read_dir) = fs::read_dir(folder) else {
        return false;
    };
    let names: HashSet<String> = read_dir
        .filter_map(Result::ok)
        .filter_map(|e| e.file_name().into_string().ok())
        .collect();

    let weights: HashSet<&String> = names
        .iter()
        .filter(|name| name.ends_with(".safetensors"))
        .collect();
    if weights.is_empty() {
        return false;
    }

    for name in &weights {
        let path = folder.join(name);
        if !is_real_safetensors(&path) {
            return false;
        }
    }

    if names.contains("model.safetensors.index.json") {
        let Ok(idx_bytes) = fs::read(folder.join("model.safetensors.index.json")) else {
            return false;
        };
        let Ok(idx_val) = serde_json::from_slice::<Value>(&idx_bytes) else {
            return false;
        };
        let Some(weight_map) = idx_val.get("weight_map").and_then(Value::as_object) else {
            return false;
        };
        if weight_map.is_empty() {
            return false;
        }
        for shard in weight_map.values() {
            let Some(shard_name) = shard.as_str() else {
                return false;
            };
            if !weights.contains(&shard_name.to_string()) {
                return false;
            }
        }
    }

    true
}

fn is_real_safetensors(path: &Path) -> bool {
    let Ok(meta) = fs::metadata(path) else {
        return false;
    };
    if !meta.is_file() || meta.len() == 0 {
        return false;
    }
    let Ok(mut file) = File::open(path) else {
        return false;
    };
    let mut buf = [0u8; 64];
    let Ok(n) = file.read(&mut buf) else {
        return false;
    };
    if n == 0 {
        return false;
    }
    let prefix = &buf[..n];
    if meta.len() < LFS_MAX_BYTES && prefix.starts_with(LFS_POINTER_PREFIX) {
        return false;
    }
    if prefix.starts_with(LFS_SHORT_PREFIX) {
        return false;
    }
    true
}

pub(crate) fn replace_file_atomically(tmp: &Path, target: &Path) -> std::io::Result<()> {
    match fs::rename(tmp, target) {
        Ok(()) => Ok(()),
        Err(first_err) => {
            if !target.exists() {
                return Err(first_err);
            }
            let mut backup_os = target.as_os_str().to_os_string();
            backup_os.push(".bak");
            let backup = PathBuf::from(backup_os);
            let _ = fs::remove_file(&backup);
            fs::rename(target, &backup)?;
            match fs::rename(tmp, target) {
                Ok(()) => {
                    let _ = fs::remove_file(&backup);
                    Ok(())
                }
                Err(rename_err) => {
                    let _ = fs::rename(&backup, target);
                    Err(rename_err)
                }
            }
        }
    }
}

pub fn xasr_setup_prompt() -> String {
    ui_text_fmt(
        "请按 {0} 配置本机 X-ASR 中英流式识别，先复用，默认 18414，冲突先告知，按需常驻，合成音验收。",
        &[&format!("{LOCAL_ASR_GUIDE_URL}#x-asr")],
    )
}

pub fn paraformer_setup_prompt() -> String {
    ui_text_fmt(
        "请按 {0} 配置本机 Paraformer，先复用，默认 18415，冲突先告知，按需常驻，合成音验收。",
        &[&format!("{LOCAL_ASR_GUIDE_URL}#paraformer")],
    )
}

pub fn tiny_asr_setup_prompt() -> String {
    ui_text_fmt(
        "请按 {0} 配置本机 TinyASR，先复用，默认 18416，冲突先告知，按需常驻，合成音验收。",
        &[&format!("{LOCAL_ASR_GUIDE_URL}#tinyasr")],
    )
}

pub fn sense_voice_setup_prompt() -> String {
    ui_text_fmt(
        "请按 {0} 配置本机 SenseVoice，先复用，默认 18413，冲突先告知，按需常驻，合成音验收。",
        &[&format!("{LOCAL_ASR_GUIDE_URL}#sensevoice")],
    )
}

/// Returns a clean Windows copyable setup guide matching `LocalSetupView.swift` tone.
pub fn setup_prompt() -> String {
    let intro = ui_text_fmt(
        "请按 {0} 配置本机千问，先复用，冲突先告知，合成音验收。",
        &[LOCAL_ASR_GUIDE_URL],
    );
    format!(
        "{intro}\n\n\
Windows 配置步骤（请勿修改或停止已有服务）：\n\
1. 先检查 http://127.0.0.1:8412/health 是否已有可用服务；若端口冲突先告知用户。\n\
2. 创建虚拟环境：%LOCALAPPDATA%\\QingYuIME\\LocalASR\\.venv（Python 3.10+），执行 pip install qwen-asr。\n\
3. 将 Qwen3-ASR-0.6B 模型下载到 %LOCALAPPDATA%\\QingYuIME\\LocalASR\\model（或在清语中选择已有模型文件夹，确认 .safetensors 非 Git LFS 指针）。\n\
4. 使用清语附带的 qwen3-asr 常驻脚本 qingyu_local_win.py（或文档中的兼容 HTTP 服务）在 127.0.0.1:18412 / 8412 启动，并检查 /health 与 /transcribe 返回正常。"
    )
}
