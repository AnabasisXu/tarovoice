# 参与贡献（Contributing）

感谢你关注 **清语 · QingYu（TaroBird Voice）**！无论是修复 Bug、实测某家在线 ASR 接口、补充真实评测数据脚本，还是改进中文排版与 UI 细节，都非常欢迎。

## 开发环境

- macOS 14.0+
- Xcode 16+（或包含 Swift 6 工具链的 Command Line Tools）
- Python 3（仅用于运行 `eval/` 测试与评测脚本）
- 零第三方 Swift 包依赖

## 常用开发命令

```bash
# 运行全部 Swift 单元测试（纯离线，不触碰钥匙串）
swift test

# 验证 Swift 6 严格并发模式编译
swift build -Xswiftc -swift-version -Xswiftc 6

# 运行评测脚本单元测试
python3 -B -m unittest discover -s eval -p 'test*.py'

# 打包应用并离线渲染最新预览图
./scripts/build-app.sh debug
./dist/QingYu.app/Contents/MacOS/QingYuApp --render-previews /tmp/qingyu-previews
```

## 改动与 PR 规范

1. **严守隐私与零依赖边界**：
   - 不要在代码中硬编码或提交任何真实 API Key、个人用户名、本机绝对路径或真实录音文件。
   - 不要引入需要外部下载的第三方 Swift 依赖（除非先在 Issue 中达成共识）。
   - 云端 ASR 适配器必须强制 HTTPS、挂载 `NoRedirectDelegate`、脱敏错误信息，并受 `allowExternalUpload` / `consentedCloudProviders` 保护。
2. **测试不可触碰真实网络或钥匙串**：
   - 新增云端测试请使用 `URLProtocol` Stub（参考 `Tests/QingYuCoreTests/CloudASRProviderTests.swift`）。
   - 新增 ViewModel 测试请传入 `enableSystemHooks: false` 与 `InMemorySecretStore()`。
3. **UI 规范**：
   - 复用 `QingYuTheme` 动态配色令牌，同时兼顾浅色与深色模式，避免仅用颜色传达状态。
   - 涉及 UI 改动请在 PR 中附上改前/改后渲染图。
