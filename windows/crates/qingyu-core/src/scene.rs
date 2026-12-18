use crate::models::SceneMode;

pub struct AppSceneDetector;

impl AppSceneDetector {
    pub fn detect(bundle_id: &str, app_name: &str) -> SceneMode {
        let bid = bundle_id.trim().to_lowercase();
        let name = app_name.trim().to_lowercase();
        let exe = bid.rsplit(['\\', '/']).next().unwrap_or(&bid);
        let name_exe = name.rsplit(['\\', '/']).next().unwrap_or(&name);

        let is_exe = |candidates: &[&str]| {
            candidates.iter().any(|&c| exe == c || name_exe == c)
        };
        let has_marker = |markers: &[&str]| {
            markers.iter().any(|&m| bid.contains(m) || name.contains(m))
        };

        const CHAT_EXES: &[&str] = &[
            "wechat.exe",
            "weixin.exe",
            "feishu.exe",
            "lark.exe",
            "dingtalk.exe",
            "qq.exe",
            "slack.exe",
            "discord.exe",
            "teams.exe",
            "ms-teams.exe",
            "telegram.exe",
        ];
        const CHAT_MARKERS: &[&str] = &[
            "wechat",
            "weixin",
            "xinwe",
            "qq",
            "lark",
            "feishu",
            "dingtalk",
            "slack",
            "discord",
            "telegram",
            "messages",
            "mobilesms",
            "whatsapp",
            "tarobird",
            "wxwork",
            "ms-teams",
            "microsoft teams",
        ];
        if is_exe(CHAT_EXES) || has_marker(CHAT_MARKERS) {
            return SceneMode::Chat;
        }

        const CODE_EXES: &[&str] = &[
            "code.exe",
            "cursor.exe",
            "windowsterminal.exe",
            "wt.exe",
            "powershell.exe",
            "pwsh.exe",
            "idea64.exe",
            "devenv.exe",
            "cmd.exe",
            "windsurf.exe",
            "zed.exe",
            "pycharm64.exe",
            "clion64.exe",
            "goland64.exe",
            "rustrover64.exe",
            "webstorm64.exe",
        ];
        const CODE_MARKERS: &[&str] = &[
            "xcode",
            "vscode",
            "visual studio code",
            "cursor",
            "windsurf",
            "zed",
            "jetbrains",
            "terminal",
            "iterm",
            "warp",
            "ghostty",
            "alacritty",
            "kitty",
            "nova",
            "powershell",
            "pwsh",
        ];
        if is_exe(CODE_EXES) || has_marker(CODE_MARKERS) {
            return SceneMode::Coding;
        }

        const EMAIL_EXES: &[&str] = &["outlook.exe", "olk.exe", "thunderbird.exe"];
        const EMAIL_MARKERS: &[&str] = &[
            "mail",
            "spark",
            "outlook",
            "mimestream",
            "airmail",
            "foxmail",
            "thunderbird",
        ];
        if is_exe(EMAIL_EXES) || has_marker(EMAIL_MARKERS) {
            return SceneMode::Email;
        }

        const NOTE_EXES: &[&str] = &[
            "winword.exe",
            "notion.exe",
            "obsidian.exe",
            "typora.exe",
            "notepad.exe",
            "wps.exe",
        ];
        const NOTE_MARKERS: &[&str] = &[
            "notes",
            "notion",
            "obsidian",
            "bear",
            "craft",
            "typora",
            "ulysses",
            "logseq",
            "pages",
            "word",
            "notepad",
        ];
        if is_exe(NOTE_EXES) || has_marker(NOTE_MARKERS) {
            return SceneMode::Notes;
        }

        SceneMode::General
    }
}
