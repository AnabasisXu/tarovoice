import SwiftUI
import QingYuCore

struct AssociationsView: View {
    @ObservedObject var viewModel: AppViewModel
    @State private var previewInput = "明天下午三点半开产品评审会。"
    @State private var isAdding = false
    @State private var newTrigger = ""
    @State private var newSuggestion = ""
    @State private var newCategory = ""

    private var previewResults: [AssociationItem] {
        ChineseFormatter.predictAssociations(
            for: previewInput,
            rules: viewModel.associations,
            entries: viewModel.entries,
            history: viewModel.history,
            limit: viewModel.settings.maxAssociations
        )
    }

    var body: some View {
        VStack(spacing: 0) {
            PageTitleBar(uiText("联想与短语")) {
                Button {
                    isAdding.toggle()
                } label: {
                    Label(uiText("添加联想规则"), systemImage: "plus")
                        .font(.qingYu(.action, weight: .semibold))
                        .foregroundStyle(QingYuTheme.accentButtonFg)
                        .padding(.horizontal, 13)
                        .padding(.vertical, 7)
                        .background(RoundedRectangle(cornerRadius: 8, style: .continuous).fill(QingYuTheme.accentButtonBg))
                }
                .buttonStyle(.plain)
            }
            ScrollView {
                VStack(alignment: .leading, spacing: 18) {
                    VStack(alignment: .leading, spacing: 4) {
                        PageSubtitle(uiText("结合中文续写规则、词库前缀/拼音补全与个人历史习惯，在候选条下方提供一键续写。"))
                        Text(uiText("AI 润色后的文字同样适用。联想和纠错建议只在确认浮窗里出现，直接上屏时不显示。"))
                            .font(.qingYu(.note))
                            .foregroundStyle(QingYuTheme.inkTertiary)
                            .fixedSize(horizontal: false, vertical: true)
                    }

                    // Toggles + live preview side by side
                    HStack(alignment: .top, spacing: 14) {
                        SectionCard {
                            VStack(alignment: .leading, spacing: 12) {
                                Text(uiText("联想行为设置"))
                                    .font(.qingYu(.section, weight: .semibold))
                                settingToggle(uiText("启用中文联想与续写"), isOn: Binding(
                                    get: { viewModel.settings.enableAssociations },
                                    set: { viewModel.settings.enableAssociations = $0; viewModel.persistSettings() }
                                ))
                                settingToggle(uiText("启用拼音同音纠错建议"), isOn: Binding(
                                    get: { viewModel.settings.enableHomophoneHints },
                                    set: { viewModel.settings.enableHomophoneHints = $0; viewModel.persistSettings() }
                                ))
                                settingToggle(uiText("启用模糊音匹配（z/zh、in/ing、n/l）"), isOn: Binding(
                                    get: { viewModel.settings.enableFuzzyPinyin },
                                    set: { viewModel.settings.enableFuzzyPinyin = $0; viewModel.persistSettings() }
                                ))
                                settingToggle(uiText("点击同音建议时自动记入词库"), isOn: Binding(
                                    get: { viewModel.settings.autoLearnCorrections },
                                    set: { viewModel.settings.autoLearnCorrections = $0; viewModel.persistSettings() }
                                ))
                                HStack {
                                    Text(uiText("单次最多显示联想条数"))
                                        .font(.qingYu(.action))
                                        .foregroundStyle(QingYuTheme.ink)
                                    Spacer()
                                    Stepper(uiText("\(viewModel.settings.maxAssociations) 条"), value: Binding(
                                        get: { viewModel.settings.maxAssociations },
                                        set: { viewModel.settings.maxAssociations = $0; viewModel.persistSettings() }
                                    ), in: 2...8)
                                    .font(.qingYu(.action))
                                }
                            }
                        }
                        .frame(width: 356)

                        SectionCard {
                            VStack(alignment: .leading, spacing: 10) {
                                Text(uiText("实时联想预览"))
                                    .font(.qingYu(.section, weight: .semibold))
                                TextField(uiText("输入任意中文或拼音前缀（如 收到 / 需求文 / qwe）…"), text: $previewInput)
                                    .textFieldStyle(.roundedBorder)
                                if previewResults.isEmpty {
                                    Text(uiText("暂无命中联想，可以试试输入「收到」「原型」「已更新」或「产品评」。"))
                                        .font(.qingYu(.action))
                                        .foregroundStyle(QingYuTheme.inkTertiary)
                                        .padding(.vertical, 12)
                                } else {
                                    FlowLayout(spacing: 6, lineSpacing: 6) {
                                        ForEach(previewResults) { item in
                                            HStack(spacing: 4) {
                                                Text(item.displayText)
                                                    .font(.qingYu(.action))
                                                    .foregroundStyle(QingYuTheme.ink)
                                                Text("· \(item.source.label)")
                                                    .font(.qingYu(.caption))
                                                    .foregroundStyle(QingYuTheme.indigo)
                                            }
                                            .padding(.horizontal, 10)
                                            .padding(.vertical, 5)
                                            .background(RoundedRectangle(cornerRadius: 8).fill(QingYuTheme.indigoSoft.opacity(0.8)))
                                        }
                                    }
                                    .padding(.top, 4)
                                }
                                Spacer(minLength: 0)
                                Text(uiText("优先级：拼音/前缀补全 > 句尾高权重规则 > 历史续写习惯。"))
                                    .font(.qingYu(.caption))
                                    .foregroundStyle(QingYuTheme.inkTertiary)
                            }
                        }
                        .frame(maxWidth: .infinity)
                    }

                    if isAdding {
                        SectionCard {
                            VStack(alignment: .leading, spacing: 10) {
                                Text(uiText("新增联想规则"))
                                    .font(.qingYu(.body, weight: .semibold))
                                HStack(spacing: 10) {
                                    TextField(uiText("触发词（如：周报）"), text: $newTrigger)
                                        .textFieldStyle(.roundedBorder)
                                        .frame(width: 170)
                                    TextField(uiText("续写建议（如：我周五下班前同步。）"), text: $newSuggestion)
                                        .textFieldStyle(.roundedBorder)
                                    TextField(uiText("分组"), text: $newCategory, prompt: Text(uiText("常用续写")))
                                        .textFieldStyle(.roundedBorder)
                                        .frame(width: 110)
                                    Button(uiText("添加")) {
                                        let rule = AssociationRule(
                                            trigger: newTrigger,
                                            suggestion: newSuggestion,
                                            category: newCategory.isEmpty ? uiText("常用续写") : newCategory,
                                            weight: 18,
                                            source: .custom
                                        )
                                        viewModel.saveAssociation(rule)
                                        newTrigger = ""
                                        newSuggestion = ""
                                        isAdding = false
                                    }
                                    .buttonStyle(.borderedProminent)
                                    .disabled(newTrigger.trimmingCharacters(in: .whitespaces).isEmpty || newSuggestion.trimmingCharacters(in: .whitespaces).isEmpty)
                                }
                            }
                        }
                    }

                    SectionCard(padding: 0) {
                        VStack(spacing: 0) {
                            HStack {
                                Text(uiText("触发词")).frame(width: 130, alignment: .leading)
                                Text(uiText("联想续写内容")).frame(maxWidth: .infinity, alignment: .leading)
                                Text(uiText("分组")).frame(width: 90, alignment: .leading)
                                Text(uiText("来源")).frame(width: 84, alignment: .leading)
                                Text(uiText("权重")).frame(width: 50, alignment: .trailing)
                                Text(uiText("操作")).frame(width: 90, alignment: .trailing)
                            }
                            .font(.qingYu(.note, weight: .semibold))
                            .foregroundStyle(QingYuTheme.inkTertiary)
                            .padding(.horizontal, 16)
                            .padding(.vertical, 10)
                            .background(QingYuTheme.surfaceSubtle.opacity(0.75))

                            Divider().overlay(QingYuTheme.border)

                            ForEach(viewModel.associations.sorted { $0.weight > $1.weight }) { rule in
                                HStack {
                                    Text(rule.trigger)
                                        .font(.qingYu(.body, weight: .semibold))
                                        .foregroundStyle(QingYuTheme.accent)
                                        .frame(width: 130, alignment: .leading)
                                    Text(rule.suggestion)
                                        .font(.qingYu(.body))
                                        .foregroundStyle(rule.enabled ? QingYuTheme.ink : QingYuTheme.inkTertiary)
                                        .frame(maxWidth: .infinity, alignment: .leading)
                                    PillTag(text: rule.source == .builtin ? uiText(InterfaceMessage(stringLiteral: rule.category)) : rule.category)
                                        .frame(width: 90, alignment: .leading)
                                    PillTag(text: rule.source.label, foreground: QingYuTheme.indigo, background: QingYuTheme.indigoSoft)
                                        .frame(width: 84, alignment: .leading)
                                    Text("\(rule.weight)")
                                        .font(.qingYu(.action, design: .rounded))
                                        .monospacedDigit()
                                        .foregroundStyle(QingYuTheme.inkSecondary)
                                        .frame(width: 50, alignment: .trailing)
                                    HStack(spacing: 8) {
                                        Toggle("", isOn: Binding(
                                            get: { rule.enabled },
                                            set: { _ in viewModel.toggleAssociationEnabled(id: rule.id) }
                                        ))
                                        .labelsHidden()
                                        .toggleStyle(.switch)
                                        .controlSize(.mini)
                                        .accessibilityLabel(uiText("启用「\(rule.trigger)」"))

                                        Button {
                                            viewModel.deleteAssociation(id: rule.id)
                                        } label: {
                                            Image(systemName: "trash")
                                                .font(.qingYu(.caption))
                                                .foregroundStyle(QingYuTheme.inkTertiary)
                                                .frame(width: 22, height: 22)
                                                .contentShape(Rectangle())
                                        }
                                        .buttonStyle(.plain)
                                        .help(uiText("删除"))
                                        .accessibilityLabel(uiText("删除「\(rule.trigger)」"))
                                    }
                                    .frame(width: 90, alignment: .trailing)
                                }
                                .padding(.horizontal, 16)
                                .padding(.vertical, 9)
                                .opacity(rule.enabled ? 1 : 0.6)
                                Divider().overlay(QingYuTheme.border.opacity(0.6))
                            }
                        }
                    }
                }
                .pageMargins()
            }
        }
    }

    private func settingToggle(_ title: String, isOn: Binding<Bool>) -> some View {
        HStack(spacing: 12) {
            Text(title)
                .font(.qingYu(.action))
                .fixedSize(horizontal: false, vertical: true)
                .accessibilityHidden(true)
            Spacer(minLength: 0)
            Toggle(title, isOn: isOn)
                .labelsHidden()
                .toggleStyle(.switch)
                .controlSize(.small)
        }
    }
}
