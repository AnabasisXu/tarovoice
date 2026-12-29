//! Clipboard, paste and notifications through the small programs Linux desktops use for them.
use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use qingyu_platform::linux_capture::find_program;

use super::{keyboard, uinput};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Display {
    Wayland,
    X11,
    None,
}

/// A program with its arguments.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Tool {
    program: PathBuf,
    args: &'static [&'static str],
}

/// What presses the paste shortcut.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Keys {
    /// The desktop takes them from a program (Sway, Hyprland and others).
    Desktop,
    /// A keyboard made by the kernel, once the person has allowed it (GNOME, KDE).
    Kernel,
    Program(Tool),
    None,
}

pub struct Desktop {
    pub display: Display,
    clipboard: Option<Tool>,
    keys: Keys,
    terminal: bool,
    plugged: Option<uinput::Keyboard>,
}

const CLIPBOARDS: [(Display, &str, &[&str]); 3] = [
    // With a type the program does not have to guess one. It still offers every text format.
    (Display::Wayland, "wl-copy", &["--type", "text/plain"]),
    (Display::X11, "xclip", &["-selection", "clipboard"]),
    (Display::X11, "xsel", &["--clipboard", "--input"]),
];

const XDOTOOL: [&[&str]; 2] = [&["key", "--clearmodifiers", "ctrl+v"], &["key", "--clearmodifiers", "ctrl+shift+v"]];

impl Desktop {
    pub fn detect(terminal: bool) -> Self {
        let set = |name: &str| std::env::var_os(name).is_some_and(|v| !v.is_empty());
        let display = match (set("WAYLAND_DISPLAY"), set("DISPLAY")) {
            (true, _) => Display::Wayland,
            (false, true) => Display::X11,
            (false, false) => Display::None,
        };
        let keys = match display {
            Display::Wayland if keyboard::is_available() => Keys::Desktop,
            Display::Wayland if uinput::is_allowed() => Keys::Kernel,
            _ => Keys::None,
        };
        Self::with(display, terminal, keys, find_program)
    }

    fn with(display: Display, terminal: bool, keys: Keys, find: impl Fn(&str) -> Option<PathBuf>) -> Self {
        let xdotool = (display == Display::X11).then(|| find("xdotool")).flatten();
        Self {
            display,
            keys: xdotool.map_or(keys, |program| Keys::Program(Tool { program, args: XDOTOOL[usize::from(terminal)] })),
            terminal,
            clipboard: CLIPBOARDS
                .iter()
                .filter(|(on, _, _)| *on == display)
                .find_map(|(_, name, args)| find(name).map(|program| Tool { program, args })),
            plugged: None,
        }
    }

    /// Called before recording, so nobody talks for a minute and then learns that something is missing.
    pub fn prepare(&mut self, paste: bool) -> Result<(), String> {
        let copier = match self.display {
            Display::None => return Err("没有找到图形桌面，不能复制或粘贴。去掉 --copy 和 --paste 就会直接打印文字".to_owned()),
            Display::Wayland => "wl-clipboard",
            Display::X11 => "xclip",
        };
        if self.clipboard.is_none() {
            return Err(format!("放进剪贴板需要 {copier}，请先安装"));
        }
        if !paste {
            return Ok(());
        }
        let instead = "。也可以改用 --copy，再自己按粘贴键";
        match self.keys {
            Keys::None if self.display == Display::X11 => Err(format!("自动粘贴需要 xdotool，请先安装{instead}")),
            Keys::None => Err(format!("这个桌面要先允许清语按键，只需一次，方法见 LINUX.md 的「允许自动粘贴」{instead}")),
            Keys::Kernel => {
                self.plugged = Some(uinput::Keyboard::plug_in().map_err(|e| format!("自动粘贴用不了（{e}）{instead}"))?);
                Ok(())
            }
            Keys::Desktop | Keys::Program(_) => Ok(()),
        }
    }

    pub fn copy(&self, text: &str) -> Result<(), String> {
        let tool = self.clipboard.as_ref().ok_or("没有剪贴板工具")?;
        run(tool, Some(text), Duration::from_secs(3))
    }

    /// Presses the paste shortcut. The text is on the clipboard already, so a failure loses nothing.
    pub fn press_paste(&self) -> Result<(), String> {
        // The desktop hears about a new clipboard owner a moment after the program returns.
        std::thread::sleep(Duration::from_millis(60));
        match (&self.keys, &self.plugged) {
            (Keys::Desktop, _) => keyboard::press_paste(self.terminal),
            (Keys::Program(tool), _) => run(tool, None, Duration::from_secs(3)),
            (Keys::Kernel, Some(keyboard)) => {
                // GNOME gives the clipboard only to a window in front, so `wl-copy` is that for a moment.
                std::thread::sleep(Duration::from_millis(150));
                keyboard.press_paste(self.terminal).map_err(|e| e.to_string())
            }
            (Keys::Kernel, None) | (Keys::None, _) => Err("没有能按键的工具".to_owned()),
        }
    }

    pub fn describe(&self) -> String {
        let name = |tool: &Tool| tool.program.file_name().unwrap_or_default().to_string_lossy().into_owned();
        let display = match self.display {
            Display::Wayland => "Wayland",
            Display::X11 => "X11",
            Display::None => return "没有图形桌面，只能打印文字".to_owned(),
        };
        let paste = match &self.keys {
            Keys::Desktop | Keys::Kernel => "可以直接按键".to_owned(),
            Keys::Program(tool) => name(tool),
            Keys::None if self.display == Display::X11 => "缺少 xdotool".to_owned(),
            Keys::None => "要先允许一次（见 LINUX.md）".to_owned(),
        };
        format!("{display} · 剪贴板 {} · 粘贴 {paste}", self.clipboard.as_ref().map_or_else(|| "缺少".to_owned(), name))
    }
}

/// The clipboard programs stay behind to serve the text, so their output must not be waited for.
fn run(tool: &Tool, input: Option<&str>, limit: Duration) -> Result<(), String> {
    let name = tool.program.file_name().unwrap_or_default().to_string_lossy().into_owned();
    let mut child = Command::new(&tool.program)
        .args(tool.args)
        .stdin(if input.is_some() { Stdio::piped() } else { Stdio::null() })
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("{name} 没有运行起来：{e}"))?;
    if let (Some(text), Some(mut stdin)) = (input, child.stdin.take()) {
        let _ = stdin.write_all(text.as_bytes());
    }
    let started = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(status)) if status.success() => return Ok(()),
            Ok(Some(_)) => return Err(format!("{name} 没有成功")),
            Ok(None) if started.elapsed() < limit => std::thread::sleep(Duration::from_millis(5)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(format!("{name} 没有响应"));
            }
        }
    }
}

/// Shown by the desktop and gone again. Never contains what was said: notifications can be kept in a list.
pub fn notify(message: &str) {
    if let Some(program) = find_program("notify-send") {
        let _ = Command::new(program)
            .args(["--app-name=清语", "--expire-time=2500", "--hint=int:transient:1", "--hint=string:x-canonical-private-synchronous:qingyu", "清语", message])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn();
    }
}

/// Terminals run a line as soon as it ends, so the text goes in as one line.
pub fn one_line(text: &str) -> String {
    text.split(['\n', '\r']).map(str::trim).filter(|line| !line.is_empty()).collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn desktop(display: Display, terminal: bool, keys: Keys, installed: &'static [&'static str]) -> Desktop {
        Desktop::with(display, terminal, keys, |name| installed.contains(&name).then(|| PathBuf::from("/usr/bin").join(name)))
    }

    #[test]
    fn each_desktop_uses_its_own_programs() {
        let all: &[&str] = &["wl-copy", "xclip", "xsel", "xdotool"];
        assert_eq!(desktop(Display::X11, false, Keys::None, all).describe(), "X11 · 剪贴板 xclip · 粘贴 xdotool");
        assert_eq!(desktop(Display::X11, false, Keys::None, &["xsel"]).describe(), "X11 · 剪贴板 xsel · 粘贴 缺少 xdotool");
        for keys in [Keys::Desktop, Keys::Kernel] {
            assert_eq!(desktop(Display::Wayland, false, keys, all).describe(), "Wayland · 剪贴板 wl-copy · 粘贴 可以直接按键");
        }
        assert!(desktop(Display::Wayland, false, Keys::None, all).describe().contains("LINUX.md"));
        let Keys::Program(tool) = desktop(Display::X11, true, Keys::None, all).keys else { panic!() };
        assert_eq!(tool.args.last(), Some(&"ctrl+shift+v"));
    }

    #[test]
    fn what_is_missing_is_named_before_recording() {
        let problem = |display, keys, installed, paste| desktop(display, false, keys, installed).prepare(paste).unwrap_err();
        assert!(problem(Display::None, Keys::None, &["wl-copy"], false).contains("图形桌面"));
        assert!(problem(Display::Wayland, Keys::Desktop, &["xclip"], false).contains("wl-clipboard"));
        assert!(problem(Display::Wayland, Keys::None, &["wl-copy"], true).contains("LINUX.md"));
        assert!(problem(Display::X11, Keys::None, &["xclip"], true).contains("xdotool"));
        assert_eq!(desktop(Display::Wayland, false, Keys::Desktop, &["wl-copy"]).prepare(true), Ok(()));
        assert_eq!(desktop(Display::X11, false, Keys::None, &["xclip"]).prepare(false), Ok(()));
    }

    #[test]
    fn a_program_that_hangs_or_fails_does_not_block_the_dictation() {
        let sh = |script: &'static [&'static str]| Tool { program: "/bin/sh".into(), args: script };
        assert_eq!(run(&sh(&["-c", "cat >/dev/null; (sleep 5) & exit 0"]), Some("字"), Duration::from_secs(2)), Ok(()));
        assert!(run(&sh(&["-c", "exit 1"]), None, Duration::from_secs(2)).is_err());
        let started = Instant::now();
        assert!(run(&sh(&["-c", "sleep 5"]), None, Duration::from_millis(100)).is_err());
        assert!(started.elapsed() < Duration::from_secs(2));
    }

    #[test]
    fn text_for_a_terminal_is_one_line() {
        assert_eq!(one_line("第一点\n\n 第二点\r\n第三点\n"), "第一点 第二点 第三点");
        assert_eq!(one_line("git status"), "git status");
    }
}
