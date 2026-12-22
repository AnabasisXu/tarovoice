import SwiftUI
import AppKit
import UniformTypeIdentifiers
import QingYuCore

struct PermissionsView: View {
    @ObservedObject var viewModel: AppViewModel
    @AppStorage("automaticallyCheckForUpdates") private var automaticUpdates = true

    var body: some View {
        VStack(spacing: 0) {
            PageTitleBar(uiText("权限与快捷键")) {
                Button(uiText("刷新状态")) { viewModel.refreshPermissions() }
                    .buttonStyle(.bordered)
            }
            ScrollView {
                VStack(alignment: .leading, spacing: 18) {
                    PageSubtitle(uiText("录音需要麦克风权限。向其他应用直接上屏还需要辅助功能权限。"))

                    // Permission cards
                    HStack(spacing: 14) {
                        permissionCard(
                            title: uiText("麦克风权限"),
                            status: viewModel.micPermission.title,
                            granted: viewModel.micPermission == .authorized,
                            reason: uiText("仅在你开始听写后录音。识别成功后删除录音，失败时暂存以便重试。"),
                            primaryTitle: viewModel.micPermission == .notDetermined ? uiText("请求麦克风权限") : uiText("打开系统设置"),
                            primaryAction: {
                                if viewModel.micPermission == .notDetermined {
                                    viewModel.requestMicrophonePermission()
                                } else {
                                    viewModel.openMicrophoneSettings()
                                }
                            }
                        )

                        permissionCard(
                            title: uiText("辅助功能权限"),
                            status: viewModel.accessibilityTrusted ? uiText("已授权") : uiText("未授权"),
                            granted: viewModel.accessibilityTrusted,
                            reason: uiText("在其他应用中自动粘贴文字。未授权时只复制到剪贴板，仍可使用试写区。"),
                            primaryTitle: uiText("打开系统设置"),
                            primaryAction: {
                                viewModel.requestAccessibilityPermission()
                            }
                        )
                    }

                    // Hotkey preset
                    SectionCard {
                        VStack(alignment: .leading, spacing: 12) {
                            Text(uiText("全局语音触发快捷键"))
                                .font(.qingYu(.section, weight: .semibold))
                            LazyVGrid(columns: Array(repeating: GridItem(.flexible(), spacing: 10), count: 2), spacing: 10) {
                                ForEach(HotkeyPreset.allCases) { preset in
                                    let active = viewModel.settings.activeHotkey == nil && viewModel.settings.hotkeyPreset == preset
                                    Button {
                                        viewModel.selectHotkeyPreset(preset)
                                    } label: {
                                        VStack(alignment: .leading, spacing: 6) {
                                            HStack {
                                                Text(preset.keyNames)
                                                    .font(.qingYu(.body, weight: .semibold, design: .rounded))
                                                    .foregroundStyle(QingYuTheme.ink)
                                                Spacer()
                                                Image(systemName: active ? "checkmark.circle.fill" : "circle")
                                                    .foregroundStyle(active ? QingYuTheme.accent : QingYuTheme.inkTertiary)
                                            }
                                            Text(preset.note)
                                                .font(.qingYu(.note))
                                                .foregroundStyle(QingYuTheme.inkSecondary)
                                        }
                                        .padding(12)
                                        .frame(maxWidth: .infinity, alignment: .leading)
                                        .background(RoundedRectangle(cornerRadius: 10).fill(active ? QingYuTheme.accentSoft.opacity(0.55) : QingYuTheme.surfaceSubtle.opacity(0.6)))
                                        .overlay(RoundedRectangle(cornerRadius: 10).strokeBorder(active ? QingYuTheme.accentBorder : QingYuTheme.border, lineWidth: 1))
                                    }
                                    .buttonStyle(.plain)
                                    .accessibilityAddTraits(active ? .isSelected : [])
                                }
                            }

                            CustomShortcutRow(viewModel: viewModel)
                            Divider()
                            ActionShortcutList(viewModel: viewModel)
                            Divider()
                            CancelShortcutRow(viewModel: viewModel)
                            if viewModel.hotkeyRegistrationFailed {
                                Label(uiText("快捷键注册失败，请检查按键冲突或切换组合后重试"), systemImage: "exclamationmark.triangle")
                                    .foregroundStyle(QingYuTheme.warning)
                            }
                            Toggle(uiText("说完直接把文字插入当前输入框（关闭则先弹出浮窗确认）"), isOn: Binding(
                                get: { viewModel.settings.commitStyle == .directWithUndo },
                                set: { viewModel.settings.commitStyle = $0 ? .directWithUndo : .candidateBar; viewModel.persistSettings() }
                            ))
                            .font(.qingYu(.action, weight: .medium))

                            Toggle(uiText("自动上屏粘贴后恢复原剪贴板内容"), isOn: Binding(
                                get: { viewModel.settings.restoreClipboard },
                                set: { viewModel.settings.restoreClipboard = $0; viewModel.persistSettings() }
                            ))
                            .font(.qingYu(.action))

                            Toggle(uiText("手动上屏前也检测前台应用变化（自动上屏始终检测）"), isOn: Binding(
                                get: { viewModel.settings.guardFocusChange },
                                set: { viewModel.settings.guardFocusChange = $0; viewModel.persistSettings() }
                            ))
                            .font(.qingYu(.action))

                            Toggle(uiText("显示录音、识别和完成浮窗（需确认或处理错误时仍会显示）"), isOn: Binding(
                                get: { viewModel.settings.showFloatingHUD },
                                set: { viewModel.settings.showFloatingHUD = $0; viewModel.persistSettings() }
                            ))
                            .font(.qingYu(.action))
                        }
                    }

                    privateAppsCard

                    // Data directory & Version/Update (2 columns, aligned with Windows)
                    HStack(alignment: .top, spacing: 14) {
                        SectionCard {
                            VStack(alignment: .leading, spacing: 8) {
                                Label(uiText("本机数据"), systemImage: "folder.badge.gearshape")
                                    .font(.qingYu(.section, weight: .semibold))
                                Text(dataLocation)
                                    .font(.qingYu(.note))
                                    .foregroundStyle(QingYuTheme.inkSecondary)
                                    .textSelection(.enabled)
                                Text(uiText("清语通过全局快捷键工作，无需在系统设置中添加输入法。"))
                                    .font(.qingYu(.action))
                                    .foregroundStyle(QingYuTheme.inkSecondary)
                                    .lineSpacing(4)
                            }
                            .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
                        }
                        .frame(maxWidth: .infinity, maxHeight: .infinity)

                        versionUpdateCard
                            .frame(maxWidth: .infinity, maxHeight: .infinity)
                    }
                    .fixedSize(horizontal: false, vertical: true)
                }
                .pageMargins()
            }
        }
        .onAppear { viewModel.refreshPermissions() }
    }

    private var dataLocation: AttributedString {
        let path = viewModel.displayedDataDirectory
        var text = AttributedString(uiText("词库、联想、设置和历史记录保存在\n\(path)"))
        if let range = text.range(of: path) { text[range].font = .qingYu(.note, design: .monospaced) }
        return text
    }

    private var privateAppsCard: some View {
        SectionCard {
            VStack(alignment: .leading, spacing: 12) {
                HStack(alignment: .center, spacing: 12) {
                    VStack(alignment: .leading, spacing: 3) {
                        Text(uiText("隐私应用"))
                            .font(.qingYu(.section, weight: .semibold))
                        Text(uiText("在这些应用里只用本机识别和规则整理，也不记录历史。"))
                            .font(.qingYu(.note))
                            .foregroundStyle(QingYuTheme.inkSecondary)
                    }
                    Spacer()
                    Button(uiText("添加应用…")) { addPrivateApp() }
                        .buttonStyle(.bordered)
                }
                FlowLayout(spacing: 8, lineSpacing: 8) {
                    ForEach(viewModel.settings.privateAppBundleIDs, id: \.self) { privateAppChip($0) }
                }
            }
            .frame(maxWidth: .infinity, alignment: .leading)
        }
    }

    private func privateAppChip(_ bundleID: String) -> some View {
        let app = PrivateAppInfo.resolve(bundleID)
        return HStack(spacing: 7) {
            if let icon = app.icon {
                Image(nsImage: icon).resizable().frame(width: 18, height: 18)
            } else {
                Image(systemName: "app.dashed").frame(width: 18, height: 18)
                    .foregroundStyle(QingYuTheme.inkTertiary)
            }
            Text(app.name)
                .font(.qingYu(.action, weight: .medium))
                .foregroundStyle(QingYuTheme.ink)
                .lineLimit(1)
            Button {
                viewModel.settings.privateAppBundleIDs.removeAll { $0 == bundleID }
                viewModel.persistSettings()
            } label: {
                Image(systemName: "xmark")
                    .font(.system(size: 10, weight: .semibold))
                    .foregroundStyle(QingYuTheme.inkTertiary)
                    .frame(width: 18, height: 18)
                    .contentShape(Rectangle())
            }
            .buttonStyle(.plain)
            .accessibilityLabel(uiText("移除 \(app.name)"))
        }
        .padding(.leading, 9)
        .padding(.trailing, 5)
        .padding(.vertical, 5)
        .background(RoundedRectangle(cornerRadius: 9, style: .continuous).fill(QingYuTheme.surfaceSubtle))
        .overlay(RoundedRectangle(cornerRadius: 9, style: .continuous).strokeBorder(QingYuTheme.border, lineWidth: 1))
        .help(bundleID)
    }

    private func addPrivateApp() {
        let panel = NSOpenPanel()
        panel.allowedContentTypes = [.application]
        panel.directoryURL = URL(fileURLWithPath: "/Applications", isDirectory: true)
        guard panel.runModal() == .OK, let url = panel.url,
              let bundleID = Bundle(url: url)?.bundleIdentifier else { return }
        guard !viewModel.pipeline.isPrivateApp(bundleID: bundleID) else {
            viewModel.showBanner(uiText("已在列表中"))
            return
        }
        viewModel.settings.privateAppBundleIDs.append(bundleID)
        viewModel.persistSettings()
    }

    private var versionUpdateCard: some View {
        let availableTag = viewModel.updateNotice?.tag_name
        let versionPill = availableTag.map { "\(AppViewModel.displayedVersion) → \($0)" } ?? AppViewModel.displayedVersion
        return SectionCard {
            VStack(alignment: .leading, spacing: 10) {
                HStack {
                    Text(uiText("版本与更新"))
                        .font(.qingYu(.section, weight: .semibold))
                    Spacer()
                    PillTag(
                        text: versionPill,
                        foreground: QingYuTheme.accent,
                        background: QingYuTheme.accentSoft
                    )
                }

                Button {
                    if NSWorkspace.shared.open(ProjectInvitation.repository) {
                        UserDefaults.standard.set(true, forKey: ProjectInvitation.key)
                    }
                } label: {
                    Label(uiText("在 GitHub 加星"), systemImage: "star")
                        .font(.qingYu(.action, weight: .medium))
                        .foregroundStyle(QingYuTheme.accent)
                }
                .buttonStyle(.plain)

                if AppViewModel.updatesViaStore {
                    Text(uiText("通过 App Store 获取更新。"))
                        .font(.qingYu(.action))
                        .foregroundStyle(QingYuTheme.inkSecondary)
                    Button(uiText("在 App Store 检查更新")) {
                        Task { await viewModel.checkForUpdates(manual: true) }
                    }
                    .buttonStyle(.bordered)
                } else {
                    Toggle(uiText("自动检查 GitHub 新版本"), isOn: $automaticUpdates)
                        .font(.qingYu(.action))
                    if let tag = availableTag {
                        Text(uiText("发现新版本 \(tag)"))
                            .font(.qingYu(.note, weight: .medium))
                            .foregroundStyle(QingYuTheme.accent)
                    } else {
                        Text(uiText("从 GitHub Releases 检查并下载校验后的新版安装包。"))
                            .font(.qingYu(.note))
                            .foregroundStyle(QingYuTheme.inkTertiary)
                    }
                    Spacer(minLength: 2)
                    HStack(spacing: 8) {
                        switch viewModel.updateDownloadState {
                        case .downloading(let downloaded, let total):
                            let pct = total > 0 ? min(100, max(0, Int((Double(downloaded) / Double(total) * 100.0).rounded()))) : 0
                            updatePrimaryButton(uiText("更新中 \(pct)%")) {
                                viewModel.showUpdateSheet = true
                            }
                        case .verifying, .installing:
                            updatePrimaryButton(uiText("正在准备安装并重启…")) {
                                viewModel.showUpdateSheet = true
                            }
                        case .readyToInstall:
                            updatePrimaryButton(uiText("立即重启安装")) {
                                viewModel.showUpdateSheet = true
                            }
                        case .idle, .failed:
                            if availableTag != nil {
                                updatePrimaryButton(uiText("立即更新")) {
                                    viewModel.showUpdateSheet = true
                                }
                            }
                            Button(viewModel.checkingForUpdates ? uiText("检查中…") : uiText("检查更新")) {
                                Task { await viewModel.checkForUpdates(manual: true) }
                            }
                            .font(.qingYu(.action, weight: .medium))
                            .foregroundStyle(QingYuTheme.ink)
                            .padding(.horizontal, 12)
                            .padding(.vertical, 6)
                            .background(RoundedRectangle(cornerRadius: 8, style: .continuous).fill(QingYuTheme.surfaceSubtle))
                            .overlay(RoundedRectangle(cornerRadius: 8, style: .continuous).strokeBorder(QingYuTheme.border, lineWidth: 1))
                            .buttonStyle(.plain)
                            .disabled(viewModel.checkingForUpdates)
                        }
                    }
                }
            }
            .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
        }
    }

    private func updatePrimaryButton(_ title: String, action: @escaping () -> Void) -> some View {
        Button(title, action: action)
            .font(.qingYu(.action, weight: .semibold))
            .foregroundStyle(QingYuTheme.accentButtonFg)
            .padding(.horizontal, 12)
            .padding(.vertical, 6)
            .background(RoundedRectangle(cornerRadius: 8, style: .continuous).fill(QingYuTheme.accentButtonBg))
            .buttonStyle(.plain)
    }

    private func permissionCard(
        title: String,
        status: String,
        granted: Bool,
        reason: String,
        primaryTitle: String,
        primaryAction: @escaping () -> Void
    ) -> some View {
        SectionCard {
            VStack(alignment: .leading, spacing: 10) {
                HStack {
                    Text(title)
                        .font(.qingYu(.section, weight: .semibold))
                    Spacer()
                    PillTag(
                        text: status,
                        foreground: granted ? QingYuTheme.success : QingYuTheme.warning,
                        background: granted ? QingYuTheme.successSoft : QingYuTheme.warningSoft,
                        icon: granted ? "checkmark.circle.fill" : "exclamationmark.circle"
                    )
                }
                Text(reason)
                    .font(.qingYu(.action))
                    .foregroundStyle(QingYuTheme.inkSecondary)
                    .lineSpacing(4)
                Spacer(minLength: 4)
                Button(primaryTitle, action: primaryAction)
                    .font(.qingYu(.action, weight: .semibold))
                    .foregroundStyle(granted ? QingYuTheme.ink : QingYuTheme.accentButtonFg)
                    .padding(.horizontal, 12)
                    .padding(.vertical, 6)
                    .background(RoundedRectangle(cornerRadius: 8, style: .continuous).fill(granted ? QingYuTheme.surfaceSubtle : QingYuTheme.accentButtonBg))
                    .buttonStyle(.plain)
            }
        }
        .frame(maxWidth: .infinity)
    }
}

/// Shows a private app by name instead of its bundle ID. Apps that are not installed fall back to known names.
private struct PrivateAppInfo {
    let name: String
    let icon: NSImage?

    private static let knownNames = [
        "com.agilebits.onepassword7": "1Password 7",
        "com.1password.1password": "1Password",
        "com.googlecode.iterm2": "iTerm2",
        "com.mitchellh.ghostty": "Ghostty"
    ]

    @MainActor static func resolve(_ bundleID: String) -> PrivateAppInfo {
        guard let url = NSWorkspace.shared.urlForApplication(withBundleIdentifier: bundleID) else {
            return PrivateAppInfo(name: knownNames[bundleID.lowercased()] ?? bundleID, icon: nil)
        }
        let name = FileManager.default.displayName(atPath: url.path)
        return PrivateAppInfo(
            name: name.hasSuffix(".app") ? String(name.dropLast(4)) : name,
            icon: NSWorkspace.shared.icon(forFile: url.path)
        )
    }
}

/// Share one compact editor between onboarding and the full settings page.
struct CustomShortcutRow: View {
    @ObservedObject var viewModel: AppViewModel

    var body: some View {
        let recording = viewModel.capturingHotkey && viewModel.shortcutRole == .dictation
        let binding = recording ? viewModel.hotkeyDraft : viewModel.settings.customHotkey
        let active = !recording && viewModel.settings.activeHotkey != nil
        VStack(alignment: .leading, spacing: 5) {
            HStack(spacing: 10) {
                if let binding {
                    Button {
                        if !recording { viewModel.chooseCustomHotkey(binding) }
                    } label: {
                        Label(binding.title, systemImage: active ? "checkmark.circle.fill" : "keyboard")
                            .font(.qingYu(.body, weight: .semibold))
                            .foregroundStyle(active ? QingYuTheme.accent : QingYuTheme.ink)
                    }.buttonStyle(.plain)
                    Spacer(minLength: 0)
                    Picker(uiText("触发方式"), selection: Binding(
                        get: { binding.hold }, set: { viewModel.changeShortcutHold($0) }
                    )) {
                        Text(uiText("按住说话")).tag(true)
                        Text(uiText("按键切换")).tag(false)
                    }
                    .labelsHidden().pickerStyle(.segmented).fixedSize()
                    .help(binding.hold ? uiText("按住说话，松开结束") : uiText("按一下开始，再按一下结束"))
                } else {
                    Label(recording ? uiText("按下快捷键，Esc 取消") : uiText("自定义快捷键"), systemImage: "keyboard")
                        .font(.qingYu(.action, weight: .medium))
                        .foregroundStyle(recording ? QingYuTheme.accent : QingYuTheme.inkSecondary)
                    Spacer(minLength: 0)
                }
                if recording {
                    Button(uiText("取消")) { viewModel.cancelHotkeyCapture() }
                    if let binding {
                        Button(uiText("保存")) { viewModel.chooseCustomHotkey(binding) }
                            .buttonStyle(.borderedProminent).tint(QingYuTheme.accent)
                    }
                } else {
                    Button(uiText("录制快捷键")) { viewModel.beginHotkeyCapture() }
                }
            }
            .controlSize(.large)
            .frame(minHeight: 36)
            .disabled(viewModel.capturingHotkey && !recording)
            if let message = viewModel.shortcutError, viewModel.shortcutRole == .dictation {
                Text(message).font(.qingYu(.note)).foregroundStyle(QingYuTheme.warning)
            } else if recording, let binding, binding.modifiers == 0, !binding.isModifier, !(112...131).contains(binding.key) {
                Text(uiText("单独用这个键会影响正常打字，建议加修饰键。"))
                    .font(.qingYu(.note)).foregroundStyle(QingYuTheme.warning)
            }
        }
        .onDisappear { viewModel.cancelHotkeyCapture() }
    }
}

/// Extra dictation keys. Each one gives its text one treatment: a translation or a style.
/// One of each is always listed. More can be added below them.
struct ActionShortcutList: View {
    @ObservedObject var viewModel: AppViewModel

    var body: some View {
        let settings = viewModel.settings
        let added = settings.addedShortcuts.map(\.action)
        let adding = viewModel.capturingAction.flatMap { action in settings.dictationShortcuts.contains { $0.action == action } ? nil : action }
        VStack(alignment: .leading, spacing: 9) {
            ForEach(settings.mainShortcuts.map(\.action), id: \.self) { ActionShortcutRow(viewModel: viewModel, action: $0, main: true) }
            if settings.dictationShortcuts.contains(where: { $0.hotkey != nil }), !viewModel.capturingHotkey, !viewModel.isRewriteConfiguredCached() {
                HStack(spacing: 8) {
                    Text(uiText("AI 润色服务还没有配置好，这些快捷键暂时用不了。")).foregroundStyle(QingYuTheme.warning)
                    Button(uiText("去设置")) { viewModel.openRewriteSettings() }.buttonStyle(.link)
                }
                .font(.qingYu(.note))
            } else {
                Text(uiText("用这些键说话，说完直接得到译文或对应的风格，原来的快捷键不受影响。由「识别与润色」里的 AI 润色服务生成。"))
                    .font(.qingYu(.note)).foregroundStyle(QingYuTheme.inkSecondary)
                    .fixedSize(horizontal: false, vertical: true)
            }
            HStack(spacing: 10) {
                Text(uiText("更多快捷键")).font(.qingYu(.action, weight: .semibold))
                Spacer(minLength: 0)
                Menu {
                    Section(uiText("翻译")) { ForEach(TranslationLanguage.allCases) { item(.translate($0)) } }
                    Section(uiText("风格")) { ForEach(RewriteToneStyle.allCases.filter { $0 != .none }) { item(.style($0)) } }
                } label: {
                    Label(uiText("添加翻译或风格"), systemImage: "plus")
                }
                .menuStyle(.button).fixedSize().controlSize(.large)
                .disabled(viewModel.capturingHotkey || settings.dictationShortcuts.count == DictationAction.all.count)
            }
            .padding(.top, 5)
            ForEach(added + (adding.map { [$0] } ?? []), id: \.self) { ActionShortcutRow(viewModel: viewModel, action: $0, main: false) }
        }
        .onAppear { viewModel.refreshActiveRewriteSecret() }
    }

    @ViewBuilder private func item(_ action: DictationAction) -> some View {
        if !viewModel.settings.dictationShortcuts.contains(where: { $0.action == action }) {
            Button { viewModel.beginHotkeyCapture(for: .action(action)) } label: { Label(action.choice, systemImage: action.symbolName) }
        }
    }
}

private struct ActionShortcutRow: View {
    @ObservedObject var viewModel: AppViewModel
    let action: DictationAction
    let main: Bool

    var body: some View {
        let recording = viewModel.capturingAction == action
        let saved = viewModel.settings.hotkey(for: action)
        let binding = recording ? viewModel.hotkeyDraft : saved
        VStack(alignment: .leading, spacing: 5) {
            HStack(spacing: 10) {
                Label { Text(action.language == nil ? uiText("风格") : uiText("翻译")) } icon: {
                    Image(systemName: action.symbolName).frame(width: 18)
                }
                .font(.qingYu(.action, weight: .medium))
                .fixedSize().frame(width: 98, alignment: .leading)
                Picker(action.title, selection: Binding(get: { action }, set: { viewModel.changeShortcut(action, to: $0) })) {
                    ForEach(choices, id: \.self) { Text($0.choice).tag($0) }
                }
                .labelsHidden().frame(minWidth: 132, idealWidth: 172, maxWidth: 172)
                .disabled(recording)
                if let binding {
                    Text(binding.title).font(.qingYu(.body, weight: .semibold)).foregroundStyle(QingYuTheme.accent)
                } else {
                    Text(recording ? uiText("按下快捷键，Esc 取消") : uiText("未设置")).font(.qingYu(.action))
                        .foregroundStyle(recording ? QingYuTheme.accent : QingYuTheme.inkTertiary)
                }
                Spacer(minLength: 0)
                if let binding {
                    Picker(uiText("触发方式"), selection: Binding(
                        get: { binding.hold }, set: { viewModel.changeShortcutHold($0, for: action) }
                    )) {
                        Text(uiText("按住说话")).tag(true)
                        Text(uiText("按键切换")).tag(false)
                    }
                    .labelsHidden().pickerStyle(.segmented).fixedSize()
                    .help(binding.hold ? uiText("按住说话，松开结束") : uiText("按一下开始，再按一下结束"))
                }
                if recording {
                    Button(uiText("取消")) { viewModel.cancelHotkeyCapture() }
                    if let binding, viewModel.shortcutError == nil {
                        Button(uiText("保存")) { viewModel.chooseShortcut(binding, for: action) }
                            .buttonStyle(.borderedProminent).tint(QingYuTheme.accent)
                    }
                } else {
                    Button(saved == nil ? uiText("录制快捷键") : uiText("更改按键")) { viewModel.beginHotkeyCapture(for: .action(action)) }
                    if !main || saved != nil {
                        let label = main ? uiText("清除") : uiText("删除")
                        Button { viewModel.removeShortcut(for: action) } label: { Image(systemName: main ? "xmark" : "trash") }
                            .help(label).accessibilityLabel(label)
                    }
                }
            }
            .controlSize(.large).frame(minHeight: 36)
            if let problem {
                Text(problem).font(.qingYu(.note)).foregroundStyle(QingYuTheme.warning)
            } else if recording, let binding, binding.modifiers == 0, !binding.isModifier, !(112...131).contains(binding.key) {
                Text(uiText("单独用这个键会影响正常打字，建议加修饰键。"))
                    .font(.qingYu(.note)).foregroundStyle(QingYuTheme.warning)
            }
        }
        .disabled(viewModel.capturingHotkey && !recording)
    }

    /// Leaves out what other rows already do.
    private var choices: [DictationAction] {
        DictationAction.all.filter { other in
            other == action || other.isSameKind(as: action) && !viewModel.settings.dictationShortcuts.contains { $0.action == other }
        }
    }

    private var problem: String? {
        if viewModel.shortcutRole == .action(action), let message = viewModel.shortcutError { return message }
        guard viewModel.capturingAction != action, let saved = viewModel.settings.hotkey(for: action) else { return nil }
        if let conflict = viewModel.settings.shortcutProblem(saved, for: action) { return conflict }
        return viewModel.failedShortcuts.contains(action) ? uiText("快捷键注册失败，请检查按键冲突或切换组合后重试") : nil
    }
}

private struct CancelShortcutRow: View {
    @ObservedObject var viewModel: AppViewModel

    var body: some View {
        let recording = viewModel.capturingCancelKey
        let current = viewModel.settings.activeCancelHotkey
        let draft = recording ? viewModel.hotkeyDraft : current
        VStack(alignment: .leading, spacing: 5) {
            HStack(spacing: 10) {
                Label(uiText("取消听写"), systemImage: "xmark.circle")
                    .font(.qingYu(.action, weight: .medium))
                if let draft {
                    Text(draft.title).font(.qingYu(.body, weight: .semibold)).foregroundStyle(QingYuTheme.accent)
                }
                Spacer(minLength: 0)
                if recording {
                    Button(uiText("取消")) { viewModel.cancelHotkeyCapture() }
                    if let draft, viewModel.shortcutError == nil {
                        Button(uiText("保存")) { viewModel.chooseCancelHotkey(draft) }
                            .buttonStyle(.borderedProminent).tint(QingYuTheme.accent)
                    }
                } else {
                    if viewModel.settings.cancelHotkey != nil {
                        Button(uiText("恢复 Esc")) { viewModel.chooseCancelHotkey(nil) }
                    }
                    Button(uiText("更改按键")) { viewModel.beginHotkeyCapture(for: .cancel) }
                }
            }
            .disabled(viewModel.capturingHotkey && !recording)
            .controlSize(.large).frame(minHeight: 36)
            if recording, let message = viewModel.shortcutError {
                Text(message).font(.qingYu(.note)).foregroundStyle(QingYuTheme.warning)
            } else {
                Text(uiText(recording ? "按下快捷键，Esc 取消" : "仅在录音、识别或上屏前润色时生效。"))
                    .font(.qingYu(.note)).foregroundStyle(QingYuTheme.inkSecondary)
            }
        }
    }
}
