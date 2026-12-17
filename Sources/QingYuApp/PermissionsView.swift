import SwiftUI
import QingYuCore

struct PermissionsView: View {
    @ObservedObject var viewModel: AppViewModel

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 18) {
                HStack {
                    VStack(alignment: .leading, spacing: 4) {
                        Text("权限与快捷键")
                            .font(.system(size: 22, weight: .bold))
                            .foregroundStyle(QingYuTheme.ink)
                        Text("本应用不会自动修改任何系统安全设置；以下权限仅在你主动点击授权按钮后向 macOS 发起请求。")
                            .font(.system(size: 13))
                            .foregroundStyle(QingYuTheme.inkSecondary)
                    }
                    Spacer()
                    Button("刷新状态") { viewModel.refreshPermissions() }
                        .buttonStyle(.bordered)
                }

                // Permission cards
                HStack(spacing: 14) {
                    permissionCard(
                        title: "麦克风权限",
                        status: viewModel.micPermission.title,
                        granted: viewModel.micPermission == .authorized,
                        reason: "仅在你触发录音时采集 16kHz 单声道音频，识别完成后立即删除临时 WAV 文件。",
                        primaryTitle: viewModel.micPermission == .notDetermined ? "请求麦克风权限" : "打开系统设置",
                        primaryAction: {
                            if viewModel.micPermission == .notDetermined {
                                viewModel.requestMicrophonePermission()
                            } else {
                                viewModel.openMicrophoneSettings()
                            }
                        }
                    )

                    permissionCard(
                        title: "辅助功能权限",
                        status: viewModel.accessibilityTrusted ? "已授权" : "未授权",
                        granted: viewModel.accessibilityTrusted,
                        reason: "用于向微信、飞书、Cursor 等其他应用的当前光标发送 ⌘V 上屏（并恢复原剪贴板）。未授权时会自动降级为复制到剪贴板，不影响试写区。",
                        primaryTitle: "打开系统授权",
                        primaryAction: {
                            viewModel.requestAccessibilityPermission()
                        }
                    )
                }

                // Hotkey preset
                SectionCard {
                    VStack(alignment: .leading, spacing: 12) {
                        Text("全局语音触发快捷键")
                            .font(.system(size: 14, weight: .semibold))
                        HStack(spacing: 10) {
                            ForEach(HotkeyPreset.allCases) { preset in
                                let active = viewModel.settings.hotkeyPreset == preset
                                Button {
                                    viewModel.selectHotkeyPreset(preset)
                                } label: {
                                    VStack(alignment: .leading, spacing: 6) {
                                        HStack {
                                            Text(preset.title)
                                                .font(.system(size: 13.5, weight: .semibold, design: .rounded))
                                                .foregroundStyle(QingYuTheme.ink)
                                            Spacer()
                                            Image(systemName: active ? "checkmark.circle.fill" : "circle")
                                                .foregroundStyle(active ? QingYuTheme.accent : QingYuTheme.inkTertiary)
                                        }
                                        Text(preset.note)
                                            .font(.system(size: 11.5))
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
                            Label("快捷键注册失败，请检查按键冲突或切换组合后重试", systemImage: "exclamationmark.triangle")
                                .foregroundStyle(QingYuTheme.warning)
                        }
                        Toggle("说完直接把文字插入当前输入框（关闭则先弹出浮窗确认）", isOn: Binding(
                            get: { viewModel.settings.commitStyle == .directWithUndo },
                            set: { viewModel.settings.commitStyle = $0 ? .directWithUndo : .candidateBar; viewModel.persistSettings() }
                        ))
                        .font(.system(size: 12.5, weight: .medium))

                        Toggle("手动上屏前也检测前台应用变化（自动上屏始终检测）", isOn: Binding(
                            get: { viewModel.settings.guardFocusChange },
                            set: { viewModel.settings.guardFocusChange = $0; viewModel.persistSettings() }
                        ))
                        .font(.system(size: 12.5))

                        Toggle("显示录音、识别和完成浮窗（需确认或处理错误时仍会显示）", isOn: Binding(
                            get: { viewModel.settings.showFloatingHUD },
                            set: { viewModel.settings.showFloatingHUD = $0; viewModel.persistSettings() }
                        ))
                        .font(.system(size: 12.5))
                    }
                }

                // Data isolation & IMKit roadmap note
                SectionCard {
                    VStack(alignment: .leading, spacing: 8) {
                        Label("独立数据目录与系统输入法演进", systemImage: "folder.badge.gearshape")
                            .font(.system(size: 14, weight: .semibold))
                        Text("当前词库、联想规则、设置与历史保存在：\(viewModel.store.dataDirectory.path)")
                            .font(.system(size: 11.5, design: .monospaced))
                            .foregroundStyle(QingYuTheme.inkSecondary)
                            .textSelection(.enabled)
                        Text("说明：当前原型采用「非激活浮窗 + 全局快捷键」形态（与 Typeless / VoiceInk 一致），无需安装到 ~/Library/Input Methods/ 即可快速迭代。后续如需直接出现在 macOS 菜单栏输入法切换列表、获得光标精确坐标与行内下划线预编辑区，可在阶段三基于同一个 QingYuCore 封装 InputMethodKit 外壳。")
                            .font(.system(size: 12))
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
                        .font(.system(size: 14.5, weight: .semibold))
                    Spacer()
                    PillTag(
                        text: status,
                        foreground: granted ? QingYuTheme.success : QingYuTheme.warning,
                        background: granted ? QingYuTheme.successSoft : QingYuTheme.warningSoft,
                        icon: granted ? "checkmark.circle.fill" : "exclamationmark.circle"
                    )
                }
                Text(reason)
                    .font(.system(size: 12))
                    .foregroundStyle(QingYuTheme.inkSecondary)
                    .lineSpacing(4)
                Spacer(minLength: 4)
                Button(primaryTitle, action: primaryAction)
                    .font(.system(size: 12, weight: .semibold))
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
