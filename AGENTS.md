# TaroVoice 开发提醒

新增或调整听写、识别引擎、润色、词库、配置或输出格式时，顺手检查 Mac 和 Windows 的 `qingyu-cli` 是否也需要同步。

- 两端入口分别是 `Sources/QingYuCLI/QingYuCLI.swift` 和 `windows/crates/qingyu-cli/src/main.rs`。留意命令参数、默认值、JSON 输出和退出码，尽量兼容已有脚本。
- Linux 版只有命令行，用的是同一个 Rust CLI，听写、设置和密钥命令在 `windows/crates/qingyu-cli/src/linux/`。改动这些命令时同步 `docs/LINUX.md`，并在 Linux 上运行 `eval/linux_desktop.py`。
- 涉及 CLI 的改动，同步更新 `--help`、使用示例和相关测试。发版时用实际分发的 Mac CLI 压缩包、Windows 包和 Linux 压缩包各做一次冒烟测试。

## 跨平台复测

涉及 Mac 和 Windows 的行为变更时，主动安排两端真机复测，分别说明设备、实际运行的版本或代码、结果和未覆盖项。区分逻辑回放、真机模块测试与整包端到端测试。

- 涉及焦点或上屏时，用空白测试窗口和合成文本验证正常切回、切换中被抢焦点和目标关闭。回读目标框与其他框，确认文字只到达预期位置。
- 需要真实粘贴时，使用隔离的测试剪贴板或专用测试环境，只操作合成内容。退出测试进程前核对恢复结果，尤其注意终端与普通应用的恢复延时不同。
