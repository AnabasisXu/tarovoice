import SwiftUI
import QingYuCore

struct EnginesView: View {
    @ObservedObject var viewModel: AppViewModel
    @State private var primaryDraft = ""
    @State private var secondaryDraft = ""
    @State private var showAdvanced = false
    @State private var showLocalAdvanced = false

    private var cloudColumns: [GridItem] {
        [GridItem(.adaptive(minimum: QingYuTheme.largeText ? 238 : 202), spacing: 12)]
    }

    private var activeMode: ASREngineMode { viewModel.settings.asrMode }

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 18) {
                header

                // 1. Speech Recognition (Local + 8 Cloud Providers)
                SectionCard(padding: 18) {
                    VStack(alignment: .leading, spacing: 14) {
                        HStack {
                            Label(uiText("语音识别（ASR）"), systemImage: "waveform")
                                .font(.qingYu(.editor, weight: .semibold))
                                .foregroundStyle(QingYuTheme.ink)
                            Spacer()
                            Button {
                                Task { await viewModel.refreshEngineHealth() }
                            } label: {
                                Label(
                                    viewModel.isCheckingHealth ? uiText("检测中…") : (activeMode.isCloud ? uiText("检查配置") : uiText("测试连接")),
                                    systemImage: "arrow.clockwise"
                                )
                                .font(.qingYu(.action, weight: .medium))
                                .foregroundStyle(QingYuTheme.accent)
                                .padding(.horizontal, 10)
                                .padding(.vertical, 5)
                                .background(Capsule().fill(QingYuTheme.accentSoft))
                            }
                            .buttonStyle(.plain)
                            .disabled(viewModel.isCheckingHealth)
                        }

                        // Local offline card
                        VStack(alignment: .leading, spacing: 6) {
                            Text(uiText("本地离线 · 免费且音频不出电脑"))
                                .font(.qingYu(.note, weight: .semibold))
                                .foregroundStyle(QingYuTheme.inkTertiary)
                            localProviderCard
                        }

                        // Online cloud grid
                        VStack(alignment: .leading, spacing: 8) {
                            HStack(spacing: 6) {
                                Text(uiText("在线云端 · 免装模型，粘贴 API Key 即用"))
                                    .font(.qingYu(.note, weight: .semibold))
                                    .foregroundStyle(QingYuTheme.inkTertiary)
                                Spacer()
                                Text(uiText("所有云端默认关闭，需逐项授权"))
                                    .font(.qingYu(.caption))
                                    .foregroundStyle(QingYuTheme.inkTertiary)
                            }
                            LazyVGrid(columns: cloudColumns, spacing: 10) {
                                ForEach(ASREngineMode.cloudProviders) { mode in
                                    cloudProviderCard(mode)
                                }
                            }
                        }

                        Divider().overlay(QingYuTheme.border)

                        // Focused configuration panel for the selected engine
                        if activeMode == .localQwenHTTP {
                            localConfigPanel
                        } else {
                            cloudConfigPanel(for: activeMode)
                        }
                    }
                }

                // 2. Rewrite Section (Optional text-only polish)
                rewriteSection
            }
            .padding(24)
        }
        .onAppear {
            if activeMode.isCloud {
                viewModel.refreshSecretPresence(for: activeMode)
            }
        }
        .onChange(of: viewModel.cloudConfig(for: activeMode).credentialMode) { _, _ in
            primaryDraft = ""
            secondaryDraft = ""
        }
        .onChange(of: viewModel.cloudConfig(for: activeMode).volcAuthMode) { _, _ in
            primaryDraft = ""
            secondaryDraft = ""
        }
        .onChange(of: viewModel.cloudConfig(for: activeMode).endpoint) { _, _ in
            primaryDraft = ""
            secondaryDraft = ""
        }
        .onChange(of: viewModel.settings.asrMode) { _, newMode in
            primaryDraft = ""
            secondaryDraft = ""
            showAdvanced = false
            if newMode.isCloud {
                viewModel.refreshSecretPresence(for: newMode)
            }
        }
    }

    private var header: some View {
        HStack(alignment: .top, spacing: 12) {
            VStack(alignment: .leading, spacing: 4) {
                Text(uiText("识别与润色引擎"))
                    .font(.qingYu(.title, weight: .bold))
                    .foregroundStyle(QingYuTheme.ink)
                Text(uiText("本地免费离线与主流在线识别自由切换。密钥仅存于本机钥匙串、内存或环境变量，绝不写入配置文件。"))
                    .font(.qingYu(.body))
                    .foregroundStyle(QingYuTheme.inkSecondary)
            }
            Spacer()
            Button {
                viewModel.showOnboarding = true
            } label: {
                Label(uiText("快速上手向导"), systemImage: "sparkles")
                    .font(.qingYu(.action, weight: .medium))
                    .foregroundStyle(QingYuTheme.ink)
                    .padding(.horizontal, 12)
                    .padding(.vertical, 6)
                    .background(RoundedRectangle(cornerRadius: 8, style: .continuous).fill(QingYuTheme.surface))
                    .overlay(RoundedRectangle(cornerRadius: 8, style: .continuous).strokeBorder(QingYuTheme.border, lineWidth: 1))
            }
            .buttonStyle(.plain)
        }
    }

    private var localProviderCard: some View {
        let mode = ASREngineMode.localQwenHTTP
        let active = activeMode == mode
        let localReady = active && viewModel.engineHealth.isHealthy && viewModel.engineHealth.location == .local
        return Button {
            viewModel.selectASRProvider(mode)
        } label: {
            HStack(spacing: 12) {
                ZStack {
                    RoundedRectangle(cornerRadius: 9, style: .continuous)
                        .fill(active ? QingYuTheme.accentButtonBg : QingYuTheme.surface)
                        .frame(width: 36, height: 36)
                        .overlay(RoundedRectangle(cornerRadius: 9, style: .continuous).strokeBorder(QingYuTheme.border, lineWidth: active ? 0 : 1))
                    Image(systemName: mode.symbolName)
                        .font(.qingYu(.editor, weight: .semibold))
                        .foregroundStyle(active ? QingYuTheme.accentButtonFg : QingYuTheme.inkSecondary)
                }
                VStack(alignment: .leading, spacing: 2) {
                    HStack(spacing: 8) {
                        Text(mode.title)
                            .font(.qingYu(.body, weight: .semibold))
                            .foregroundStyle(QingYuTheme.ink)
                        PillTag(
                            text: mode.badge,
                            foreground: QingYuTheme.success,
                            background: QingYuTheme.successSoft
                        )
                    }
                    Text(mode.subtitle)
                        .font(.qingYu(.action))
                        .foregroundStyle(QingYuTheme.inkSecondary)
                        .lineLimit(1)
                }
                Spacer()
                if localReady {
                    PillTag(
                        text: uiText("本机已就绪"),
                        foreground: QingYuTheme.success,
                        background: QingYuTheme.successSoft,
                        icon: "checkmark.circle.fill"
                    )
                }
                Image(systemName: active ? "checkmark.circle.fill" : "circle")
                    .font(.qingYu(.heading))
                    .foregroundStyle(active ? QingYuTheme.accent : QingYuTheme.borderStrong)
            }
            .padding(12)
            .frame(maxWidth: .infinity, alignment: .leading)
            .background(
                RoundedRectangle(cornerRadius: 11, style: .continuous)
                    .fill(active ? QingYuTheme.accentSoft.opacity(0.65) : QingYuTheme.surfaceSubtle.opacity(0.55))
            )
            .overlay(
                RoundedRectangle(cornerRadius: 11, style: .continuous)
                    .strokeBorder(active ? QingYuTheme.accentBorder : QingYuTheme.border, lineWidth: active ? 1.4 : 1)
            )
        }
        .buttonStyle(.plain)
        .accessibilityLabel(uiText("选择\(mode.title)"))
    }

    private func cloudProviderCard(_ mode: ASREngineMode) -> some View {
        let active = activeMode == mode
        let ready = viewModel.isProviderQuickReady(mode)
        let summary = compactSummary(for: mode)
        return Button {
            viewModel.selectASRProvider(mode)
        } label: {
            VStack(alignment: .leading, spacing: 7) {
                HStack(spacing: 6) {
                    Image(systemName: mode.symbolName)
                        .font(.qingYu(.body, weight: .semibold))
                        .foregroundStyle(active ? QingYuTheme.accent : QingYuTheme.inkSecondary)
                    Spacer()
                    if ready {
                        PillTag(
                            text: uiText("已就绪"),
                            foreground: QingYuTheme.success,
                            background: QingYuTheme.successSoft,
                            icon: "checkmark"
                        )
                    } else {
                        Text(mode.badge)
                            .font(.qingYu(.caption, weight: .medium))
                            .foregroundStyle(active ? QingYuTheme.accent : QingYuTheme.inkTertiary)
                            .padding(.horizontal, 6)
                            .padding(.vertical, 2)
                            .background(Capsule().fill(active ? QingYuTheme.surface : QingYuTheme.surfaceSubtle))
                    }
                }
                HStack(spacing: 4) {
                    Text(mode.shortTitle)
                        .font(.qingYu(.body, weight: .semibold))
                        .foregroundStyle(QingYuTheme.ink)
                        .lineLimit(1)
                    if active {
                        Spacer()
                        Image(systemName: "checkmark.circle.fill")
                            .font(.qingYu(.body))
                            .foregroundStyle(QingYuTheme.accent)
                    }
                }
                Text(summary)
                    .font(.qingYu(.caption))
                    .foregroundStyle(QingYuTheme.inkSecondary)
                    .lineLimit(2)
                    .multilineTextAlignment(.leading)
                    .fixedSize(horizontal: false, vertical: true)
            }
            .padding(11)
            .frame(maxWidth: .infinity, minHeight: QingYuTheme.largeText ? 122 : 108, alignment: .topLeading)
            .background(
                RoundedRectangle(cornerRadius: 10, style: .continuous)
                    .fill(active ? QingYuTheme.accentSoft.opacity(0.65) : QingYuTheme.surface)
            )
            .overlay(
                RoundedRectangle(cornerRadius: 10, style: .continuous)
                    .strokeBorder(active ? QingYuTheme.accentBorder : QingYuTheme.border, lineWidth: active ? 1.4 : 1)
            )
        }
        .buttonStyle(.plain)
        .accessibilityLabel(uiText("选择\(mode.title)"))
    }

    private func compactSummary(for mode: ASREngineMode) -> String {
        let selected = viewModel.cloudConfig(for: mode).model
        switch mode {
        case .aliyunQwen: return uiText("\(selected) · 中文与方言")
        case .volcengineDoubao: return uiText("豆包极速版 · 口语与混排佳")
        case .googleGemini: return uiText("\(selected) · 原生音频理解")
        case .googleCloudSTT: return uiText("Speech v1 · 稳定多语标准转写")
        case .openai: return uiText("\(selected) · 多语言")
        case .groq: return uiText("\(selected) · 语音转写")
        case .deepgram: return uiText("\(selected) · 智能标点")
        case .openAICompatibleCloud: return uiText("任意 OpenAI 兼容或本机服务")
        case .localQwenHTTP: return uiText("本机离线")
        }
    }

    private var localConfigPanel: some View {
        VStack(alignment: .leading, spacing: 10) {
            LocalSetupView(viewModel: viewModel, compact: true)
                .frame(maxWidth: .infinity)
                .padding(.vertical, 8)

            DisclosureGroup(uiText("本机服务地址（高级）"), isExpanded: $showLocalAdvanced) {
                VStack(alignment: .leading, spacing: 8) {
                    labeledField(uiText("本机服务地址（仅限 127.0.0.1 / localhost）"), text: Binding(
                        get: { viewModel.settings.localQwenURL },
                        set: { viewModel.settings.localQwenURL = $0; viewModel.persistSettings() }
                    ))
                    Button(uiText("恢复默认地址")) {
                        viewModel.settings.localQwenURL = LocalQwenASRClient.sharedAddress
                        viewModel.persistSettings()
                        Task { await viewModel.refreshEngineHealth() }
                    }
                }
                .padding(.top, 8)
            }
            .font(.qingYu(.action, weight: .medium))
            .foregroundStyle(QingYuTheme.inkSecondary)
        }
        .padding(14)
        .background(RoundedRectangle(cornerRadius: 10, style: .continuous).fill(QingYuTheme.surfaceSubtle.opacity(0.6)))
        .overlay(RoundedRectangle(cornerRadius: 10, style: .continuous).strokeBorder(QingYuTheme.border, lineWidth: 1))
    }

    private func cloudConfigPanel(for mode: ASREngineMode) -> some View {
        let cfg = viewModel.cloudConfig(for: mode)
        let consented = viewModel.settings.isUploadConsented(for: mode)
        let hasPrimary = viewModel.hasConfiguredSecret(for: mode, slot: .primary)
        let hasSecondary = viewModel.hasConfiguredSecret(for: mode, slot: .secondary)
        let isLoopbackCustom = mode == .openAICompatibleCloud
            && ["127.0.0.1", "localhost", "::1", "[::1]"].contains(URL(string: cfg.endpoint)?.host?.lowercased() ?? "")

        return VStack(alignment: .leading, spacing: 12) {
            HStack(alignment: .center, spacing: 8) {
                Image(systemName: mode.symbolName)
                    .font(.qingYu(.section, weight: .semibold))
                    .foregroundStyle(QingYuTheme.accent)
                Text(mode.title)
                    .font(.qingYu(.section, weight: .semibold))
                    .foregroundStyle(QingYuTheme.ink)
                PillTag(
                    text: viewModel.engineHealth.title,
                    foreground: viewModel.engineHealth.isHealthy ? QingYuTheme.success : QingYuTheme.warning,
                    background: viewModel.engineHealth.isHealthy ? QingYuTheme.successSoft : QingYuTheme.warningSoft,
                    icon: viewModel.engineHealth.isHealthy ? "checkmark.circle.fill" : "exclamationmark.triangle.fill"
                )
                Spacer()
                if let urlStr = mode.consoleURLString, let url = URL(string: urlStr) {
                    Link(destination: url) {
                        Label(mode.consoleLabel, systemImage: "arrow.up.right.square")
                            .font(.qingYu(.action, weight: .medium))
                            .foregroundStyle(QingYuTheme.accent)
                    }
                }
            }

            // Explicit per-provider consent + privacy assurance
            if !isLoopbackCustom {
                HStack(alignment: .center, spacing: 10) {
                    Toggle(uiText("允许向「\(viewModel.uploadRecipient(for: mode))」上传音频"), isOn: Binding(
                        get: { consented },
                        set: { viewModel.setUploadConsent($0, for: mode) }
                    ))
                    .font(.qingYu(.action, weight: .semibold))
                    .foregroundStyle(QingYuTheme.ink)
                    Spacer()
                    PillTag(
                        text: uiText("隐私应用仍强制本机"),
                        foreground: QingYuTheme.success,
                        background: QingYuTheme.successSoft,
                        icon: "lock.shield.fill"
                    )
                }
                .padding(10)
                .background(RoundedRectangle(cornerRadius: 9, style: .continuous).fill(consented ? QingYuTheme.surface : QingYuTheme.warningSoft.opacity(0.65)))
                .overlay(RoundedRectangle(cornerRadius: 9, style: .continuous).strokeBorder(consented ? QingYuTheme.border : QingYuTheme.warningBorder, lineWidth: 1))

                // Storage mode picker
                VStack(alignment: .leading, spacing: 6) {
                    HStack(spacing: 10) {
                        Text(uiText("密钥存放方式"))
                            .font(.qingYu(.action, weight: .medium))
                            .foregroundStyle(QingYuTheme.inkSecondary)
                        Picker("", selection: Binding(
                            get: { cfg.credentialMode },
                            set: { newStorage in
                                viewModel.updateCloudConfig(for: mode) { $0.credentialMode = newStorage }
                                if newStorage == .keychain {
                                    viewModel.refreshSecretPresence(for: mode)
                                }
                                Task { await viewModel.refreshEngineHealth() }
                            }
                        )) {
                            ForEach(CredentialStorageMode.allCases) { m in
                                Text(m.title).tag(m)
                            }
                        }
                        .pickerStyle(.segmented)
                        .labelsHidden()
                        .frame(maxWidth: 344)
                        Spacer()
                    }
                    Text(cfg.credentialMode.subtitle)
                        .font(.qingYu(.caption))
                        .foregroundStyle(QingYuTheme.inkTertiary)
                }

                // Volcengine auth mode toggle
                if mode == .volcengineDoubao {
                    HStack(spacing: 10) {
                        Text(uiText("火山鉴权方式"))
                            .font(.qingYu(.action, weight: .medium))
                            .foregroundStyle(QingYuTheme.inkSecondary)
                        Picker("", selection: Binding(
                            get: { cfg.volcAuthMode },
                            set: { newAuth in
                                viewModel.updateCloudConfig(for: mode) { $0.volcAuthMode = newAuth }
                                Task { await viewModel.refreshEngineHealth() }
                            }
                        )) {
                            ForEach(VolcengineAuthMode.allCases) { a in
                                Text(a.title).tag(a)
                            }
                        }
                        .pickerStyle(.segmented)
                        .labelsHidden()
                        .frame(maxWidth: 344)
                        Spacer()
                    }
                }

                // Key input (empty by default; never read back into UI)
                if cfg.credentialMode == .environment {
                    HStack(spacing: 12) {
                        labeledField(uiText("API Key 环境变量名"), text: Binding(
                            get: { cfg.apiKeyEnvVar },
                            set: { val in viewModel.updateCloudConfig(for: mode) { $0.apiKeyEnvVar = val } }
                        ))
                        if mode == .volcengineDoubao && cfg.volcAuthMode == .appKeyPair {
                            labeledField(uiText("App ID 环境变量名"), text: Binding(
                                get: { cfg.secondaryKeyEnvVar },
                                set: { val in viewModel.updateCloudConfig(for: mode) { $0.secondaryKeyEnvVar = val } }
                            ))
                        }
                    }
                    Text(hasPrimary ? uiText("✓ 当前进程已检测到环境变量 \(cfg.apiKeyEnvVar)。") : uiText("尚未检测到环境变量 \(cfg.apiKeyEnvVar)。普通用户建议改用上方「钥匙串保存」，无需配置终端。"))
                        .font(.qingYu(.note))
                        .foregroundStyle(hasPrimary ? QingYuTheme.success : QingYuTheme.inkSecondary)
                } else {
                    if mode == .volcengineDoubao && cfg.volcAuthMode == .appKeyPair {
                        secretRow(
                            label: "App ID",
                            placeholder: hasSecondary ? uiText("已保存（输入新值可覆盖）") : uiText("粘贴火山引擎 App ID"),
                            isSaved: hasSecondary,
                            draft: $secondaryDraft,
                            onSave: {
                                if viewModel.saveSecret(secondaryDraft, for: mode, slot: .secondary) {
                                    secondaryDraft = ""
                                }
                            },
                            onClear: {
                                secondaryDraft = ""
                                viewModel.clearSecret(for: mode, slot: .secondary)
                            }
                        )
                    }
                    secretRow(
                        label: (mode == .volcengineDoubao && cfg.volcAuthMode == .appKeyPair) ? "Access Token" : "API Key",
                        placeholder: hasPrimary ? uiText("已保存（输入新密钥可覆盖）") : uiText("粘贴 \(mode.shortTitle) 的 API Key"),
                        isSaved: hasPrimary,
                        draft: $primaryDraft,
                        onSave: {
                            if viewModel.saveSecret(primaryDraft, for: mode, slot: .primary) {
                                primaryDraft = ""
                            }
                        },
                        onClear: {
                            primaryDraft = ""
                            viewModel.clearSecret(for: mode, slot: .primary)
                        }
                    )
                }
            } else {
                Text(uiText("当前地址为本机回环（\(cfg.endpoint)），无需 API Key，音频不会离开本机。"))
                    .font(.qingYu(.action))
                    .foregroundStyle(QingYuTheme.success)
            }

            // Collapsible advanced parameters
            DisclosureGroup(uiText("高级参数（模型 / 接口地址 / 语言）"), isExpanded: $showAdvanced) {
                VStack(alignment: .leading, spacing: 10) {
                    if mode == .aliyunQwen {
                        HStack(spacing: 8) {
                            Text(uiText("地域节点"))
                                .font(.qingYu(.note, weight: .medium))
                                .foregroundStyle(QingYuTheme.inkSecondary)
                            quickChip(uiText("中国北京（默认）")) {
                                viewModel.updateCloudConfig(for: mode) {
                                    $0.endpoint = "https://dashscope.aliyuncs.com/compatible-mode/v1/chat/completions"
                                }
                            }
                            quickChip(uiText("国际新加坡")) {
                                viewModel.updateCloudConfig(for: mode) {
                                    $0.endpoint = "https://dashscope-intl.aliyuncs.com/compatible-mode/v1/chat/completions"
                                }
                            }
                        }
                    }

                    if mode == .openAICompatibleCloud {
                        labeledField(uiText("接口地址（HTTPS 或本机回环，不含查询参数）"), text: Binding(
                            get: { cfg.endpoint },
                            set: { val in viewModel.updateCloudConfig(for: mode) { $0.endpoint = val } }
                        ))
                        Text(uiText("更换地址后需重新授权，并为新地址保存密钥。"))
                            .font(.qingYu(.note)).foregroundStyle(QingYuTheme.inkSecondary)
                    } else {
                        let address = mode == .aliyunQwen
                            ? (try? AliyunQwenASRClient.requestURL(endpoint: cfg.endpoint, model: cfg.model))?.absoluteString
                            : (mode.acceptsEndpoint(cfg.endpoint) ? cfg.endpoint : nil)
                        Text(address ?? uiText("接口地址无效，请恢复默认参数"))
                            .font(.qingYu(.note)).foregroundStyle(QingYuTheme.inkSecondary).textSelection(.enabled)
                    }

                    HStack(spacing: 12) {
                        if mode == .volcengineDoubao {
                            labeledField(uiText("Resource ID（如 volc.bigasr.auc_turbo）"), text: Binding(
                                get: { cfg.resourceID },
                                set: { val in viewModel.updateCloudConfig(for: mode) { $0.resourceID = val } }
                            ))
                        } else {
                            labeledField(uiText("模型名"), text: Binding(
                                get: { cfg.model },
                                set: { val in viewModel.updateCloudConfig(for: mode) { $0.model = val } }
                            ))
                        }
                        labeledField(uiText("识别语言（如 zh / cmn-Hans-CN / multi）"), text: Binding(
                            get: { cfg.language },
                            set: { val in viewModel.updateCloudConfig(for: mode) { $0.language = val } }
                        ))
                    }

                    if mode.presetModels.count > 1 && mode != .volcengineDoubao {
                        FlowLayout(spacing: 6, lineSpacing: 6) {
                            Text(uiText("常用模型："))
                                .font(.qingYu(.caption))
                                .foregroundStyle(QingYuTheme.inkTertiary)
                            ForEach(mode.presetModels, id: \.self) { m in
                                quickChip(m) {
                                    viewModel.updateCloudConfig(for: mode) { $0.model = m }
                                }
                            }
                        }
                    } else if mode == .volcengineDoubao {
                        FlowLayout(spacing: 6, lineSpacing: 6) {
                            Text(uiText("常用资源 ID："))
                                .font(.qingYu(.caption))
                                .foregroundStyle(QingYuTheme.inkTertiary)
                            quickChip("volc.bigasr.auc_turbo") {
                                viewModel.updateCloudConfig(for: mode) { $0.resourceID = "volc.bigasr.auc_turbo" }
                            }
                        }
                    }

                    HStack {
                        if (mode == .aliyunQwen && !AliyunQwenASRClient.usesNativeAPI(cfg.model)) || mode == .volcengineDoubao || mode == .deepgram {
                            Toggle(mode == .deepgram ? uiText("启用智能格式与标点（smart_format）") : uiText("启用云端数字与标点规整（ITN）"), isOn: Binding(
                                get: { cfg.enableITN },
                                set: { val in viewModel.updateCloudConfig(for: mode) { $0.enableITN = val } }
                            ))
                            .font(.qingYu(.action))
                        }
                        Spacer()
                        Button(uiText("恢复默认参数")) {
                            viewModel.resetCloudConfig(for: mode)
                        }
                        .font(.qingYu(.note, weight: .medium))
                        .buttonStyle(.bordered)
                        .controlSize(.regular)
                    }
                }
                .padding(.top, 8)
            }
            .font(.qingYu(.action, weight: .medium))
            .foregroundStyle(QingYuTheme.inkSecondary)

            Text(uiText("提示：「检查配置」仅校验地址、授权与密钥是否填写，不会上传语音或产生 API 费用。个人词库与历史记录不会随在线请求外发。"))
                .font(.qingYu(.caption))
                .foregroundStyle(QingYuTheme.inkTertiary)
        }
        .padding(14)
        .background(RoundedRectangle(cornerRadius: 10, style: .continuous).fill(QingYuTheme.surfaceSubtle.opacity(0.6)))
        .overlay(RoundedRectangle(cornerRadius: 10, style: .continuous).strokeBorder(QingYuTheme.border, lineWidth: 1))
    }

    private func secretRow(
        label: String,
        placeholder: String,
        isSaved: Bool,
        draft: Binding<String>,
        onSave: @escaping () -> Void,
        onClear: @escaping () -> Void
    ) -> some View {
        HStack(spacing: 8) {
            Text(label)
                .font(.qingYu(.action, weight: .medium))
                .foregroundStyle(QingYuTheme.inkSecondary)
                .frame(width: 96, alignment: .leading)
            SecureField(placeholder, text: draft)
                .textFieldStyle(.roundedBorder)
                .onSubmit {
                    if !draft.wrappedValue.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty {
                        onSave()
                    }
                }
            Button(uiText("保存密钥"), action: onSave)
                .font(.qingYu(.action, weight: .semibold))
                .foregroundStyle(QingYuTheme.accentButtonFg)
                .padding(.horizontal, 12)
                .padding(.vertical, 5.5)
                .background(RoundedRectangle(cornerRadius: 7, style: .continuous).fill(QingYuTheme.accentButtonBg))
                .buttonStyle(.plain)
                .disabled(draft.wrappedValue.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty)
                .opacity(draft.wrappedValue.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty ? 0.55 : 1)
            if isSaved {
                Button(uiText("清除"), action: onClear)
                    .font(.qingYu(.action, weight: .medium))
                    .buttonStyle(.bordered)
                    .controlSize(.regular)
            }
        }
    }

    private func quickChip(_ title: String, action: @escaping () -> Void) -> some View {
        Button(title, action: action)
            .font(.qingYu(.caption, weight: .medium))
            .foregroundStyle(QingYuTheme.ink)
            .padding(.horizontal, 8)
            .padding(.vertical, 3.5)
            .background(Capsule().fill(QingYuTheme.surface))
            .overlay(Capsule().strokeBorder(QingYuTheme.border, lineWidth: 1))
            .buttonStyle(.plain)
    }

    private var rewriteSection: some View {
        SectionCard(padding: 18) {
            VStack(alignment: .leading, spacing: 14) {
                Label(uiText("口语润色（后处理）"), systemImage: "text.badge.star")
                    .font(.qingYu(.editor, weight: .semibold))
                    .foregroundStyle(QingYuTheme.ink)

                HStack(spacing: 12) {
                    ForEach(RewriteEngineMode.allCases) { mode in
                        let active = viewModel.settings.rewriteMode == mode
                        Button {
                            viewModel.settings.rewriteMode = mode
                            viewModel.persistSettings()
                        } label: {
                            VStack(alignment: .leading, spacing: 5) {
                                HStack {
                                    Image(systemName: active ? "checkmark.circle.fill" : "circle")
                                        .foregroundStyle(active ? QingYuTheme.accent : QingYuTheme.inkTertiary)
                                    Text(mode.title)
                                        .font(.qingYu(.body, weight: .semibold))
                                        .foregroundStyle(QingYuTheme.ink)
                                }
                                Text(mode.subtitle)
                                    .font(.qingYu(.note))
                                    .foregroundStyle(QingYuTheme.inkSecondary)
                                    .multilineTextAlignment(.leading)
                            }
                            .padding(12)
                            .frame(maxWidth: .infinity, alignment: .leading)
                            .background(RoundedRectangle(cornerRadius: 10).fill(active ? QingYuTheme.accentSoft.opacity(0.55) : QingYuTheme.surfaceSubtle.opacity(0.6)))
                            .overlay(RoundedRectangle(cornerRadius: 10).strokeBorder(active ? QingYuTheme.accentBorder : QingYuTheme.border, lineWidth: 1))
                        }
                        .buttonStyle(.plain)
                    }
                }

                if viewModel.settings.rewriteMode == .openAICompatibleLLM {
                    VStack(alignment: .leading, spacing: 10) {
                        Toggle(uiText("明确允许向非本机 LLM 接口发送转写文本（仅文本，不含音频）"), isOn: Binding(
                            get: { viewModel.settings.allowExternalTextPolish },
                            set: { viewModel.settings.allowExternalTextPolish = $0; viewModel.persistSettings() }
                        ))
                        .font(.qingYu(.action, weight: .medium))

                        labeledField(uiText("Chat Completions 地址（支持本机 Ollama 如 http://127.0.0.1:11434/v1/chat/completions）"), text: Binding(
                            get: { viewModel.settings.remoteLLMEndpoint },
                            set: { viewModel.settings.remoteLLMEndpoint = $0; viewModel.persistSettings() }
                        ))
                        HStack(spacing: 12) {
                            labeledField(uiText("模型名（如 qwen-turbo）"), text: Binding(
                                get: { viewModel.settings.remoteLLMModel },
                                set: { viewModel.settings.remoteLLMModel = $0; viewModel.persistSettings() }
                            ))
                            labeledField(uiText("API Key 环境变量名"), text: Binding(
                                get: { viewModel.settings.remoteLLMKeyEnvVar },
                                set: { viewModel.settings.remoteLLMKeyEnvVar = $0; viewModel.persistSettings() }
                            ))
                        }
                        Text(uiText("更换外部地址后，请重新填写环境变量名并授权。未授权、超时或在隐私应用中听写时，使用本地规则。"))
                            .font(.qingYu(.note))
                            .foregroundStyle(QingYuTheme.inkTertiary)
                    }
                }

                Divider().overlay(QingYuTheme.border)
                VStack(alignment: .leading, spacing: 6) {
                    Text(uiText("隐私应用强制本地列表（仅本机识别和规则整理，不记录历史）"))
                        .font(.qingYu(.action, weight: .medium))
                        .foregroundStyle(QingYuTheme.inkSecondary)
                    FlowLayout(spacing: 6, lineSpacing: 6) {
                        ForEach(viewModel.settings.privateAppBundleIDs, id: \.self) { bid in
                            PillTag(text: bid, foreground: QingYuTheme.inkSecondary, background: QingYuTheme.surfaceSubtle, icon: "lock.fill")
                        }
                    }
                }
            }
        }
    }

    private func labeledField(_ label: String, text: Binding<String>) -> some View {
        VStack(alignment: .leading, spacing: 4) {
            Text(label).font(.qingYu(.note, weight: .medium)).foregroundStyle(QingYuTheme.inkSecondary)
            TextField("", text: text).textFieldStyle(.roundedBorder)
        }
        .frame(maxWidth: .infinity, alignment: .leading)
    }
}
