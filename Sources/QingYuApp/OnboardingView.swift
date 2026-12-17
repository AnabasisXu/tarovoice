import SwiftUI
import QingYuCore

struct OnboardingView: View {
    @ObservedObject var viewModel: AppViewModel
    @State private var step: Int
    @State private var keyDraft = ""
    @State private var appIDDraft = ""

    private let featuredModes: [ASREngineMode] = [
        .localQwenHTTP,
        .aliyunQwen,
        .volcengineDoubao,
        .googleGemini
    ]
    private let moreModes: [ASREngineMode] = [
        .googleCloudSTT,
        .openai,
        .groq,
        .deepgram,
        .openAICompatibleCloud
    ]

    init(viewModel: AppViewModel, initialStep: Int = 0) {
        self.viewModel = viewModel
        _step = State(initialValue: max(0, min(2, initialStep)))
    }

    private var activeMode: ASREngineMode { viewModel.settings.asrMode }

    var body: some View {
        VStack(spacing: 0) {
            // Header + step indicator
            VStack(alignment: .leading, spacing: 14) {
                HStack(spacing: 12) {
                    QingYuLogoMark(size: 40)
                    VStack(alignment: .leading, spacing: 2) {
                        Text("欢迎使用清语输入法")
                            .font(.system(size: 18, weight: .bold))
                            .foregroundStyle(QingYuTheme.ink)
                        Text("TaroBird 系列 · 3 步完成设置，像说话一样自然写中文")
                            .font(.system(size: 12.5))
                            .foregroundStyle(QingYuTheme.inkSecondary)
                    }
                    Spacer()
                }

                HStack(spacing: 8) {
                    stepPill(index: 0, title: "1. 选识别引擎")
                    stepPill(index: 1, title: "2. 快捷键与权限")
                    stepPill(index: 2, title: "3. 开始使用")
                }
            }
            .padding(.horizontal, 26)
            .padding(.top, 22)
            .padding(.bottom, 16)
            .background(QingYuTheme.sidebar)

            Divider().overlay(QingYuTheme.border)

            // Body
            Group {
                switch step {
                case 0: stepEngine
                case 1: stepHotkeyAndPermissions
                default: stepReady
                }
            }
            .padding(.horizontal, 26)
            .padding(.vertical, 20)
            .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
            .background(QingYuTheme.canvas)

            Divider().overlay(QingYuTheme.border)

            // Footer
            HStack {
                Button("跳过，先去试写区") {
                    viewModel.completeOnboarding()
                }
                .font(.system(size: 12.5, weight: .medium))
                .foregroundStyle(QingYuTheme.inkSecondary)
                .buttonStyle(.plain)

                Spacer()

                if step > 0 {
                    Button("上一步") {
                        step -= 1
                    }
                    .buttonStyle(.bordered)
                }

                if step < 2 {
                    Button("下一步") {
                        step += 1
                    }
                    .font(.system(size: 13, weight: .semibold))
                    .foregroundStyle(QingYuTheme.accentButtonFg)
                    .padding(.horizontal, 18)
                    .padding(.vertical, 7)
                    .background(RoundedRectangle(cornerRadius: 8, style: .continuous).fill(QingYuTheme.accentButtonBg))
                    .buttonStyle(.plain)
                } else {
                    Button("开始使用清语") {
                        viewModel.completeOnboarding()
                    }
                    .font(.system(size: 13, weight: .semibold))
                    .foregroundStyle(QingYuTheme.accentButtonFg)
                    .padding(.horizontal, 20)
                    .padding(.vertical, 7)
                    .background(RoundedRectangle(cornerRadius: 8, style: .continuous).fill(QingYuTheme.accentButtonBg))
                    .buttonStyle(.plain)
                }
            }
            .padding(.horizontal, 26)
            .padding(.vertical, 14)
            .background(QingYuTheme.surface)
        }
        .frame(width: 700, height: 550)
        .onChange(of: viewModel.cloudConfig(for: activeMode)) { _, _ in
            keyDraft = ""
            appIDDraft = ""
        }
        .onChange(of: viewModel.settings.asrMode) { _, _ in
            keyDraft = ""
            appIDDraft = ""
        }
    }

    private func stepPill(index: Int, title: String) -> some View {
        let current = step == index
        let done = step > index
        return Button {
            step = index
        } label: {
            HStack(spacing: 5) {
                if done {
                    Image(systemName: "checkmark.circle.fill")
                        .font(.system(size: 11.5))
                        .foregroundStyle(QingYuTheme.success)
                }
                Text(title)
                    .font(.system(size: 12, weight: current ? .semibold : .medium))
                    .foregroundStyle(current ? QingYuTheme.ink : QingYuTheme.inkSecondary)
            }
            .padding(.horizontal, 12)
            .padding(.vertical, 6)
            .frame(maxWidth: .infinity)
            .background(
                RoundedRectangle(cornerRadius: 8, style: .continuous)
                    .fill(current ? QingYuTheme.surface : Color.clear)
            )
            .overlay(
                RoundedRectangle(cornerRadius: 8, style: .continuous)
                    .strokeBorder(current ? QingYuTheme.accentBorder : QingYuTheme.border, lineWidth: 1)
            )
        }
        .buttonStyle(.plain)
    }

    private var stepEngine: some View {
        VStack(alignment: .leading, spacing: 14) {
            VStack(alignment: .leading, spacing: 3) {
                Text("选择语音识别方式")
                    .font(.system(size: 15.5, weight: .semibold))
                    .foregroundStyle(QingYuTheme.ink)
                Text("想免费且音频不出电脑选「本机千问」；不想装模型，选任一在线服务粘贴 API Key 就能立刻用。")
                    .font(.system(size: 12.5))
                    .foregroundStyle(QingYuTheme.inkSecondary)
            }

            LazyVGrid(columns: [GridItem(.flexible(), spacing: 10), GridItem(.flexible(), spacing: 10)], spacing: 10) {
                ForEach(featuredModes) { mode in
                    featuredCard(mode)
                }
            }

            HStack(spacing: 6) {
                Text("更多在线：")
                    .font(.system(size: 11.5, weight: .medium))
                    .foregroundStyle(QingYuTheme.inkTertiary)
                ForEach(moreModes) { mode in
                    let active = activeMode == mode
                    Button {
                        viewModel.selectASRProvider(mode)
                    } label: {
                        Text(mode.shortTitle)
                            .font(.system(size: 11.5, weight: active ? .semibold : .medium))
                            .foregroundStyle(active ? QingYuTheme.accentButtonFg : QingYuTheme.inkSecondary)
                            .padding(.horizontal, 9)
                            .padding(.vertical, 4)
                            .background(Capsule().fill(active ? QingYuTheme.accentButtonBg : QingYuTheme.surface))
                            .overlay(Capsule().strokeBorder(active ? QingYuTheme.accentButtonBg : QingYuTheme.border, lineWidth: 1))
                    }
                    .buttonStyle(.plain)
                }
            }

            if activeMode.isCloud {
                inlineCloudSetup(for: activeMode)
            } else {
                HStack(spacing: 10) {
                    Image(systemName: viewModel.engineHealth.isHealthy ? "checkmark.circle.fill" : "info.circle.fill")
                        .foregroundStyle(viewModel.engineHealth.isHealthy ? QingYuTheme.success : QingYuTheme.accent)
                    Text(viewModel.engineHealth.isHealthy
                         ? "已检测到本机 Qwen3-ASR 服务（\(viewModel.engineHealth.detail)），点「下一步」即可。"
                         : "默认连接 http://127.0.0.1:8412。如果还没启动本机服务，也可以点上方任意在线服务，或先去试写区体验排版与词库。")
                        .font(.system(size: 12))
                        .foregroundStyle(QingYuTheme.inkSecondary)
                        .fixedSize(horizontal: false, vertical: true)
                    Spacer()
                }
                .padding(12)
                .background(RoundedRectangle(cornerRadius: 10, style: .continuous).fill(QingYuTheme.surface))
                .overlay(RoundedRectangle(cornerRadius: 10, style: .continuous).strokeBorder(QingYuTheme.border, lineWidth: 1))
            }
        }
    }

    private func featuredCard(_ mode: ASREngineMode) -> some View {
        let active = activeMode == mode
        let note: String = {
            switch mode {
            case .localQwenHTTP: return "复用本机 127.0.0.1:8412，完全离线"
            case .aliyunQwen: return "国内直连，中文与方言准确度高"
            case .volcengineDoubao: return "豆包极速版，日常口语表现优秀"
            case .googleGemini: return "原生多模态，中英混排与技术词强"
            default: return mode.subtitle
            }
        }()
        return Button {
            viewModel.selectASRProvider(mode)
        } label: {
            VStack(alignment: .leading, spacing: 6) {
                HStack {
                    Image(systemName: mode.symbolName)
                        .font(.system(size: 14, weight: .semibold))
                        .foregroundStyle(active ? QingYuTheme.accent : QingYuTheme.inkSecondary)
                    Text(mode.shortTitle)
                        .font(.system(size: 13.5, weight: .semibold))
                        .foregroundStyle(QingYuTheme.ink)
                    Spacer()
                    PillTag(
                        text: mode.badge,
                        foreground: mode.isCloud ? QingYuTheme.accent : QingYuTheme.success,
                        background: mode.isCloud ? QingYuTheme.accentSoft : QingYuTheme.successSoft
                    )
                }
                Text(note)
                    .font(.system(size: 12))
                    .foregroundStyle(QingYuTheme.inkSecondary)
                    .lineLimit(1)
            }
            .padding(13)
            .frame(maxWidth: .infinity, alignment: .leading)
            .background(
                RoundedRectangle(cornerRadius: 11, style: .continuous)
                    .fill(active ? QingYuTheme.accentSoft.opacity(0.65) : QingYuTheme.surface)
            )
            .overlay(
                RoundedRectangle(cornerRadius: 11, style: .continuous)
                    .strokeBorder(active ? QingYuTheme.accentBorder : QingYuTheme.border, lineWidth: active ? 1.5 : 1)
            )
        }
        .buttonStyle(.plain)
    }

    private func inlineCloudSetup(for mode: ASREngineMode) -> some View {
        let hasKey = viewModel.hasConfiguredSecret(for: mode, slot: .primary)
        let consented = viewModel.settings.isUploadConsented(for: mode)
        let cfg = viewModel.cloudConfig(for: mode)
        return VStack(alignment: .leading, spacing: 8) {
            HStack {
                Text("快速填入 \(mode.shortTitle) API Key（可选，稍后也能在设置填写）")
                    .font(.system(size: 12, weight: .semibold))
                    .foregroundStyle(QingYuTheme.ink)
                Spacer()
                if let urlStr = mode.consoleURLString, let url = URL(string: urlStr) {
                    Link(destination: url) {
                        Label("获取 Key", systemImage: "arrow.up.right.square")
                            .font(.system(size: 11.5, weight: .medium))
                            .foregroundStyle(QingYuTheme.accent)
                    }
                }
            }
            if cfg.credentialMode == .environment {
                Text("当前已设为环境变量模式（\(cfg.apiKeyEnvVar)），可在「识别与润色」中切换为钥匙串保存。")
                    .font(.system(size: 11.5))
                    .foregroundStyle(QingYuTheme.inkSecondary)
            } else {
                if mode == .volcengineDoubao && cfg.volcAuthMode == .appKeyPair {
                    SecureField("粘贴 App ID", text: $appIDDraft)
                        .textFieldStyle(.roundedBorder)
                }
                HStack(spacing: 8) {
                    SecureField(hasKey ? "已保存（可留空继续）" : "粘贴 \(mode.shortTitle) API Key（\(cfg.credentialMode.title)）", text: $keyDraft)
                        .textFieldStyle(.roundedBorder)
                    Button("保存") {
                        if mode == .volcengineDoubao && cfg.volcAuthMode == .appKeyPair && !appIDDraft.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty {
                            guard viewModel.saveSecret(appIDDraft, for: mode, slot: .secondary) else { return }
                            appIDDraft = ""
                        }
                        if viewModel.saveSecret(keyDraft, for: mode, slot: .primary) {
                            keyDraft = ""
                        }
                    }
                    .font(.system(size: 12, weight: .semibold))
                    .foregroundStyle(QingYuTheme.accentButtonFg)
                    .padding(.horizontal, 12)
                    .padding(.vertical, 5.5)
                    .background(RoundedRectangle(cornerRadius: 7, style: .continuous).fill(QingYuTheme.accentButtonBg))
                    .buttonStyle(.plain)
                    .disabled(keyDraft.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty)
                    .opacity(keyDraft.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty ? 0.55 : 1)
                }
            }
            Toggle("允许向「\(viewModel.uploadRecipient(for: mode))」上传音频（密码/终端等隐私应用仍强制本机）", isOn: Binding(
                get: { consented },
                set: { viewModel.setUploadConsent($0, for: mode) }
            ))
            .font(.system(size: 11.5))
            .foregroundStyle(QingYuTheme.inkSecondary)
        }
        .padding(12)
        .background(RoundedRectangle(cornerRadius: 10, style: .continuous).fill(QingYuTheme.surface))
        .overlay(RoundedRectangle(cornerRadius: 10, style: .continuous).strokeBorder(QingYuTheme.border, lineWidth: 1))
    }

    private var stepHotkeyAndPermissions: some View {
        VStack(alignment: .leading, spacing: 12) {
            VStack(alignment: .leading, spacing: 7) {
                Text("选择语音输入快捷键")
                    .font(.system(size: 14.5, weight: .semibold))
                    .foregroundStyle(QingYuTheme.ink)
                HStack(spacing: 10) {
                    ForEach(HotkeyPreset.allCases) { preset in
                        let active = viewModel.settings.hotkeyPreset == preset
                        Button {
                            viewModel.selectHotkeyPreset(preset)
                        } label: {
                            VStack(alignment: .leading, spacing: 4) {
                                HStack {
                                    Text(preset.title)
                                        .font(.system(size: 13, weight: .semibold))
                                        .foregroundStyle(QingYuTheme.ink)
                                    Spacer()
                                    if active {
                                        Image(systemName: "checkmark.circle.fill")
                                            .foregroundStyle(QingYuTheme.accent)
                                    }
                                }
                                Text(preset.note)
                                    .font(.system(size: 11))
                                    .foregroundStyle(QingYuTheme.inkSecondary)
                                    .lineLimit(2)
                                    .fixedSize(horizontal: false, vertical: true)
                            }
                            .padding(11)
                            .frame(maxWidth: .infinity, minHeight: 66, alignment: .topLeading)
                            .background(RoundedRectangle(cornerRadius: 10, style: .continuous).fill(active ? QingYuTheme.accentSoft.opacity(0.65) : QingYuTheme.surface))
                            .overlay(RoundedRectangle(cornerRadius: 10, style: .continuous).strokeBorder(active ? QingYuTheme.accentBorder : QingYuTheme.border, lineWidth: active ? 1.5 : 1))
                        }
                        .buttonStyle(.plain)
                    }
                }
                if viewModel.hotkeyRegistrationFailed {
                    Label("当前快捷键与其他应用冲突，请换一个组合", systemImage: "exclamationmark.triangle.fill")
                        .font(.system(size: 11.5, weight: .medium))
                        .foregroundStyle(QingYuTheme.warning)
                }
            }

            HStack(spacing: 12) {
                VStack(alignment: .leading, spacing: 1) {
                    Text("说话结束后")
                        .font(.system(size: 13, weight: .semibold))
                        .foregroundStyle(QingYuTheme.ink)
                    Text(viewModel.settings.commitStyle == .directWithUndo ? "直接插入当前输入框，隐私应用先确认" : "先弹出简洁浮窗，编辑或按 ⌘↵ 后再上屏")
                        .font(.system(size: 11))
                        .foregroundStyle(QingYuTheme.inkSecondary)
                }
                Spacer()
                Picker("", selection: Binding(
                    get: { viewModel.settings.commitStyle },
                    set: { viewModel.settings.commitStyle = $0; viewModel.persistSettings() }
                )) {
                    Text("直接上屏").tag(CommitStyle.directWithUndo)
                    Text("浮窗先确认").tag(CommitStyle.candidateBar)
                }
                .pickerStyle(.segmented)
                .labelsHidden()
                .frame(width: 190)
            }
            .padding(.horizontal, 12)
            .padding(.vertical, 9)
            .background(RoundedRectangle(cornerRadius: 10, style: .continuous).fill(QingYuTheme.surface))
            .overlay(RoundedRectangle(cornerRadius: 10, style: .continuous).strokeBorder(QingYuTheme.border, lineWidth: 1))

            VStack(alignment: .leading, spacing: 7) {
                Text("开启系统权限（按快捷键直接出字需开启以下两项）")
                    .font(.system(size: 14.5, weight: .semibold))
                    .foregroundStyle(QingYuTheme.ink)

                permissionRow(
                    icon: "mic.fill",
                    title: "麦克风权限",
                    detail: "仅在你主动按下快捷键时录制语音，识别完成后立即清理临时音频。",
                    granted: viewModel.micPermission == .authorized,
                    buttonTitle: viewModel.micPermission == .denied ? "前往系统设置" : "允许麦克风",
                    action: {
                        if viewModel.micPermission == .denied {
                            viewModel.openMicrophoneSettings()
                        } else {
                            viewModel.requestMicrophonePermission()
                        }
                    }
                )

                permissionRow(
                    icon: "cursorarrow.click.2",
                    title: "辅助功能（自动上屏）",
                    detail: "用于把文字自动插入微信、备忘录、编辑器光标处；不开启也可自动复制到剪贴板。",
                    granted: viewModel.accessibilityTrusted,
                    buttonTitle: "前往开启",
                    action: { viewModel.requestAccessibilityPermission() }
                )
            }
        }
    }

    private func permissionRow(
        icon: String,
        title: String,
        detail: String,
        granted: Bool,
        buttonTitle: String,
        action: @escaping () -> Void
    ) -> some View {
        HStack(spacing: 12) {
            ZStack {
                RoundedRectangle(cornerRadius: 9, style: .continuous)
                    .fill(granted ? QingYuTheme.successSoft : QingYuTheme.surfaceSubtle)
                    .frame(width: 36, height: 36)
                Image(systemName: icon)
                    .font(.system(size: 15, weight: .semibold))
                    .foregroundStyle(granted ? QingYuTheme.success : QingYuTheme.inkSecondary)
            }
            VStack(alignment: .leading, spacing: 2) {
                Text(title)
                    .font(.system(size: 13.5, weight: .semibold))
                    .foregroundStyle(QingYuTheme.ink)
                Text(detail)
                    .font(.system(size: 11.5))
                    .foregroundStyle(QingYuTheme.inkSecondary)
                    .fixedSize(horizontal: false, vertical: true)
            }
            Spacer()
            if granted {
                PillTag(text: "已允许", foreground: QingYuTheme.success, background: QingYuTheme.successSoft, icon: "checkmark.circle.fill")
            } else {
                Button(buttonTitle, action: action)
                    .buttonStyle(.bordered)
                    .controlSize(.small)
            }
        }
        .padding(12)
        .background(RoundedRectangle(cornerRadius: 10, style: .continuous).fill(QingYuTheme.surface))
        .overlay(RoundedRectangle(cornerRadius: 10, style: .continuous).strokeBorder(QingYuTheme.border, lineWidth: 1))
    }

    private var stepReady: some View {
        VStack(spacing: 18) {
            Spacer(minLength: 4)
            QingYuLogoMark(size: 76)
                .shadow(color: Color.black.opacity(0.10), radius: 14, y: 6)

            VStack(spacing: 5) {
                Text(viewModel.isProviderQuickReady(activeMode) ? "引擎配置就绪" : "可先体验试写区")
                    .font(.system(size: 19, weight: .bold))
                    .foregroundStyle(QingYuTheme.ink)
                Text("语音输入需要可用的识别服务和麦克风权限，可在「识别与润色」中检查配置。")
                    .font(.system(size: 12.5))
                    .foregroundStyle(QingYuTheme.inkSecondary)
            }

            HStack(spacing: 10) {
                summaryChip(label: "当前引擎", value: activeMode.shortTitle, icon: activeMode.symbolName)
                summaryChip(label: "快捷键", value: viewModel.settings.hotkeyPreset.title, icon: "command")
                summaryChip(label: "安全保护", value: "隐私应用强制本机", icon: "lock.shield.fill")
            }

            let isDirect = viewModel.settings.commitStyle == .directWithUndo
            HStack(spacing: 12) {
                tipCard(num: "1", title: "在任意输入框按快捷键", detail: "悬窗实时显示录音与本地/云端标识")
                tipCard(num: "2", title: "安全整理不改原意", detail: "自动去口水词与标点，高风险不静默覆盖")
                tipCard(num: "3", title: isDirect ? "说完直接出字" : "确认后一键上屏", detail: isDirect ? "隐私应用会先确认，其他输入框默认直接插入" : "编辑或按 ⌘↵ 插入，切窗时自动防误贴")
            }
            Spacer(minLength: 4)
        }
        .frame(maxWidth: .infinity)
    }

    private func summaryChip(label: String, value: String, icon: String) -> some View {
        HStack(spacing: 7) {
            Image(systemName: icon)
                .font(.system(size: 12.5, weight: .semibold))
                .foregroundStyle(QingYuTheme.accent)
            VStack(alignment: .leading, spacing: 1) {
                Text(label).font(.system(size: 10.5)).foregroundStyle(QingYuTheme.inkTertiary)
                Text(value).font(.system(size: 12, weight: .semibold)).foregroundStyle(QingYuTheme.ink)
            }
        }
        .padding(.horizontal, 12)
        .padding(.vertical, 8)
        .background(RoundedRectangle(cornerRadius: 9, style: .continuous).fill(QingYuTheme.surface))
        .overlay(RoundedRectangle(cornerRadius: 9, style: .continuous).strokeBorder(QingYuTheme.border, lineWidth: 1))
    }

    private func tipCard(num: String, title: String, detail: String) -> some View {
        VStack(alignment: .leading, spacing: 4) {
            Text(num)
                .font(.system(size: 11, weight: .bold, design: .rounded))
                .foregroundStyle(QingYuTheme.accent)
                .frame(width: 20, height: 20)
                .background(Circle().fill(QingYuTheme.accentSoft))
            Text(title)
                .font(.system(size: 12.5, weight: .semibold))
                .foregroundStyle(QingYuTheme.ink)
            Text(detail)
                .font(.system(size: 11))
                .foregroundStyle(QingYuTheme.inkSecondary)
                .fixedSize(horizontal: false, vertical: true)
        }
        .padding(11)
        .frame(maxWidth: .infinity, alignment: .leading)
        .background(RoundedRectangle(cornerRadius: 9, style: .continuous).fill(QingYuTheme.surface))
        .overlay(RoundedRectangle(cornerRadius: 9, style: .continuous).strokeBorder(QingYuTheme.border, lineWidth: 1))
    }
}
