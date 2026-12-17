import SwiftUI
import AppKit
import UniformTypeIdentifiers
import QingYuCore

struct SandboxView: View {
    @ObservedObject var viewModel: AppViewModel

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 18) {
                headerRow
                metricsRow

                HStack(alignment: .top, spacing: 16) {
                    leftInputColumn
                        .frame(maxWidth: .infinity)
                    rightEditorColumn
                        .frame(maxWidth: .infinity)
                }

                candidateStage
            }
            .padding(24)
        }
        .onChange(of: viewModel.sandboxText) { _, _ in
            viewModel.updateSandboxLiveAssociations()
        }
        .onAppear {
            if viewModel.hudMode == .hidden && viewModel.history.isEmpty {
                viewModel.simulateRawText(viewModel.sandboxRawInput, scene: viewModel.sandboxScene, previewOnly: true)
            }
        }
    }

    private var headerRow: some View {
        HStack(alignment: .center) {
            VStack(alignment: .leading, spacing: 4) {
                Text("试写与浮窗")
                    .font(.system(size: 22, weight: .bold))
                    .foregroundStyle(QingYuTheme.ink)
                Text("无需授予辅助功能权限，即可测试悬浮窗、逐项撤销、高风险建议保护与本机或在线语音识别。")
                    .font(.system(size: 13))
                    .foregroundStyle(QingYuTheme.inkSecondary)
            }
            Spacer()

            Picker("上屏模式", selection: Binding(
                get: { viewModel.settings.commitStyle },
                set: { viewModel.settings.commitStyle = $0; viewModel.persistSettings() }
            )) {
                Text("直接上屏").tag(CommitStyle.directWithUndo)
                Text("浮窗确认").tag(CommitStyle.candidateBar)
            }
            .labelsHidden()
            .pickerStyle(.segmented)
            .frame(width: 190)
        }
    }

    private var metricsRow: some View {
        HStack(spacing: 12) {
            metricCard(
                title: "识别引擎",
                value: viewModel.engineHealth.title,
                detail: viewModel.engineHealth.latencyMs.map { "[\(viewModel.engineHealth.location.label)] \(viewModel.settings.asrMode.shortTitle) · \($0) ms" } ?? "[\(viewModel.engineHealth.location.label)] \(viewModel.engineHealth.detail)",
                tint: viewModel.engineHealth.isHealthy ? QingYuTheme.success : QingYuTheme.warning,
                icon: viewModel.engineHealth.isHealthy ? "checkmark.circle" : "exclamationmark.triangle"
            )
            metricCard(
                title: "个人词库",
                value: "\(viewModel.entries.filter(\.enabled).count) 词",
                detail: "含 \(viewModel.entries.reduce(0) { $0 + $1.aliases.count }) 条别名 · 冲突 \(viewModel.store.allConflicts().filter { $0.severity >= .warning }.count) 处",
                tint: QingYuTheme.accent,
                icon: "books.vertical"
            )
            metricCard(
                title: "联想规则",
                value: "\(viewModel.associations.filter(\.enabled).count) 条",
                detail: "已记录 \(viewModel.history.count) 次上屏习惯",
                tint: QingYuTheme.indigo,
                icon: "sparkles"
            )
        }
    }

    private func metricCard(title: String, value: String, detail: String, tint: Color, icon: String) -> some View {
        SectionCard(padding: 14) {
            HStack(alignment: .top, spacing: 12) {
                Image(systemName: icon)
                    .font(.system(size: 15, weight: .semibold))
                    .foregroundStyle(tint)
                    .frame(width: 34, height: 34)
                    .background(RoundedRectangle(cornerRadius: 9, style: .continuous).fill(tint.opacity(0.14)))

                VStack(alignment: .leading, spacing: 3) {
                    Text(title)
                        .font(.system(size: 11.5, weight: .medium))
                        .foregroundStyle(QingYuTheme.inkTertiary)
                    Text(value)
                        .font(.system(size: 17, weight: .bold))
                        .monospacedDigit()
                        .foregroundStyle(QingYuTheme.ink)
                    Text(detail)
                        .font(.system(size: 11.5))
                        .foregroundStyle(QingYuTheme.inkSecondary)
                        .lineLimit(1)
                }
                Spacer(minLength: 0)
            }
        }
    }

    private var leftInputColumn: some View {
        SectionCard(padding: 16) {
            VStack(alignment: .leading, spacing: 12) {
                HStack {
                    Label("模拟语音 / 本地音频输入", systemImage: "mic.badge.plus")
                        .font(.system(size: 13.5, weight: .semibold))
                        .foregroundStyle(QingYuTheme.ink)
                    Spacer()
                    Picker("场景", selection: $viewModel.sandboxScene) {
                        ForEach(SceneMode.concreteCases) { mode in
                            Text(mode.title).tag(mode)
                        }
                    }
                    .labelsHidden()
                    .frame(width: 92)
                }

                FlowLayout(spacing: 6, lineSpacing: 6) {
                    ForEach(AppViewModel.demoSamples) { sample in
                        Button {
                            viewModel.loadDemoSample(sample)
                        } label: {
                            HStack(spacing: 4) {
                                Text(sample.title)
                                    .font(.system(size: 11.5, weight: .medium))
                                Text(sample.tag)
                                    .font(.system(size: 10.5))
                                    .foregroundStyle(QingYuTheme.accent)
                            }
                            .foregroundStyle(QingYuTheme.ink)
                            .padding(.horizontal, 9)
                            .padding(.vertical, 5)
                            .background(RoundedRectangle(cornerRadius: 8, style: .continuous).fill(QingYuTheme.surfaceSubtle))
                            .overlay(RoundedRectangle(cornerRadius: 8, style: .continuous).strokeBorder(QingYuTheme.border, lineWidth: 1))
                        }
                        .buttonStyle(.plain)
                    }
                }

                TextEditor(text: $viewModel.sandboxRawInput)
                    .font(.system(size: 13.5))
                    .lineSpacing(4)
                    .scrollContentBackground(.hidden)
                    .padding(10)
                    .frame(height: 112)
                    .background(RoundedRectangle(cornerRadius: 9, style: .continuous).fill(QingYuTheme.surfaceSubtle.opacity(0.75)))
                    .overlay(RoundedRectangle(cornerRadius: 9, style: .continuous).strokeBorder(QingYuTheme.border, lineWidth: 1))

                HStack(spacing: 8) {
                    Button {
                        viewModel.simulateRawText(viewModel.sandboxRawInput, scene: viewModel.sandboxScene)
                    } label: {
                        Label("生成结果", systemImage: "wand.and.stars")
                            .font(.system(size: 12.5, weight: .semibold))
                            .foregroundStyle(QingYuTheme.accentButtonFg)
                            .padding(.horizontal, 13)
                            .padding(.vertical, 7)
                            .background(RoundedRectangle(cornerRadius: 8, style: .continuous).fill(QingYuTheme.accentButtonBg))
                    }
                    .buttonStyle(.plain)

                    Button {
                        pickAudioFile()
                    } label: {
                        Label("识别本地 WAV", systemImage: "waveform.path.ecg")
                            .font(.system(size: 12, weight: .medium))
                            .foregroundStyle(QingYuTheme.ink)
                            .padding(.horizontal, 11)
                            .padding(.vertical, 7)
                            .background(RoundedRectangle(cornerRadius: 8, style: .continuous).fill(QingYuTheme.surfaceSubtle))
                            .overlay(RoundedRectangle(cornerRadius: 8, style: .continuous).strokeBorder(QingYuTheme.border, lineWidth: 1))
                    }
                    .buttonStyle(.plain)

                    Spacer()

                    Button {
                        viewModel.toggleRecording(inSandbox: true)
                    } label: {
                        Label(
                            viewModel.recorder.isRecording ? "停止录音" : "录音测试",
                            systemImage: viewModel.recorder.isRecording ? "stop.circle.fill" : "mic.fill"
                        )
                        .font(.system(size: 12, weight: .medium))
                        .foregroundStyle(viewModel.recorder.isRecording ? QingYuTheme.danger : QingYuTheme.accent)
                        .padding(.horizontal, 11)
                        .padding(.vertical, 7)
                        .background(
                            RoundedRectangle(cornerRadius: 8, style: .continuous)
                                .fill(viewModel.recorder.isRecording ? QingYuTheme.dangerSoft : QingYuTheme.accentSoft)
                        )
                    }
                    .buttonStyle(.plain)
                    .help("首次录音时会向 macOS 请求麦克风权限，音频仅发往本机 127.0.0.1")
                }
            }
        }
    }

    private var rightEditorColumn: some View {
        SectionCard(padding: 16) {
            VStack(alignment: .leading, spacing: 12) {
                HStack {
                    Label("试写区（上屏目标）", systemImage: "doc.text")
                        .font(.system(size: 13.5, weight: .semibold))
                        .foregroundStyle(QingYuTheme.ink)
                    Spacer()
                    if !viewModel.sandboxText.isEmpty {
                        Button("复制") { viewModel.copyText(viewModel.sandboxText) }
                            .font(.system(size: 12, weight: .medium))
                            .buttonStyle(.plain)
                            .foregroundStyle(QingYuTheme.accent)
                        Button("清空") { viewModel.sandboxText = "" }
                            .font(.system(size: 12))
                            .buttonStyle(.plain)
                            .foregroundStyle(QingYuTheme.inkSecondary)
                            .padding(.leading, 10)
                    }
                }

                ZStack(alignment: .topLeading) {
                    TextEditor(text: $viewModel.sandboxText)
                        .font(.system(size: 14))
                        .lineSpacing(5)
                        .scrollContentBackground(.hidden)
                        .padding(10)
                        .frame(height: 148)
                        .background(RoundedRectangle(cornerRadius: 9, style: .continuous).fill(QingYuTheme.canvas.opacity(0.75)))
                        .overlay(RoundedRectangle(cornerRadius: 9, style: .continuous).strokeBorder(QingYuTheme.border, lineWidth: 1))

                    if viewModel.sandboxText.isEmpty {
                        Text("点击左侧「生成结果」后在下方浮窗中确认上屏；也可以直接输入「产品评」「qwe」或「收到」体验实时词库与联想补全。")
                            .font(.system(size: 13))
                            .foregroundStyle(QingYuTheme.inkTertiary)
                            .lineSpacing(4)
                            .padding(15)
                            .allowsHitTesting(false)
                    }
                }

                if !viewModel.sandboxLiveAssociations.isEmpty {
                    VStack(alignment: .leading, spacing: 5) {
                        Text("实时联想（点击直接补全/续写）")
                            .font(.system(size: 11, weight: .medium))
                            .foregroundStyle(QingYuTheme.inkSecondary)
                        FlowLayout(spacing: 6, lineSpacing: 5) {
                            ForEach(viewModel.sandboxLiveAssociations) { item in
                                Button {
                                    viewModel.applySandboxLiveAssociation(item)
                                } label: {
                                    HStack(spacing: 4) {
                                        Text(item.displayText)
                                            .font(.system(size: 12))
                                            .foregroundStyle(QingYuTheme.ink)
                                        Text(item.source.label)
                                            .font(.system(size: 10.5, weight: .medium))
                                            .foregroundStyle(QingYuTheme.indigo)
                                    }
                                    .padding(.horizontal, 9)
                                    .padding(.vertical, 4)
                                    .background(RoundedRectangle(cornerRadius: 7, style: .continuous).fill(QingYuTheme.indigoSoft))
                                }
                                .buttonStyle(.plain)
                            }
                        }
                    }
                } else {
                    HStack(spacing: 6) {
                        Image(systemName: "lightbulb")
                            .font(.system(size: 11.5))
                            .foregroundStyle(QingYuTheme.inkTertiary)
                        Text("提示：输入「收到」「产品评审会」「需求文」或「qwe」可触发实时补全。")
                            .font(.system(size: 11.5))
                            .foregroundStyle(QingYuTheme.inkTertiary)
                    }
                }
            }
        }
    }

    private var candidateStage: some View {
        VStack(alignment: .leading, spacing: 10) {
            HStack {
                Text("悬浮输入窗实时预览（默认收起抽屉，减少遮挡）")
                    .font(.system(size: 14, weight: .semibold))
                    .foregroundStyle(QingYuTheme.ink)
                Spacer()
                Button {
                    viewModel.showFloatingPanel(!viewModel.isFloatingPanelVisible)
                } label: {
                    Label(
                        viewModel.isFloatingPanelVisible ? "收回桌面浮窗" : "以独立浮窗悬浮在桌面",
                        systemImage: "arrow.up.forward.app"
                    )
                    .font(.system(size: 12, weight: .medium))
                    .foregroundStyle(QingYuTheme.accent)
                }
                .buttonStyle(.plain)
            }

            ZStack {
                RoundedRectangle(cornerRadius: 14, style: .continuous)
                    .fill(QingYuTheme.surfaceSubtle.opacity(0.45))
                    .overlay(
                        RoundedRectangle(cornerRadius: 14, style: .continuous)
                            .strokeBorder(QingYuTheme.border, style: StrokeStyle(lineWidth: 1, dash: [5, 4]))
                    )

                Group {
                    if viewModel.hudMode == .hidden {
                        VStack(spacing: 10) {
                            TaroBirdSilhouette(size: 42)
                            Text("点击上方「生成结果」或任意样例，在这里体验可编辑浮窗与按需展开抽屉。")
                                .font(.system(size: 13))
                                .foregroundStyle(QingYuTheme.inkSecondary)
                            Button("加载默认样例预览") {
                                viewModel.simulateRawText(viewModel.sandboxRawInput, scene: viewModel.sandboxScene, previewOnly: true)
                            }
                            .buttonStyle(.plain)
                            .font(.system(size: 12, weight: .semibold))
                            .foregroundStyle(QingYuTheme.accent)
                            .padding(.horizontal, 12)
                            .padding(.vertical, 6)
                            .background(Capsule().fill(QingYuTheme.accentSoft))
                        }
                        .padding(32)
                    } else {
                        FloatingHUDView(viewModel: viewModel)
                    }
                }
                .padding(10)
            }
            .frame(minHeight: 190)
        }
    }

    private func pickAudioFile() {
        let panel = NSOpenPanel()
        panel.title = "选择本地音频文件（将发往 \(viewModel.settings.asrMode.shortTitle)）"
        panel.allowedContentTypes = [.wav, .mp3, .mpeg4Audio, .aiff, .audio]
        panel.allowsMultipleSelection = false
        panel.canChooseDirectories = false
        if panel.runModal() == .OK, let url = panel.url {
            viewModel.transcribeLocalAudioFile(url)
        }
    }
}
