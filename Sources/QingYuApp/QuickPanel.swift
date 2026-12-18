import SwiftUI
import AppKit
import QingYuCore

/// Shared by the sidebar, menu bar and floating panel.
struct ReadingSizeControl: View {
    @ObservedObject var viewModel: AppViewModel

    var body: some View {
        HStack(spacing: 8) {
            Text("字号")
                .font(.qingYu(.action, weight: .medium))
                .foregroundStyle(QingYuTheme.inkSecondary)
            Spacer(minLength: 0)
            HStack(spacing: 2) {
                sizeButton(false)
                sizeButton(true)
            }
            .padding(3)
            .background(QingYuTheme.surfaceSubtle, in: RoundedRectangle(cornerRadius: 10))
            .overlay(RoundedRectangle(cornerRadius: 10).strokeBorder(QingYuTheme.border))
        }
    }

    private func sizeButton(_ large: Bool) -> some View {
        let selected = viewModel.settings.prefersLargeText == large
        return Button {
            viewModel.settings.prefersLargeText = large
            viewModel.persistSettings()
        } label: {
            Text(large ? "大字" : "标准")
                .font(.system(size: large ? 16 : 14, weight: selected ? .semibold : .medium))
                .foregroundStyle(selected ? QingYuTheme.accentButtonFg : QingYuTheme.inkSecondary)
                .frame(width: 65, height: 31)
                .background(selected ? QingYuTheme.accentButtonBg : Color.clear, in: RoundedRectangle(cornerRadius: 8))
                .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .accessibilityLabel(large ? "使用大字号" : "使用标准字号")
        .accessibilityAddTraits(selected ? .isSelected : [])
    }
}

struct FloatingLauncher: View {
    @ObservedObject var viewModel: AppViewModel

    var body: some View {
        let recording = viewModel.recorder.isRecording
        let action = recording ? "结束听写" : "开始听写"
        HStack(spacing: 6) {
            Button { viewModel.setLauncher(.expanded) } label: {
                HStack(spacing: 7) {
                    QingYuLogoMark(size: 34)
                    Text("清语").font(.qingYu(.section, weight: .semibold))
                    Image(systemName: "chevron.up").font(.qingYu(.caption, weight: .semibold))
                        .foregroundStyle(QingYuTheme.inkSecondary)
                }
                .padding(.horizontal, 7)
                .frame(minHeight: 44)
                .contentShape(Rectangle())
            }
            .buttonStyle(.plain)
            .help("展开清语面板")
            .accessibilityLabel("展开清语面板")
            Button { viewModel.toggleRecording(inSandbox: false) } label: {
                Image(systemName: recording ? "stop.fill" : "mic.fill")
                    .font(.qingYu(.editor, weight: .semibold))
                    .foregroundStyle(QingYuTheme.accentButtonFg)
                    .frame(width: 43, height: 43)
                    .background(recording ? QingYuTheme.danger : QingYuTheme.accentButtonBg, in: Circle())
            }
            .buttonStyle(.plain)
            .accessibilityLabel(action)
            .help("\(action) · \(viewModel.settings.hotkeyPreset.title)")
        }
        .padding(6)
        .foregroundStyle(QingYuTheme.ink)
        .background(Capsule().fill(QingYuTheme.hudBackground)
            .shadow(color: .black.opacity(0.15), radius: 10, y: 4))
        .overlay(Capsule().strokeBorder(QingYuTheme.border))
        .contextMenu { Button("关闭桌面浮标") { viewModel.setLauncher(.closed) } }
    }
}

/// A visible on/off cue even when the nonactivating desktop panel isn't key.
private struct PanelSwitch: ToggleStyle {
    func makeBody(configuration: Configuration) -> some View {
        Button { configuration.isOn.toggle() } label: {
            HStack(spacing: 10) {
                configuration.label
                Spacer(minLength: 8)
                Capsule()
                    .fill(configuration.isOn ? QingYuTheme.accentButtonBg : QingYuTheme.surfaceSubtle)
                    .frame(width: 50, height: 28)
                    .overlay(Capsule().strokeBorder(QingYuTheme.borderStrong.opacity(0.7)))
                    .overlay(alignment: configuration.isOn ? .trailing : .leading) {
                        Circle()
                            .fill(configuration.isOn ? QingYuTheme.accentButtonFg : QingYuTheme.inkSecondary)
                            .frame(width: 22, height: 22)
                            .padding(3)
                    }
                    .overlay(alignment: .leading) {
                        if configuration.isOn {
                            Image(systemName: "checkmark")
                                .font(.system(size: 12, weight: .bold))
                                .foregroundStyle(QingYuTheme.accentButtonFg).padding(.leading, 8)
                        }
                    }
                    .accessibilityHidden(true)
            }
            .frame(minHeight: 38)
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .accessibilityValue(configuration.isOn ? "已开启" : "已关闭")
    }
}

struct QuickPanel: View {
    @ObservedObject var viewModel: AppViewModel
    var floating = false
    @Environment(\.openWindow) private var openWindow
    @State private var copied: UUID?
    private var busy: Bool { if case .transcribing = viewModel.hudMode { return true }; return false }
    private var recording: Bool { viewModel.recorder.isRecording }

    var body: some View {
        VStack(alignment: .leading, spacing: 14) {
            HStack(spacing: 11) {
                QingYuLogoMark(size: 42)
                VStack(alignment: .leading, spacing: 3) {
                    Text("清语输入法").font(.qingYu(.editor, weight: .semibold))
                    Text(viewModel.engineStatusLine)
                        .font(.qingYu(.note))
                        .foregroundStyle(QingYuTheme.inkSecondary)
                        .lineLimit(1)
                }
                Spacer()
                if floating {
                    headerButton("chevron.down", "收起为浮标") { viewModel.setLauncher(.compact) }
                    headerButton("xmark", "关闭浮标") { viewModel.setLauncher(.closed) }
                } else {
                    EngineLocationBadge(location: viewModel.currentEngineLocation, compact: true)
                }
            }

            Button {
                if busy { viewModel.dismissHUD() }
                else { viewModel.toggleRecording(inSandbox: false) }
            } label: {
                HStack(spacing: 10) {
                    Image(systemName: busy ? "xmark.circle" : (recording ? "stop.circle.fill" : "mic.fill"))
                        .font(.qingYu(.heading, weight: .medium))
                    Text(busy ? "取消识别" : (recording ? "结束听写" : "开始听写"))
                        .font(.qingYu(.section, weight: .semibold))
                    Spacer(minLength: 4)
                    if !busy {
                        Text(viewModel.settings.hotkeyPreset.title)
                            .font(.qingYu(.note, weight: .medium, design: .rounded))
                            .padding(.horizontal, 9).padding(.vertical, 5)
                            .background(.primary.opacity(0.12), in: RoundedRectangle(cornerRadius: 7))
                    }
                }
                .padding(.horizontal, 16)
                .frame(minHeight: 56)
                .foregroundStyle(recording ? .white : QingYuTheme.accentButtonFg)
                .background(recording ? QingYuTheme.danger : QingYuTheme.accentButtonBg,
                            in: RoundedRectangle(cornerRadius: 14, style: .continuous))
            }
            .buttonStyle(.plain)

            if viewModel.hotkeyRegistrationFailed {
                Label("快捷键不可用，请在「权限与快捷键」中更换", systemImage: "exclamationmark.triangle")
                    .font(.qingYu(.note)).foregroundStyle(QingYuTheme.warning)
            }

            VStack(spacing: 8) {
                Toggle(isOn: Binding(
                    get: { viewModel.settings.commitStyle == .directWithUndo },
                    set: { viewModel.settings.commitStyle = $0 ? .directWithUndo : .candidateBar; viewModel.persistSettings() }
                )) {
                    Label("直接上屏", systemImage: "text.cursor")
                }
                .toggleStyle(PanelSwitch())

                if !floating {
                    Toggle(isOn: Binding(
                        get: { viewModel.launcher != .closed },
                        set: { viewModel.setLauncher($0 ? .compact : .closed) }
                    )) { Label("桌面浮标", systemImage: "macwindow") }
                    .toggleStyle(PanelSwitch())
                }
            }
            .font(.qingYu(.body, weight: .medium))
            Divider()
            ReadingSizeControl(viewModel: viewModel)

            if !viewModel.history.isEmpty && !floating {
                Divider()
                Text("最近听写").font(.qingYu(.note, weight: .semibold))
                    .foregroundStyle(QingYuTheme.inkSecondary)
                VStack(spacing: 2) {
                    ForEach(viewModel.history.prefix(3)) { item in
                        Button {
                            if viewModel.copyText(item.finalText) { copied = item.id }
                        } label: {
                            HStack(spacing: 10) {
                                Text(item.finalText).lineLimit(1)
                                Spacer(minLength: 0)
                                Image(systemName: copied == item.id ? "checkmark" : "doc.on.doc")
                                    .foregroundStyle(copied == item.id ? QingYuTheme.success : QingYuTheme.inkSecondary)
                            }
                            .font(.qingYu(.action))
                            .frame(minHeight: 34)
                            .contentShape(Rectangle())
                        }
                        .help("复制这条听写")
                        .buttonStyle(.plain)
                    }
                }
            }
            Divider()
            HStack {
                Button {
                    if floating { viewModel.setLauncher(.compact) }
                    if floating, let reopen = viewModel.reopenMainWindow { reopen() }
                    else { openWindow(id: "main") }
                    NSApp.activate(ignoringOtherApps: true)
                } label: {
                    Label("打开主窗口", systemImage: "rectangle.split.2x1")
                        .frame(minHeight: 32).contentShape(Rectangle())
                }
                Spacer()
                if floating {
                    EngineLocationBadge(location: viewModel.currentEngineLocation, compact: true)
                } else {
                    Button { NSApp.terminate(nil) } label: {
                        Label("退出", systemImage: "power")
                            .frame(minHeight: 32).contentShape(Rectangle())
                    }
                    .foregroundStyle(QingYuTheme.inkSecondary)
                }
            }
            .font(.qingYu(.action, weight: .medium)).buttonStyle(.plain)
        }
        .padding(19)
        .frame(width: QingYuTheme.largeText ? 396 : 358)
        .foregroundStyle(QingYuTheme.ink)
        .background(RoundedRectangle(cornerRadius: 20, style: .continuous)
            .fill(QingYuTheme.hudBackground)
            .shadow(color: .black.opacity(floating ? 0.14 : 0), radius: 12, y: 4))
        .overlay(RoundedRectangle(cornerRadius: 20, style: .continuous).strokeBorder(QingYuTheme.border))
        .onAppear { copied = nil }
    }

    private func headerButton(_ symbol: String, _ label: String, _ action: @escaping () -> Void) -> some View {
        Button(action: action) {
            Image(systemName: symbol).font(.qingYu(.action, weight: .medium))
                .frame(width: 34, height: 34)
                .background(QingYuTheme.surfaceSubtle, in: Circle())
        }
        .buttonStyle(.plain)
        .accessibilityLabel(label)
        .help(label)
    }
}
