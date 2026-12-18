import SwiftUI
import QingYuCore

struct PermissionsView: View {
    @ObservedObject var viewModel: AppViewModel

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 18) {
                HStack {
                    VStack(alignment: .leading, spacing: 4) {
                        Text(uiText("权限与快捷键"))
                            .font(.qingYu(.title, weight: .bold))
                            .foregroundStyle(QingYuTheme.ink)
                        Text(uiText("录音需要麦克风权限。向其他应用直接上屏还需要辅助功能权限。"))
                            .font(.qingYu(.body))
                            .foregroundStyle(QingYuTheme.inkSecondary)
                    }
                    Spacer()
                    Button(uiText("刷新状态")) { viewModel.refreshPermissions() }
                        .buttonStyle(.bordered)
                }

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
                        primaryTitle: uiText("打开系统授权"),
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
                        HStack(spacing: 10) {
                            ForEach(HotkeyPreset.allCases) { preset in
                                let active = viewModel.settings.hotkeyPreset == preset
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
                            }
                        }

                        if viewModel.hotkeyRegistrationFailed {
                            Label(uiText("快捷键注册失败，请检查按键冲突或切换组合后重试"), systemImage: "exclamationmark.triangle")
                                .foregroundStyle(QingYuTheme.warning)
                        }
                        Toggle(uiText("说完直接把文字插入当前输入框（关闭则先弹出浮窗确认）"), isOn: Binding(
                            get: { viewModel.settings.commitStyle == .directWithUndo },
                            set: { viewModel.settings.commitStyle = $0 ? .directWithUndo : .candidateBar; viewModel.persistSettings() }
                        ))
                        .font(.qingYu(.action, weight: .medium))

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

                // Data isolation & IMKit roadmap note
                SectionCard {
                    VStack(alignment: .leading, spacing: 8) {
                        Label(uiText("本机数据"), systemImage: "folder.badge.gearshape")
                            .font(.qingYu(.section, weight: .semibold))
                        Text(uiText("词库、联想、设置和历史记录保存在\n\(viewModel.displayedDataDirectory)"))
                            .font(.qingYu(.note, design: .monospaced))
                            .foregroundStyle(QingYuTheme.inkSecondary)
                            .textSelection(.enabled)
                        Text(uiText("清语通过全局快捷键工作，无需在系统设置中添加输入法。"))
                            .font(.qingYu(.action))
                            .foregroundStyle(QingYuTheme.inkSecondary)
                            .lineSpacing(4)
                    }
                }
            }
            .padding(24)
        }
        .onAppear { viewModel.refreshPermissions() }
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
