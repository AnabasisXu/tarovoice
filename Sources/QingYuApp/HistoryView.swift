import SwiftUI
import QingYuCore

struct HistoryView: View {
    @ObservedObject var viewModel: AppViewModel
    @State private var query = ""
    @State private var confirmsClear = false

    private var filtered: [HistoryRecord] {
        let q = query.trimmingCharacters(in: .whitespacesAndNewlines).lowercased()
        guard !q.isEmpty else { return viewModel.history }
        return viewModel.history.filter {
            $0.finalText.lowercased().contains(q)
                || $0.rawText.lowercased().contains(q)
                || $0.activeAppName.lowercased().contains(q)
        }
    }

    private static let formatter: DateFormatter = {
        let f = DateFormatter()
        f.dateFormat = "MM-dd HH:mm:ss"
        return f
    }()

    var body: some View {
        VStack(alignment: .leading, spacing: 16) {
            HStack {
                VStack(alignment: .leading, spacing: 4) {
                    Text(uiText("历史记录"))
                        .font(.qingYu(.title, weight: .bold))
                        .foregroundStyle(QingYuTheme.ink)
                    Text(uiText("仅保存在本机独立目录中，方便回查、复制，以及为续写联想提供个人习惯参考。"))
                        .font(.qingYu(.body))
                        .foregroundStyle(QingYuTheme.inkSecondary)
                }
                Spacer()
                if !viewModel.history.isEmpty {
                    Button {
                        confirmsClear = true
                    } label: {
                        Label(uiText("清空历史"), systemImage: "trash")
                            .font(.qingYu(.action, weight: .medium))
                            .foregroundStyle(QingYuTheme.danger)
                            .padding(.horizontal, 11)
                            .padding(.vertical, 6)
                            .background(RoundedRectangle(cornerRadius: 8).fill(QingYuTheme.dangerSoft))
                    }
                    .buttonStyle(.plain)
                    .alert(uiText("清空全部 \(viewModel.history.count) 条历史记录？"), isPresented: $confirmsClear) {
                        Button(uiText("清空历史"), role: .destructive) { viewModel.clearHistory() }
                        Button(uiText("取消"), role: .cancel) {}
                    } message: {
                        Text(uiText("清空后无法恢复。"))
                    }
                }
            }

            HStack(spacing: 8) {
                Image(systemName: "magnifyingglass").foregroundStyle(QingYuTheme.inkTertiary)
                TextField(uiText("搜索历史转写内容或目标应用…"), text: $query)
                    .textFieldStyle(.plain)
                    .font(.qingYu(.body))
            }
            .padding(.horizontal, 12)
            .padding(.vertical, 8)
            .background(RoundedRectangle(cornerRadius: 9).fill(QingYuTheme.surface))
            .overlay(RoundedRectangle(cornerRadius: 9).strokeBorder(QingYuTheme.border, lineWidth: 1))

            if filtered.isEmpty {
                SectionCard {
                    VStack(spacing: 10) {
                        TaroBirdSilhouette(size: 44)
                        Text(viewModel.history.isEmpty ? uiText("还没有上屏记录") : uiText("没有匹配的历史记录"))
                            .font(.qingYu(.section, weight: .medium))
                            .foregroundStyle(QingYuTheme.inkSecondary)
                        Text(uiText("在「试写与浮窗」中确认一次候选上屏后，这里会保留原文与润色结果对比。"))
                            .font(.qingYu(.action))
                            .foregroundStyle(QingYuTheme.inkTertiary)
                    }
                    .frame(maxWidth: .infinity)
                    .padding(48)
                }
                Spacer()
            } else {
                ScrollView {
                    LazyVStack(spacing: 10) {
                        ForEach(filtered) { rec in
                            SectionCard(padding: 14) {
                                VStack(alignment: .leading, spacing: 8) {
                                    HStack(spacing: 8) {
                                        PillTag(text: rec.activeAppName, foreground: QingYuTheme.accent, background: QingYuTheme.accentSoft, icon: rec.scene.symbolName)
                                        PillTag(text: rec.selectedStyle.title)
                                        Text(rec.asrEngineLabel)
                                            .font(.qingYu(.caption))
                                            .foregroundStyle(QingYuTheme.inkTertiary)
                                        if rec.asrLatencyMs > 0 {
                                            Text("· \(rec.asrLatencyMs) ms")
                                                .font(.qingYu(.caption))
                                                .monospacedDigit()
                                                .foregroundStyle(QingYuTheme.inkTertiary)
                                        }
                                        Spacer()
                                        Text(Self.formatter.string(from: rec.timestamp))
                                            .font(.qingYu(.caption))
                                            .monospacedDigit()
                                            .foregroundStyle(QingYuTheme.inkTertiary)
                                        Button(uiText("复制")) { viewModel.copyText(rec.finalText) }
                                            .font(.qingYu(.note, weight: .medium))
                                            .foregroundStyle(QingYuTheme.accent)
                                            .buttonStyle(.plain)
                                    }

                                    Text(rec.finalText)
                                        .font(.qingYu(.body, weight: .medium))
                                        .foregroundStyle(QingYuTheme.ink)
                                        .lineSpacing(4)

                                    if rec.rawText != rec.finalText {
                                        Text(uiText("原文：\(rec.rawText)"))
                                            .font(.qingYu(.note))
                                            .foregroundStyle(QingYuTheme.inkTertiary)
                                            .lineSpacing(3)
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
        .padding(24)
    }
}
