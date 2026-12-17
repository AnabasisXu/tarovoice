import SwiftUI
import QingYuCore

struct HistoryView: View {
    @ObservedObject var viewModel: AppViewModel
    @State private var query = ""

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
                    Text("历史记录")
                        .font(.system(size: 22, weight: .bold))
                        .foregroundStyle(QingYuTheme.ink)
                    Text("仅保存在本机独立目录中，方便回查、复制，以及为续写联想提供个人习惯参考。")
                        .font(.system(size: 13))
                        .foregroundStyle(QingYuTheme.inkSecondary)
                }
                Spacer()
                if !viewModel.history.isEmpty {
                    Button {
                        viewModel.clearHistory()
                    } label: {
                        Label("清空历史", systemImage: "trash")
                            .font(.system(size: 12, weight: .medium))
                            .foregroundStyle(QingYuTheme.danger)
                            .padding(.horizontal, 11)
                            .padding(.vertical, 6)
                            .background(RoundedRectangle(cornerRadius: 8).fill(QingYuTheme.dangerSoft))
                    }
                    .buttonStyle(.plain)
                }
            }

            HStack(spacing: 8) {
                Image(systemName: "magnifyingglass").foregroundStyle(QingYuTheme.inkTertiary)
                TextField("搜索历史转写内容或目标应用…", text: $query)
                    .textFieldStyle(.plain)
                    .font(.system(size: 13))
            }
            .padding(.horizontal, 12)
            .padding(.vertical, 8)
            .background(RoundedRectangle(cornerRadius: 9).fill(QingYuTheme.surface))
            .overlay(RoundedRectangle(cornerRadius: 9).strokeBorder(QingYuTheme.border, lineWidth: 1))

            if filtered.isEmpty {
                SectionCard {
                    VStack(spacing: 10) {
                        TaroBirdSilhouette(size: 44)
                        Text(viewModel.history.isEmpty ? "还没有上屏记录" : "没有匹配的历史记录")
                            .font(.system(size: 14, weight: .medium))
                            .foregroundStyle(QingYuTheme.inkSecondary)
                        Text("在「试写与浮窗」中确认一次候选上屏后，这里会保留原文与润色结果对比。")
                            .font(.system(size: 12))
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
                                            .font(.system(size: 11))
                                            .foregroundStyle(QingYuTheme.inkTertiary)
                                        if rec.asrLatencyMs > 0 {
                                            Text("· \(rec.asrLatencyMs) ms")
                                                .font(.system(size: 11))
                                                .monospacedDigit()
                                                .foregroundStyle(QingYuTheme.inkTertiary)
                                        }
                                        Spacer()
                                        Text(Self.formatter.string(from: rec.timestamp))
                                            .font(.system(size: 11))
                                            .monospacedDigit()
                                            .foregroundStyle(QingYuTheme.inkTertiary)
                                        Button("复制") { viewModel.copyText(rec.finalText) }
                                            .font(.system(size: 11.5, weight: .medium))
                                            .foregroundStyle(QingYuTheme.accent)
                                            .buttonStyle(.plain)
                                    }

                                    Text(rec.finalText)
                                        .font(.system(size: 13.5, weight: .medium))
                                        .foregroundStyle(QingYuTheme.ink)
                                        .lineSpacing(4)

                                    if rec.rawText != rec.finalText {
                                        Text("原文：\(rec.rawText)")
                                            .font(.system(size: 11.5))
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
