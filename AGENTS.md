# TaroVoice 开发提醒

新增或调整听写、识别引擎、润色、词库、配置或输出格式时，顺手检查 Mac 和 Windows 的 `qingyu-cli` 是否也需要同步。

- 两端入口分别是 `Sources/QingYuCLI/QingYuCLI.swift` 和 `windows/crates/qingyu-cli/src/main.rs`。留意命令参数、默认值、JSON 输出和退出码，尽量兼容已有脚本。
- 涉及 CLI 的改动，同步更新 `--help`、使用示例和相关测试。发版时用实际分发的 Mac CLI 压缩包和 Windows 包做一次冒烟测试。
