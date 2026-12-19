import SwiftUI
import QingYuCore

struct EnginesView: View {
    @ObservedObject var viewModel: AppViewModel
    @State private var primaryDraft = ""
    @State private var secondaryDraft = ""
    @State private var llmKeyDraft = ""
    @State private var showAdvanced = false
    @State private var showLocalAdvanced = false
    @State private var showRewriteAdvanced = false

    private var cloudColumns: [GridItem] {
        [GridItem(.adaptive(minimum: QingYuTheme.largeText ? 238 : 202), spacing: 12)]
    }

    private var activeMode: ASREngineMode { viewModel.settings.asrMode }

    var body: some View {
        ScrollViewReader { proxy in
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
                    .id("rewrite-section")
            }
            .padding(24)
        }
        .onAppear {
            if activeMode.isCloud {
                viewModel.refreshSecretPresence(for: activeMode)
            }
            viewModel.refreshAllLLMSecretPresence()
            if viewModel.scrollToRewriteTrigger > 0 {
                DispatchQueue.main.asyncAfter(deadline: .now() + 0.05) {
                    withAnimation { proxy.scrollTo("rewrite-section", anchor: .top) }
                }
            }
        }
        .onChange(of: viewModel.scrollToRewriteTrigger) { _, _ in
            withAnimation { proxy.scrollTo("rewrite-section", anchor: .top) }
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

                    if mode == .volcengineDoubao {
                        Toggle(uiText("启用豆包语义顺滑（enable_ddc，会直接去除原文中的停顿词与重复）"), isOn: Binding(
                            get: { cfg.enableDDC },
                            set: { val in viewModel.updateCloudConfig(for: mode) { $0.enableDDC = val } }
                        ))
                        .font(.qingYu(.action))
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
        let catalog = RewritePresetCatalog.shared
        let activePreset = viewModel.settings.activeRewritePreset
        let cfg = viewModel.rewriteConfig(for: activePreset.id)
        let isConfigured = viewModel.isRewriteConfiguredCached(for: activePreset.id, config: cfg)

        return SectionCard(padding: 18) {
            VStack(alignment: .leading, spacing: 14) {
                HStack(alignment: .center, spacing: 10) {
                    Label(uiText("AI 后端润色（后处理）"), systemImage: "sparkles")
                        .font(.qingYu(.editor, weight: .semibold))
                        .foregroundStyle(QingYuTheme.ink)
                    PillTag(
                        text: viewModel.settings.aiPolishEnabled
                            ? (isConfigured ? uiText("已开启") : uiText("待配置"))
                            : uiText("默认关闭"),
                        foreground: viewModel.settings.aiPolishEnabled
                            ? (isConfigured ? QingYuTheme.success : QingYuTheme.warning)
                            : QingYuTheme.inkSecondary,
                        background: viewModel.settings.aiPolishEnabled
                            ? (isConfigured ? QingYuTheme.successSoft : QingYuTheme.warningSoft)
                            : QingYuTheme.surfaceSubtle
                    )
                    Spacer()
                    Toggle(uiText("启用 AI 后端润色"), isOn: Binding(
                        get: { viewModel.settings.aiPolishEnabled },
                        set: { viewModel.toggleAIPolish($0) }
                    ))
                    .toggleStyle(.switch)
                    .font(.qingYu(.body, weight: .semibold))
                }

                Text(uiText("关闭时 100% 保持本机规则整理（毫秒级）；开启后按下方条件自动触发轻量整理（默认仅长语音，也可选「全部」对每句润色）。每个预设独立保存配置，切换不会丢失。"))
                    .font(.qingYu(.note))
                    .foregroundStyle(QingYuTheme.inkSecondary)

                // Threshold + Direct-mode wait budget
                VStack(alignment: .leading, spacing: 8) {
                    VStack(alignment: .leading, spacing: 6) {
                        Text(uiText("自动触发条件"))
                            .font(.qingYu(.action, weight: .medium))
                            .foregroundStyle(QingYuTheme.inkSecondary)
                        FlowLayout(spacing: 6, lineSpacing: 6) {
                            let alwaysSelected = viewModel.settings.rewriteTriggerMode == .always
                            Button(uiText("全部（每句）")) {
                                viewModel.settings.rewriteTriggerMode = .always
                                viewModel.persistSettings()
                            }
                            .font(.qingYu(.caption, weight: alwaysSelected ? .semibold : .medium))
                            .foregroundStyle(alwaysSelected ? QingYuTheme.accentButtonFg : QingYuTheme.ink)
                            .padding(.horizontal, 10).padding(.vertical, 5)
                            .background(Capsule().fill(alwaysSelected ? QingYuTheme.accentButtonBg : QingYuTheme.surfaceSubtle))
                            .buttonStyle(.plain)
                            ForEach([40, 60, 100], id: \.self) { chars in
                                let selected = viewModel.settings.rewriteTriggerMode == .chars && viewModel.settings.rewriteMinChars == chars
                                let label = chars == 60 ? uiText("≥ 60 字（默认）") : uiText("≥ \(chars) 字")
                                Button(label) {
                                    viewModel.settings.rewriteTriggerMode = .chars
                                    viewModel.settings.rewriteMinChars = chars
                                    viewModel.persistSettings()
                                }
                                .font(.qingYu(.caption, weight: selected ? .semibold : .medium))
                                .foregroundStyle(selected ? QingYuTheme.accentButtonFg : QingYuTheme.ink)
                                .padding(.horizontal, 10).padding(.vertical, 5)
                                .background(Capsule().fill(selected ? QingYuTheme.accentButtonBg : QingYuTheme.surfaceSubtle))
                                .buttonStyle(.plain)
                            }
                            ForEach([10, 15], id: \.self) { secs in
                                let selected = viewModel.settings.rewriteTriggerMode == .duration && viewModel.settings.rewriteMinDurationSeconds == secs
                                Button(uiText("≥ \(secs) 秒语音")) {
                                    viewModel.settings.rewriteTriggerMode = .duration
                                    viewModel.settings.rewriteMinDurationSeconds = secs
                                    viewModel.persistSettings()
                                }
                                .font(.qingYu(.caption, weight: selected ? .semibold : .medium))
                                .foregroundStyle(selected ? QingYuTheme.accentButtonFg : QingYuTheme.ink)
                                .padding(.horizontal, 10).padding(.vertical, 5)
                                .background(Capsule().fill(selected ? QingYuTheme.accentButtonBg : QingYuTheme.surfaceSubtle))
                                .buttonStyle(.plain)
                            }
                        }
                    }
                    HStack(spacing: 10) {
                        Text(uiText("直出等待上限"))
                            .font(.qingYu(.action, weight: .medium))
                            .foregroundStyle(QingYuTheme.inkSecondary)
                        ForEach([1.5, 2.5, 4.0], id: \.self) { sec in
                            let selected = abs(viewModel.settings.rewriteDirectTimeoutSeconds - sec) < 0.1
                            let label = sec == 2.5 ? uiText("2.5 秒（默认）") : uiText("\(String(format: "%.1f", sec)) 秒")
                            Button(label) {
                                viewModel.settings.rewriteDirectTimeoutSeconds = sec
                                viewModel.persistSettings()
                            }
                            .font(.qingYu(.caption, weight: selected ? .semibold : .medium))
                            .foregroundStyle(selected ? QingYuTheme.accentButtonFg : QingYuTheme.ink)
                            .padding(.horizontal, 9).padding(.vertical, 4)
                            .background(Capsule().fill(selected ? QingYuTheme.accentButtonBg : QingYuTheme.surfaceSubtle))
                            .buttonStyle(.plain)
                        }
                        Spacer(minLength: 0)
                    }
                    Text(uiText("可选「全部（每句）」、按字数（默认 60 字，约 12–15 秒口语）或按录音时长（10 / 15 秒以上）自动触发；按时长模式至少需 12 字以避开长时间静音，试写区无录音时长时自动按约 4 字/秒换算。代码场景与超过 1500 字不自动触发，直出超时先上规则版，晚到会提示「换成润色版」。"))
                        .font(.qingYu(.caption))
                        .foregroundStyle(QingYuTheme.inkTertiary)
                }

                Divider().overlay(QingYuTheme.border)

                // Preset picker: Online
                VStack(alignment: .leading, spacing: 6) {
                    Text(uiText("在线轻量模型（推荐，已默认关闭深度思考）"))
                        .font(.qingYu(.note, weight: .semibold))
                        .foregroundStyle(QingYuTheme.inkTertiary)
                    LazyVGrid(columns: cloudColumns, spacing: 10) {
                        ForEach(catalog.onlinePresets) { preset in
                            rewritePresetCard(preset)
                        }
                    }
                }

                // Preset picker: Local + Custom
                VStack(alignment: .leading, spacing: 6) {
                    Text(uiText("本机小模型（免 Key 离线 · 推荐 4B–9B）与自定义"))
                        .font(.qingYu(.note, weight: .semibold))
                        .foregroundStyle(QingYuTheme.inkTertiary)
                    LazyVGrid(columns: cloudColumns, spacing: 10) {
                        ForEach(catalog.localPresets + [catalog.customPreset]) { preset in
                            rewritePresetCard(preset)
                        }
                    }
                }

                // Active preset config panel
                rewriteConfigPanel(for: activePreset, config: cfg, isConfigured: isConfigured)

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

    private func rewritePresetCard(_ preset: RewritePreset) -> some View {
        let active = viewModel.settings.rewritePresetID == preset.id
        let ready = viewModel.isRewriteConfiguredCached(for: preset.id)
        return Button {
            llmKeyDraft = ""
            viewModel.selectRewritePreset(preset.id)
        } label: {
            VStack(alignment: .leading, spacing: 4) {
                HStack(spacing: 6) {
                    Image(systemName: active ? "checkmark.circle.fill" : "circle")
                        .foregroundStyle(active ? QingYuTheme.accent : QingYuTheme.inkTertiary)
                    Text(preset.localizedTitle)
                        .font(.qingYu(.action, weight: .semibold))
                        .foregroundStyle(QingYuTheme.ink)
                        .lineLimit(1)
                    Spacer(minLength: 2)
                    if ready {
                        Circle().fill(QingYuTheme.success).frame(width: 6, height: 6)
                    }
                }
                Text(preset.localizedSubtitle)
                    .font(.qingYu(.caption))
                    .foregroundStyle(QingYuTheme.inkSecondary)
                    .lineLimit(2)
                    .multilineTextAlignment(.leading)
            }
            .padding(10)
            .frame(maxWidth: .infinity, minHeight: 68, alignment: .topLeading)
            .background(RoundedRectangle(cornerRadius: 10).fill(active ? QingYuTheme.accentSoft.opacity(0.55) : QingYuTheme.surfaceSubtle.opacity(0.6)))
            .overlay(RoundedRectangle(cornerRadius: 10).strokeBorder(active ? QingYuTheme.accentBorder : QingYuTheme.border, lineWidth: 1))
        }
        .buttonStyle(.plain)
    }

    @ViewBuilder
    private func rewriteConfigPanel(for preset: RewritePreset, config cfg: RewriteProviderConfig, isConfigured: Bool) -> some View {
        let effectiveEP = viewModel.settings.effectiveRewriteEndpoint(for: preset.id, config: cfg)
        let isLocal = URL(string: effectiveEP).map(EngineEndpoint.loopback)
            ?? (preset.isLocal && cfg.endpoint.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty)
        let hasOwnKey = viewModel.hasConfiguredLLMSecret(for: preset.id)
        VStack(alignment: .leading, spacing: 11) {
            HStack(spacing: 8) {
                Text(preset.localizedTitle)
                    .font(.qingYu(.section, weight: .semibold))
                    .foregroundStyle(QingYuTheme.ink)
                PillTag(
                    text: isConfigured ? uiText("已就绪") : uiText("待配置"),
                    foreground: isConfigured ? QingYuTheme.success : QingYuTheme.warning,
                    background: isConfigured ? QingYuTheme.successSoft : QingYuTheme.warningSoft
                )
                Spacer()
                if let urlStr = preset.consoleURL, let url = URL(string: urlStr), let lbl = preset.localizedConsoleLabel {
                    Link(destination: url) {
                        Label(lbl, systemImage: "arrow.up.right.square")
                            .font(.qingYu(.caption, weight: .medium))
                            .foregroundStyle(QingYuTheme.accent)
                    }
                }
            }

            // Local probe
            if preset.probe != nil {
                HStack(spacing: 10) {
                    Button {
                        Task { await viewModel.probeLocalLLMModels(for: preset.id) }
                    } label: {
                        Label(
                            viewModel.isProbingLocalLLM ? uiText("探测中…") : uiText("探测本机服务"),
                            systemImage: "magnifyingglass"
                        )
                    }
                    .buttonStyle(.bordered)
                    .disabled(viewModel.isProbingLocalLLM)

                    if let probe = viewModel.localLLMProbeResult {
                        Text(probe.detail)
                            .font(.qingYu(.caption))
                            .foregroundStyle(probe.reachable ? QingYuTheme.success : QingYuTheme.warning)
                    }
                }
                if let probe = viewModel.localLLMProbeResult, !probe.models.isEmpty {
                    FlowLayout(spacing: 6, lineSpacing: 6) {
                        Text(uiText("已安装模型："))
                            .font(.qingYu(.caption))
                            .foregroundStyle(QingYuTheme.inkTertiary)
                        ForEach(probe.models, id: \.self) { m in
                            quickChip(m) {
                                viewModel.updateRewriteConfig(for: preset.id) { $0.model = m }
                            }
                        }
                    }
                }
            }

            // Model field + suggested chips
            labeledField(uiText("模型名"), text: Binding(
                get: { cfg.model },
                set: { val in viewModel.updateRewriteConfig(for: preset.id) { $0.model = val } }
            ))
            if !preset.suggestedModels.isEmpty {
                FlowLayout(spacing: 6, lineSpacing: 6) {
                    Text(uiText("常用模型："))
                        .font(.qingYu(.caption))
                        .foregroundStyle(QingYuTheme.inkTertiary)
                    ForEach(preset.suggestedModels, id: \.self) { m in
                        quickChip(m) {
                            viewModel.updateRewriteConfig(for: preset.id) { $0.model = m }
                        }
                    }
                }
            }
            if let note = preset.localizedModelNote, !note.isEmpty {
                HStack(alignment: .top, spacing: 6) {
                    Image(systemName: "info.circle")
                        .font(.qingYu(.caption))
                        .foregroundStyle(QingYuTheme.accent)
                        .padding(.top, 1.5)
                    Text(note)
                        .font(.qingYu(.caption))
                        .foregroundStyle(QingYuTheme.inkSecondary)
                        .fixedSize(horizontal: false, vertical: true)
                }
                .padding(.horizontal, 10)
                .padding(.vertical, 7)
                .frame(maxWidth: .infinity, alignment: .leading)
                .background(
                    RoundedRectangle(cornerRadius: 8, style: .continuous)
                        .fill(QingYuTheme.surface.opacity(0.72))
                )
                .overlay(
                    RoundedRectangle(cornerRadius: 8, style: .continuous)
                        .strokeBorder(QingYuTheme.border, lineWidth: 1)
                )
            }

            // Credentials for online / non-loopback custom
            if !isLocal {
                if let asrMode = preset.reusableASR {
                    let asrHasKey = viewModel.pipeline.resolveCredentials(for: asrMode, metadataOnly: true).hasPrimary
                    Toggle(
                        asrHasKey
                            ? uiText("复用已保存的 \(asrMode.shortTitle) 语音识别 Key（已检测到）")
                            : uiText("复用已保存的 \(asrMode.shortTitle) 语音识别 Key（暂未配置）"),
                        isOn: Binding(
                            get: { cfg.reuseASRKey },
                            set: { val in viewModel.updateRewriteConfig(for: preset.id) { $0.reuseASRKey = val } }
                        )
                    )
                    .font(.qingYu(.action, weight: .medium))
                }

                if !(cfg.reuseASRKey && preset.reusableASR != nil) {
                    HStack(spacing: 10) {
                        Text(uiText("密钥存放方式"))
                            .font(.qingYu(.action, weight: .medium))
                            .foregroundStyle(QingYuTheme.inkSecondary)
                        Picker("", selection: Binding(
                            get: { cfg.credentialMode },
                            set: { newMode in
                                llmKeyDraft = ""
                                viewModel.updateRewriteConfig(for: preset.id) { $0.credentialMode = newMode }
                                viewModel.refreshLLMSecretPresence(for: preset.id)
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

                    if cfg.credentialMode == .environment {
                        labeledField(uiText("API Key 环境变量名"), text: Binding(
                            get: { cfg.apiKeyEnvVar },
                            set: { val in viewModel.updateRewriteConfig(for: preset.id) { $0.apiKeyEnvVar = val } }
                        ))
                    } else {
                        secretRow(
                            label: "API Key",
                            placeholder: hasOwnKey ? uiText("已保存（输入新密钥可覆盖）") : uiText("粘贴 \(preset.localizedShortTitle) API Key"),
                            isSaved: hasOwnKey,
                            draft: $llmKeyDraft,
                            onSave: {
                                if viewModel.saveLLMSecret(llmKeyDraft, for: preset.id) {
                                    llmKeyDraft = ""
                                }
                            },
                            onClear: {
                                llmKeyDraft = ""
                                viewModel.clearLLMSecret(for: preset.id)
                            }
                        )
                    }
                }
            }

            // Endpoint + advanced
            if preset.id == "custom" {
                labeledField(uiText("Chat Completions 接口地址"), text: Binding(
                    get: { cfg.endpoint },
                    set: { val in viewModel.updateRewriteConfig(for: preset.id) { $0.endpoint = val } }
                ))
            }

            Toggle(uiText("关闭深度思考（推荐，响应更快）"), isOn: Binding(
                get: { cfg.disableThinking },
                set: { val in viewModel.updateRewriteConfig(for: preset.id) { $0.disableThinking = val } }
            ))
            .font(.qingYu(.action))

            DisclosureGroup(uiText("高级参数（接口地址 / extraBody JSON）"), isExpanded: $showRewriteAdvanced) {
                VStack(alignment: .leading, spacing: 8) {
                    if preset.id != "custom" {
                        labeledField(uiText("Chat Completions 接口地址"), text: Binding(
                            get: { cfg.endpoint },
                            set: { val in viewModel.updateRewriteConfig(for: preset.id) { $0.endpoint = val } }
                        ))
                    }
                    labeledField(uiText("额外请求体 JSON（可选，例如 {\"top_p\": 0.9}）"), text: Binding(
                        get: { cfg.extraBodyJSON },
                        set: { val in viewModel.updateRewriteConfig(for: preset.id) { $0.extraBodyJSON = val } }
                    ))
                    Button(uiText("恢复当前预设默认")) {
                        viewModel.updateRewriteConfig(for: preset.id) { $0 = preset.defaultConfig }
                    }
                    .font(.qingYu(.caption, weight: .medium))
                    .buttonStyle(.bordered)
                }
                .padding(.top, 6)
            }
            .font(.qingYu(.action, weight: .medium))
            .foregroundStyle(QingYuTheme.inkSecondary)

            // Test connection with real ~100-char spoken sample
            HStack(spacing: 10) {
                Button {
                    Task { await viewModel.testRewriteConnection() }
                } label: {
                    Label(
                        viewModel.isTestingRewrite ? uiText("试跑中…") : uiText("测试连接（真实口语试跑）"),
                        systemImage: "play.fill"
                    )
                }
                .buttonStyle(.borderedProminent)
                .disabled(viewModel.isTestingRewrite || !isConfigured)

                if let outcome = viewModel.rewriteTestOutcome {
                    let okLabel: String = {
                        if outcome.model.isEmpty {
                            return uiText("成功 · \(outcome.latencyMs) ms")
                        }
                        return uiText("成功 · \(outcome.model) · \(outcome.latencyMs) ms")
                    }()
                    Text(outcome.ok ? okLabel : (outcome.errorMessage ?? uiText("测试失败")))
                        .font(.qingYu(.caption, weight: .semibold))
                        .foregroundStyle(
                            outcome.ok
                                ? (outcome.qualityNote == nil ? QingYuTheme.success : QingYuTheme.warning)
                                : QingYuTheme.danger
                        )
                        .lineLimit(2)
                }
            }

            if let outcome = viewModel.rewriteTestOutcome, outcome.ok {
                VStack(alignment: .leading, spacing: 6) {
                    if let note = outcome.qualityNote {
                        Text(uiText("提示：连接成功，但结果会被退回规则版（\(note)）。"))
                            .font(.qingYu(.caption, weight: .medium))
                            .foregroundStyle(QingYuTheme.warning)
                            .fixedSize(horizontal: false, vertical: true)
                    }
                    if outcome.thinkingDetected {
                        Text(uiText("提示：检测到模型仍返回了思考内容，建议在高级参数中核对关思考字段。"))
                            .font(.qingYu(.caption))
                            .foregroundStyle(QingYuTheme.warning)
                    }
                    if outcome.thinkingPatchDropped {
                        Text(uiText("提示：该接口拒绝了默认关思考参数，已自动去掉并记住。"))
                            .font(.qingYu(.caption))
                            .foregroundStyle(QingYuTheme.inkSecondary)
                    }
                    Text(uiText("示例原文：\(outcome.sampleInput)"))
                        .font(.qingYu(.caption))
                        .foregroundStyle(QingYuTheme.inkTertiary)
                    Text(uiText("润色结果：\(outcome.sampleOutput)"))
                        .font(.qingYu(.note))
                        .foregroundStyle(QingYuTheme.ink)
                        .textSelection(.enabled)
                }
                .padding(10)
                .frame(maxWidth: .infinity, alignment: .leading)
                .background(RoundedRectangle(cornerRadius: 8).fill(QingYuTheme.surface))
                .overlay(RoundedRectangle(cornerRadius: 8).strokeBorder(QingYuTheme.border, lineWidth: 1))
            }
        }
        .padding(14)
        .background(RoundedRectangle(cornerRadius: 12).fill(QingYuTheme.surfaceSubtle.opacity(0.45)))
        .overlay(RoundedRectangle(cornerRadius: 12).strokeBorder(QingYuTheme.border, lineWidth: 1))
    }

    private func labeledField(_ label: String, text: Binding<String>) -> some View {
        VStack(alignment: .leading, spacing: 4) {
            Text(label).font(.qingYu(.note, weight: .medium)).foregroundStyle(QingYuTheme.inkSecondary)
            TextField("", text: text).textFieldStyle(.roundedBorder)
        }
        .frame(maxWidth: .infinity, alignment: .leading)
    }
}
