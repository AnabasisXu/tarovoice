//! The Linux version has no window. These commands record, paste and change settings instead;
//! the desktop's own keyboard settings start them.
mod desktop;
mod dictate;
#[cfg(target_os = "linux")]
mod keyboard;
mod settings;
#[cfg(target_os = "linux")]
mod uinput;

/// The commands also build on a Mac, where their tests can run. No keys there.
#[cfg(not(target_os = "linux"))]
mod keyboard {
    pub fn is_available() -> bool {
        false
    }
    pub fn press_paste(_shift: bool) -> Result<(), String> {
        Err(String::new())
    }
}
#[cfg(not(target_os = "linux"))]
mod uinput {
    pub struct Keyboard;
    pub fn is_allowed() -> bool {
        false
    }
    impl Keyboard {
        pub fn plug_in() -> std::io::Result<Self> {
            Err(std::io::ErrorKind::Unsupported.into())
        }
        pub fn press_paste(&self, _shift: bool) -> std::io::Result<()> {
            Ok(())
        }
    }
}

use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::{Arc, Mutex};

use qingyu_core::{DictationPipeline, LexiconStore, SceneMode};
use qingyu_platform::{default_secret_store, is_persistent_store_available};

pub const USAGE: &str = "\
听写（Linux）:
  qingyu-cli dictate              说话，按回车结束，打印整理好的文字
  qingyu-cli dictate --toggle --paste   绑到系统快捷键：按一次开始，再按一次结束并粘贴
    --copy              放进剪贴板
    --paste             放进剪贴板，再粘贴到当前窗口（Ctrl+V）
    --terminal          粘贴到终端（Ctrl+Shift+V，换行改成空格）
    --max-seconds <秒>  最长录音时间，默认 300
    --quiet             不弹系统通知
  qingyu-cli dictate --stop       结束正在进行的录音并识别
  qingyu-cli dictate --cancel     放弃正在进行的录音
设置（Linux）:
  qingyu-cli config               查看当前设置和可用的录音、粘贴工具
  qingyu-cli config set <名称> <值>
    engine              sensevoice|paraformer|xasr|tinyasr|qwen，或 providers 列出的在线服务
    engine-url engine-model engine-key-env    识别服务的地址、模型、密钥所在的环境变量
    upload              on|off，是否同意把录音发给所选的在线服务
    polish              on|off，是否用大模型润色
    polish-service      deepseek|aliyunQwen|volcengineDoubao|googleGemini|openai|groq|ollama|lmStudio|llamaCpp|mlx|custom
    polish-url polish-model polish-key-env    润色服务的地址、模型、密钥所在的环境变量
    polish-level        light|natural|concise
    polish-tone         none|warm|counseling|poetic|cold|strict|romantic|humorous
  qingyu-cli key engine|polish [--delete]   把密钥存进系统密钥环（从标准输入读取）
  qingyu-cli word add <词> [别名…]          加进词库
  qingyu-cli word remove <词>               从词库删除";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeySlot {
    Engine,
    Polish,
}

#[derive(Debug, PartialEq, Eq)]
pub enum LinuxCommand {
    Dictate(DictateOptions),
    Finish,
    Cancel,
    ShowConfig,
    SetConfig { name: String, value: String },
    Key { slot: KeySlot, delete: bool },
    AddWord { term: String, aliases: Vec<String> },
    RemoveWord { term: String },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DictateOptions {
    pub toggle: bool,
    pub copy: bool,
    pub paste: bool,
    pub terminal: bool,
    pub quiet: bool,
    pub max_seconds: u64,
}

/// Options seen before the command is known. `finish` rejects those the command does not take.
#[derive(Debug, Default)]
pub struct Options {
    seen: Vec<String>,
    max_seconds: Option<u64>,
}

impl Options {
    const FLAGS: [&'static str; 8] =
        ["--toggle", "--stop", "--cancel", "--copy", "--paste", "--terminal", "--quiet", "--delete"];

    /// True when `option` is one of ours. `value` is only called for an option that has one.
    pub fn take<'a>(&mut self, option: &str, value: impl FnOnce() -> Option<&'a String>) -> Result<bool, String> {
        if option == "--max-seconds" {
            let seconds = value().and_then(|v| v.parse().ok()).filter(|s| (1..=1800).contains(s));
            self.max_seconds = Some(seconds.ok_or("--max-seconds 要写 1 到 1800 之间的秒数")?);
        } else if !Self::FLAGS.contains(&option) {
            return Ok(false);
        }
        self.seen.push(option.to_owned());
        Ok(true)
    }

    fn has(&self, option: &str) -> bool {
        self.seen.iter().any(|o| o == option)
    }

    fn only(&self, allowed: &[&str]) -> Result<(), String> {
        match self.seen.iter().find(|o| !allowed.contains(&o.as_str())) {
            Some(other) => Err(format!("这个命令不能用 {other}")),
            None => Ok(()),
        }
    }

    /// The command named by `words`, or None when it is not one of ours.
    pub fn finish(self, words: &[String]) -> Result<Option<LinuxCommand>, String> {
        let words: Vec<&str> = words.iter().map(String::as_str).collect();
        let command = match words.as_slice() {
            ["dictate"] if self.has("--stop") || self.has("--cancel") => {
                if self.seen.len() > 1 {
                    return Err("--stop 和 --cancel 要单独使用".to_owned());
                }
                if self.has("--stop") { LinuxCommand::Finish } else { LinuxCommand::Cancel }
            }
            ["dictate"] => {
                self.only(&["--toggle", "--copy", "--paste", "--terminal", "--quiet", "--max-seconds"])?;
                LinuxCommand::Dictate(DictateOptions {
                    toggle: self.has("--toggle"),
                    copy: self.has("--copy"),
                    paste: self.has("--paste") || self.has("--terminal"),
                    terminal: self.has("--terminal"),
                    quiet: self.has("--quiet"),
                    max_seconds: self.max_seconds.unwrap_or(300),
                })
            }
            ["key", slot] => {
                self.only(&["--delete"])?;
                let slot = match *slot {
                    "engine" => KeySlot::Engine,
                    "polish" => KeySlot::Polish,
                    other => return Err(format!("不认识 key {other}（可选: engine|polish）")),
                };
                LinuxCommand::Key { slot, delete: self.has("--delete") }
            }
            rest => {
                self.only(&[])?;
                match rest {
                    ["config"] => LinuxCommand::ShowConfig,
                    ["config", "set", name, value] => {
                        LinuxCommand::SetConfig { name: (*name).to_owned(), value: (*value).to_owned() }
                    }
                    ["word", "add", term, aliases @ ..] => LinuxCommand::AddWord {
                        term: (*term).to_owned(),
                        aliases: aliases.iter().map(|a| (*a).to_owned()).collect(),
                    },
                    ["word", "remove", term] => LinuxCommand::RemoveWord { term: (*term).to_owned() },
                    ["dictate", other, ..] => return Err(format!("dictate 后面不需要 {other}")),
                    ["config", ..] => return Err("用法: qingyu-cli config set <名称> <值>".to_owned()),
                    ["key", ..] => return Err("用法: qingyu-cli key engine|polish [--delete]".to_owned()),
                    ["word", ..] => return Err("用法: qingyu-cli word add <词> [别名…] 或 word remove <词>".to_owned()),
                    _ => return Ok(None),
                }
            }
        };
        Ok(Some(command))
    }
}

/// What the options shared with the other commands say.
pub struct Context {
    pub data_dir: Option<PathBuf>,
    pub local_engine: Option<&'static str>,
    pub local_agent: bool,
    pub scene: SceneMode,
    pub json: bool,
}

impl Context {
    fn pipeline(&self) -> DictationPipeline {
        let mut store = LexiconStore::open(self.data_dir.clone(), true);
        if let Some(address) = self.local_engine {
            store.settings.asr_mode = qingyu_core::ASREngineMode::LocalQwenHTTP;
            store.settings.local_qwen_url = address.to_owned();
        }
        let secrets = is_persistent_store_available().then(default_secret_store);
        let pipeline = DictationPipeline::new(Arc::new(Mutex::new(store)), secrets);
        pipeline.set_local_agent_enabled(self.local_agent);
        pipeline
    }
}

pub async fn run(command: LinuxCommand, context: Context) -> ExitCode {
    let done = match command {
        LinuxCommand::Dictate(options) => return dictate::run(options, context).await,
        LinuxCommand::Finish => return dictate::ask(&context, dictate::Ask::Finish).await,
        LinuxCommand::Cancel => return dictate::ask(&context, dictate::Ask::Cancel).await,
        LinuxCommand::ShowConfig => settings::show(&context),
        LinuxCommand::SetConfig { name, value } => settings::set(&context, &name, &value),
        LinuxCommand::Key { slot, delete } => settings::key(&context, slot, delete),
        LinuxCommand::AddWord { term, aliases } => settings::add_word(&context, &term, aliases),
        LinuxCommand::RemoveWord { term } => settings::remove_word(&context, &term),
    };
    match done {
        Ok(said) => {
            println!("{said}");
            ExitCode::SUCCESS
        }
        Err(problem) => {
            eprintln!("{problem}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(line: &str) -> Result<Option<LinuxCommand>, String> {
        let (mut options, mut words) = (Options::default(), Vec::new());
        let raw: Vec<String> = line.split_whitespace().map(str::to_owned).collect();
        let mut rest = raw.iter();
        while let Some(word) = rest.next() {
            if !word.starts_with("--") {
                words.push(word.clone());
            } else if !options.take(word, || rest.next())? {
                return Err(format!("未知参数: {word}"));
            }
        }
        options.finish(&words)
    }

    #[test]
    fn a_shortcut_line_becomes_one_dictation() {
        let expected = DictateOptions { toggle: true, copy: false, paste: true, terminal: false, quiet: false, max_seconds: 300 };
        assert_eq!(parse("dictate --toggle --paste"), Ok(Some(LinuxCommand::Dictate(expected.clone()))));
        assert_eq!(parse("--paste dictate --toggle"), Ok(Some(LinuxCommand::Dictate(expected))));
        let Ok(Some(LinuxCommand::Dictate(terminal))) = parse("dictate --terminal --quiet --max-seconds 20") else { panic!() };
        assert!(terminal.paste && terminal.terminal && terminal.quiet && !terminal.toggle);
        assert_eq!(terminal.max_seconds, 20);
        assert_eq!(parse("dictate --stop"), Ok(Some(LinuxCommand::Finish)));
        assert_eq!(parse("dictate --cancel"), Ok(Some(LinuxCommand::Cancel)));
    }

    #[test]
    fn options_only_work_where_they_mean_something() {
        for wrong in [
            "dictate --stop --paste", "dictate --max-seconds 0", "dictate --max-seconds x", "dictate --delete", "dictate now",
            "health --paste", "config --copy", "config set engine", "config get engine", "key", "key other", "key engine --paste",
            "word add", "word remove", "word list",
        ] {
            assert!(parse(wrong).is_err(), "{wrong}");
        }
        assert_eq!(parse("health"), Ok(None));
    }

    #[test]
    fn settings_keys_and_words_are_read_as_written() {
        assert_eq!(parse("config"), Ok(Some(LinuxCommand::ShowConfig)));
        assert_eq!(
            parse("config set engine sensevoice"),
            Ok(Some(LinuxCommand::SetConfig { name: "engine".into(), value: "sensevoice".into() }))
        );
        assert_eq!(parse("key polish --delete"), Ok(Some(LinuxCommand::Key { slot: KeySlot::Polish, delete: true })));
        assert_eq!(
            parse("word add 云栖木 云西木 云七木"),
            Ok(Some(LinuxCommand::AddWord { term: "云栖木".into(), aliases: vec!["云西木".into(), "云七木".into()] }))
        );
    }
}
