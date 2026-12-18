import SwiftUI
import QingYuCore

struct ModesView: View {
    @ObservedObject var viewModel: AppViewModel
    @State private var previewScene: SceneMode = .general
    private let sampleRaw = "嗯，那个，我们今天把Mac上的原型跑通,不对,是先用Qwen 3 ASR测一下延迟!第一，响应够快。第二，支持中文排版。"

    private var previewOutput: FormatOutput {
        ChineseFormatter.format(
            rawText: sampleRaw,
            scene: previewScene,
            settings: viewModel.settings,
            entries: viewModel.entries
        )
    }

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 18) {
                VStack(alignment: .leading, spacing: 4) {
                    Text(uiText("场景与排版"))
                        .font(.qingYu(.title, weight: .bold))
                        .foregroundStyle(QingYuTheme.ink)
                    Text(uiText("按当前前台应用自动切换中文语气与标点，并精细控制混排空格、口水词与分点规则。"))
                        .font(.qingYu(.body))
                        .foregroundStyle(QingYuTheme.inkSecondary)
                }

                // TaroBird palette selector
                SectionCard {
                    VStack(alignment: .leading, spacing: 10) {
                        HStack {
                            Text(uiText("外观配色（TaroBird 系列）"))
                                .font(.qingYu(.section, weight: .semibold))
                            Spacer()
                            Text(uiText("默认跟随 TaroBird 黑白 · 浅暖灰，深浅色随系统"))
                                .font(.qingYu(.note))
                                .foregroundStyle(QingYuTheme.inkTertiary)
                        }
                        LazyVGrid(columns: Array(repeating: GridItem(.flexible(), spacing: 10),
                                                 count: QingYuTheme.largeText ? 2 : 4), spacing: 10) {
                            ForEach(AppPalette.allCases) { p in
                                let sw = QingYuTheme.swatchPair(for: p)
                                let active = viewModel.settings.palette == p
                                Button {
                                    viewModel.settings.palette = p
                                    viewModel.persistSettings()
                                } label: {
                                    HStack(spacing: 10) {
                                        ZStack {
                                            RoundedRectangle(cornerRadius: 7, style: .continuous)
                                                .fill(sw.rail)
                                                .frame(width: 30, height: 26)
                                                .overlay(RoundedRectangle(cornerRadius: 7).strokeBorder(QingYuTheme.border, lineWidth: 0.8))
                                            Circle()
                                                .fill(sw.accent)
                                                .frame(width: 12, height: 12)
                                        }
                                        VStack(alignment: .leading, spacing: 1) {
                                            Text(p == .monoWarmGray ? uiText("浅暖灰") : p.title)
                                                .font(.qingYu(.action, weight: .semibold))
                                                .foregroundStyle(QingYuTheme.ink)
                                            Text(p == .monoWarmGray ? uiText("默认") : p.subtitle)
                                                .font(.qingYu(.caption))
                                                .foregroundStyle(QingYuTheme.inkTertiary)
                                        }
                                        Spacer(minLength: 0)
                                        if active {
                                            Image(systemName: "checkmark.circle.fill")
                                                .font(.qingYu(.body))
                                                .foregroundStyle(QingYuTheme.accent)
                                        }
                                    }
                                    .padding(10)
                                    .frame(maxWidth: .infinity, alignment: .leading)
                                    .background(RoundedRectangle(cornerRadius: 10).fill(active ? QingYuTheme.accentSoft : QingYuTheme.surfaceSubtle.opacity(0.6)))
                                    .overlay(RoundedRectangle(cornerRadius: 10).strokeBorder(active ? QingYuTheme.accentBorder : QingYuTheme.border, lineWidth: 1))
                                }
                                .buttonStyle(.plain)
                            }
                        }
                    }
                }

                // Scene cards
                SectionCard {
                    VStack(alignment: .leading, spacing: 12) {
                        HStack {
                            Text(uiText("默认场景模式"))
                                .font(.qingYu(.section, weight: .semibold))
                            Spacer()
                            Picker("", selection: Binding(
                                get: { viewModel.settings.defaultScene },
                                set: { viewModel.settings.defaultScene = $0; viewModel.persistSettings() }
                            )) {
                                ForEach(SceneMode.allCases) { mode in
                                    Text(mode.title).tag(mode)
                                }
                            }
                            .labelsHidden()
                            .frame(width: 140)
                        }

                        LazyVGrid(columns: [GridItem(.flexible()), GridItem(.flexible()), GridItem(.flexible())], spacing: 10) {
                            ForEach(SceneMode.concreteCases) { mode in
                                let selected = previewScene == mode
                                Button {
                                    previewScene = mode
                                } label: {
                                    VStack(alignment: .leading, spacing: 6) {
                                        HStack {
                                            Image(systemName: mode.symbolName)
                                                .foregroundStyle(selected ? QingYuTheme.accent : QingYuTheme.inkSecondary)
                                            Text(mode.title)
                                                .font(.qingYu(.body, weight: .semibold))
                                                .foregroundStyle(QingYuTheme.ink)
                                            Spacer()
                                            Text(uiText("首选：\(mode.defaultStyle.title)"))
                                                .font(.qingYu(.caption))
                                                .foregroundStyle(QingYuTheme.accent)
                                        }
                                        Text(mode.subtitle)
                                            .font(.qingYu(.note))
                                            .foregroundStyle(QingYuTheme.inkSecondary)
                                            .lineLimit(2)
                                            .multilineTextAlignment(.leading)
                                    }
                                    .padding(12)
                                    .frame(maxWidth: .infinity, alignment: .leading)
                                    .background(RoundedRectangle(cornerRadius: 10).fill(selected ? QingYuTheme.accentSoft.opacity(0.6) : QingYuTheme.surfaceSubtle.opacity(0.7)))
                                    .overlay(RoundedRectangle(cornerRadius: 10).strokeBorder(selected ? QingYuTheme.accentBorder : QingYuTheme.border, lineWidth: 1))
                                }
                                .buttonStyle(.plain)
                            }
                        }
                    }
                }

                // Formatting switches + live diff
                HStack(alignment: .top, spacing: 14) {
                    SectionCard {
                        VStack(alignment: .leading, spacing: 12) {
                            Text(uiText("中文整理规则"))
                                .font(.qingYu(.section, weight: .semibold))
                            ruleToggle(uiText("去除句首/独立口水词"), desc: uiText("清理「嗯、啊、那个、就是说」，保留「那个文件」等正常用语"), binding: Binding(
                                get: { viewModel.settings.removeFillers },
                                set: { viewModel.settings.removeFillers = $0; viewModel.persistSettings() }
                            ))
                            ruleToggle(uiText("检测中途改口（默认仅作建议）"), desc: uiText("如「……不对，是……」，默认放入「建议」抽屉供确认，不静默覆盖"), binding: Binding(
                                get: { viewModel.settings.applySelfCorrection },
                                set: { viewModel.settings.applySelfCorrection = $0; viewModel.persistSettings() }
                            ))
                            ruleToggle(uiText("允许自动应用高风险改写（不推荐）"), desc: uiText("开启后会自动应用改口删句与高风险别名；默认关闭以保护原意、数字与否定词"), binding: Binding(
                                get: { viewModel.settings.autoApplyHighRiskEdits },
                                set: { viewModel.settings.autoApplyHighRiskEdits = $0; viewModel.persistSettings() }
                            ))
                            ruleToggle(uiText("中英文之间自动加空格"), desc: uiText("在 Mac 上用 Swift 开发（盘古之白）"), binding: Binding(
                                get: { viewModel.settings.autoSpaceCJK },
                                set: { viewModel.settings.autoSpaceCJK = $0; viewModel.persistSettings() }
                            ))
                            ruleToggle(uiText("规范中文全角标点"), desc: uiText("紧邻中文的 , ? ! : 转为中文标点，保护 URL 与数字"), binding: Binding(
                                get: { viewModel.settings.normalizePunctuation },
                                set: { viewModel.settings.normalizePunctuation = $0; viewModel.persistSettings() }
                            ))
                            ruleToggle(uiText("自动分点排版"), desc: uiText("识别「第一/第二/第三」「首先/其次/最后」并生成列表"), binding: Binding(
                                get: { viewModel.settings.autoBulletedList },
                                set: { viewModel.settings.autoBulletedList = $0; viewModel.persistSettings() }
                            ))
                        }
                    }
                    .frame(maxWidth: .infinity)

                    SectionCard {
                        VStack(alignment: .leading, spacing: 12) {
                            HStack {
                                Text(uiText("实时排版对比（\(previewScene.title)）"))
                                    .font(.qingYu(.section, weight: .semibold))
                                Spacer()
                                PillTag(text: uiText("离线 < 5 ms"), foreground: QingYuTheme.success, background: QingYuTheme.successSoft)
                            }
                            VStack(alignment: .leading, spacing: 4) {
                                Text(uiText("原始听写")).font(.qingYu(.caption, weight: .semibold)).foregroundStyle(QingYuTheme.inkTertiary)
                                Text(sampleRaw)
                                    .font(.qingYu(.action))
                                    .foregroundStyle(QingYuTheme.inkSecondary)
                                    .lineSpacing(4)
                                    .padding(10)
                                    .frame(maxWidth: .infinity, alignment: .leading)
                                    .background(RoundedRectangle(cornerRadius: 8).fill(QingYuTheme.surfaceSubtle))
                            }
                            VStack(alignment: .leading, spacing: 4) {
                                Text(uiText("整理首选（\(previewOutput.candidates.first?.style.title ?? "-")）"))
                                    .font(.qingYu(.caption, weight: .semibold))
                                    .foregroundStyle(QingYuTheme.accent)
                                Text(previewOutput.candidates.first?.text ?? "")
                                    .font(.qingYu(.body, weight: .medium))
                                    .foregroundStyle(QingYuTheme.ink)
                                    .lineSpacing(5)
                                    .padding(10)
                                    .frame(maxWidth: .infinity, alignment: .leading)
                                    .background(RoundedRectangle(cornerRadius: 8).fill(QingYuTheme.accentSoft.opacity(0.6)))
                                    .overlay(RoundedRectangle(cornerRadius: 8).strokeBorder(QingYuTheme.accentBorder, lineWidth: 1))
                            }
                            Spacer(minLength: 0)
                        }
                    }
                    .frame(maxWidth: .infinity)
                }

                // Commit style
                SectionCard {
                    VStack(alignment: .leading, spacing: 10) {
                        Text(uiText("上屏交互方式"))
                            .font(.qingYu(.section, weight: .semibold))
                        HStack(spacing: 12) {
                            ForEach(CommitStyle.allCases) { style in
                                let active = viewModel.settings.commitStyle == style
                                Button {
                                    viewModel.settings.commitStyle = style
                                    viewModel.persistSettings()
                                } label: {
                                    VStack(alignment: .leading, spacing: 4) {
                                        HStack {
                                            Image(systemName: active ? "checkmark.circle.fill" : "circle")
                                                .foregroundStyle(active ? QingYuTheme.accent : QingYuTheme.inkTertiary)
                                            Text(style.title)
                                                .font(.qingYu(.body, weight: .semibold))
                                                .foregroundStyle(QingYuTheme.ink)
                                        }
                                        Text(style.summary)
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

                        Toggle(uiText("自动上屏粘贴后恢复原剪贴板内容"), isOn: Binding(
                            get: { viewModel.settings.restoreClipboard },
                            set: { viewModel.settings.restoreClipboard = $0; viewModel.persistSettings() }
                        ))
                        .font(.qingYu(.action))
                        .padding(.top, 4)
                    }
                }
            }
            .padding(24)
        }
    }

    private func ruleToggle(_ title: String, desc: String, binding: Binding<Bool>) -> some View {
        HStack(alignment: .top, spacing: 10) {
            VStack(alignment: .leading, spacing: 2) {
                Text(title).font(.qingYu(.body, weight: .medium)).foregroundStyle(QingYuTheme.ink)
                Text(desc).font(.qingYu(.note)).foregroundStyle(QingYuTheme.inkTertiary)
            }
            Spacer()
            Toggle("", isOn: binding).labelsHidden().toggleStyle(.switch).controlSize(.regular)
        }
    }
}
