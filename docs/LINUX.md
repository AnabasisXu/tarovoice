# 清语 Linux 版（命令行）

Linux 版没有窗口，只有一个命令 `qingyu-cli`。按下快捷键说话，再按一次，整理好的文字就粘贴到当前窗口。词库、整理规则、识别服务和大模型润色都与 Mac、Windows 版相同。

支持 x64 和 arm64。程序是静态编译的，不挑发行版。

## 1. 安装

用 [Homebrew](https://brew.sh)：

~~~sh
brew install cloveric/tap/tarovoice-cli
~~~

也可以从 [Releases](https://github.com/cloveric/tarovoice/releases/latest) 下载 `QingYu-CLI-v版本号-linux-x64.tar.gz`（ARM 电脑选 `linux-arm64`），解压后运行：

~~~sh
sudo install -m 755 qingyu-cli /usr/local/bin/
~~~

录音、剪贴板和粘贴借用系统里常见的小工具，按自己的桌面安装：

| 用来 | X11 | Wayland（Sway、Hyprland 等） | Wayland（GNOME、KDE） |
| --- | --- | --- | --- |
| 录音 | `parec` 或 `arecord` | 同左 | 同左 |
| 剪贴板 | `xclip` 或 `xsel` | `wl-copy` | `wl-copy` |
| 粘贴 | `xdotool` | 不用装 | 允许一次，见下 |

~~~sh
# Debian、Ubuntu（X11 / Wayland）
sudo apt install pulseaudio-utils xclip xdotool
sudo apt install pulseaudio-utils wl-clipboard
# Fedora
sudo dnf install pulseaudio-utils wl-clipboard
# Arch
sudo pacman -S libpulse wl-clipboard
~~~

### 允许自动粘贴（GNOME、KDE 的 Wayland）

这两个桌面不接受程序发来的按键。运行一次下面的命令，允许当前登录的用户使用虚拟键盘，之后一直有效：

~~~sh
echo 'KERNEL=="uinput", SUBSYSTEM=="misc", TAG+="uaccess", OPTIONS+="static_node=uinput"' | sudo tee /etc/udev/rules.d/60-qingyu.rules
sudo modprobe uinput
sudo udevadm control --reload
sudo udevadm trigger --name-match=uinput
~~~

这样你运行的其他程序也能模拟按键。不想开放的话，把下面的 `--paste` 换成 `--copy`，说完自己按 Ctrl+V。要撤销就删掉这个文件，再重启电脑。

### 检查

运行 `qingyu-cli config` 会列出找到了哪些工具、还缺什么。

## 2. 准备识别

### 在本机识别

默认使用本机的 SenseVoice，录音不离开电脑。它需要 Node.js 18 以上，模型约 230 MB。安装包里附带了服务脚本 `sensevoice-worker.cjs`（用 Homebrew 安装时在 `$(brew --prefix)/share/tarovoice-cli/`）。先进到脚本所在的目录：

~~~sh
dir=~/.local/share/qingyu-asr
mkdir -p "$dir/sensevoice" && cp sensevoice-worker.cjs "$dir/" && cd "$dir"
npm install --no-fund --no-audit sherpa-onnx-node@1.13.8

model=https://huggingface.co/csukuangfj/sherpa-onnx-sense-voice-zh-en-ja-ko-yue-2024-07-17/resolve/2365baeacb507f821a0c8120fcee3d484dba7a07
curl -L --fail -o sensevoice/model.int8.onnx "$model/model.int8.onnx"
curl -L --fail -o sensevoice/tokens.txt "$model/tokens.txt"

node sensevoice-worker.cjs sensevoice
~~~

打不开 Hugging Face 时，可以从 GitHub 下载[同样的两个文件](https://github.com/k2-fsa/sherpa-onnx/releases/download/asr-models/sherpa-onnx-sense-voice-zh-en-ja-ko-yue-int8-2024-07-17.tar.bz2)，解压后把 `model.int8.onnx` 和 `tokens.txt` 放进 `sensevoice` 文件夹。

看到 `SenseVoice ready` 后，另开一个终端运行 `qingyu-cli health`，显示 `OK` 就可以用了。

要登录后自动启动，先按 Ctrl+C 停掉它，再运行：

~~~sh
mkdir -p ~/.config/systemd/user
cat > ~/.config/systemd/user/qingyu-asr.service <<EOF
[Unit]
Description=QingYu local speech recognition

[Service]
WorkingDirectory=$HOME/.local/share/qingyu-asr
ExecStart=$(command -v node) sensevoice-worker.cjs sensevoice
Restart=on-failure

[Install]
WantedBy=default.target
EOF
systemctl --user daemon-reload
systemctl --user enable --now qingyu-asr
~~~

停用：`systemctl --user disable --now qingyu-asr`。

内存小的电脑可以换 Paraformer 或 TinyASR，中英混说较多可以换 X-ASR，模型下载和区别见[本机识别](https://github.com/cloveric/tarovoice/blob/main/docs/LOCAL_ASR.md)。装好后告诉清语：

~~~sh
qingyu-cli config set engine paraformer   # 或 xasr、tinyasr、sensevoice
~~~

### 用在线服务

~~~sh
qingyu-cli providers                      # 有哪些
qingyu-cli config set engine groq
qingyu-cli key engine                     # 粘贴密钥，存进系统密钥环
qingyu-cli config set upload on           # 同意把录音发给它
~~~

存密钥要用 `secret-tool`（Debian、Ubuntu 的 `libsecret-tools`，Fedora、Arch 的 `libsecret`）。没有密钥环的机器可以改用环境变量：`qingyu-cli config set engine-key-env GROQ_API_KEY`。用快捷键启动时，变量要写在 `~/.config/environment.d/` 里，重新登录后生效。

## 3. 绑定快捷键

先在终端试一句，说完按回车：

~~~sh
qingyu-cli dictate
~~~

然后在系统里加一个自定义快捷键，命令填：

~~~sh
qingyu-cli dictate --toggle --paste
~~~

按一次开始，再按一次结束并粘贴。文字也会留在剪贴板。

- **GNOME**：设置 → 键盘 → 查看及自定义快捷键 → 自定义快捷键
- **KDE Plasma**：系统设置 → 快捷键 → 添加命令
- **Sway**：`bindsym $mod+grave exec qingyu-cli dictate --toggle --paste`
- **Hyprland**：`bind = SUPER, grave, exec, qingyu-cli dictate --toggle --paste`

如果快捷键没有反应，把 `qingyu-cli` 换成完整路径（`command -v qingyu-cli` 可以看到）。

**往终端里说话**，另绑一个键，把 `--paste` 换成 `--terminal`。它按 Ctrl+Shift+V，并把换行改成空格，不会替你按回车。

**按住说话**，Sway 和 Hyprland 可以分别设置按下和松开：

~~~
# Sway
bindsym --no-repeat $mod+grave exec qingyu-cli dictate --paste
bindsym --release $mod+grave exec qingyu-cli dictate --stop
# Hyprland
bind = SUPER, grave, exec, qingyu-cli dictate --paste
bindr = SUPER, grave, exec, qingyu-cli dictate --stop
~~~

`qingyu-cli dictate --cancel` 放弃正在进行的录音，也可以绑一个键。

## 4. 润色和词库

本机规则会去掉口水词、整理数字和标点，不需要设置。想让大模型再润色一遍：

~~~sh
qingyu-cli config set polish-service deepseek
qingyu-cli key polish
qingyu-cli config set polish on           # 识别出的文字会发给它
~~~

用本机的 Ollama 或自己的中转服务：

~~~sh
qingyu-cli config set polish-service custom
qingyu-cli config set polish-url http://127.0.0.1:11434/v1
qingyu-cli config set polish-model 模型名
qingyu-cli config set polish on
~~~

加词时可以把常被听错的写法放在后面：

~~~sh
qingyu-cli word add 云栖木 云西木
~~~

全部设置见 `qingyu-cli --help`。

## 数据放在哪里

- 设置和词库在 `~/.config/QingYuIME/`，密钥在系统密钥环。
- 录音在 `~/.cache/QingYuIME/audio/`，识别完就删除。识别服务出错时会留下，方便用 `qingyu-cli transcribe 文件` 重试，最多 7 天。
- 命令行版不保存听写记录，也不会把说的内容写进系统日志或通知。
