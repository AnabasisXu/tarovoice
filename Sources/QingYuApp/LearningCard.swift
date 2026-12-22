import SwiftUI
import QingYuCore

/// Automatic learning on the lexicon page: two switches, what was learned lately, and what only the owner can decide.
struct LearningCard: View {
    @ObservedObject var viewModel: AppViewModel

    private var recent: [LearnedCorrection] {
        Array(viewModel.store.learned.filter { $0.state == .learned }.prefix(6))
    }

    var body: some View {
        SectionCard(padding: 0) {
            VStack(alignment: .leading, spacing: 0) {
                HStack(alignment: .top, spacing: 0) {
                    option(uiText("我改过的词自动记住"),
                           uiText("上屏后留意约一分钟，只在本机处理。密码框和隐私应用不读。"),
                           isOn: \.learnFromEdits)
                    Rectangle().fill(QingYuTheme.border).frame(width: 1).padding(.vertical, 12)
                    option(uiText("读音很像的词直接改对"),
                           uiText("对照词库里的词。常见的词不动，每处都能撤销。"),
                           isOn: \.fixSoundAlikes)
                }
                .fixedSize(horizontal: false, vertical: true)
                if !recent.isEmpty {
                    SettingRowDivider()
                    HStack(alignment: .firstTextBaseline, spacing: 10) {
                        Text(uiText("最近记住"))
                            .font(.qingYu(.caption, weight: .medium))
                            .foregroundStyle(QingYuTheme.inkTertiary)
                            .fixedSize()
                        FlowLayout(spacing: 6, lineSpacing: 6) {
                            ForEach(recent) { learnedChip($0) }
                        }
                    }
                    .padding(.horizontal, 16)
                    .padding(.vertical, 9)
                }
                ForEach(viewModel.doubts.prefix(3)) { doubt in
                    SettingRowDivider()
                    doubtRow(doubt)
                }
            }
        }
    }

    private func option(_ title: String, _ note: String, isOn key: WritableKeyPath<AppSettings, Bool>) -> some View {
        SettingSwitch(title, note, isOn: Binding(
            get: { viewModel.settings[keyPath: key] },
            set: { viewModel.settings[keyPath: key] = $0; viewModel.persistSettings() }
        ))
        .frame(maxWidth: .infinity)
    }

    private func pair(_ from: String, _ to: String) -> some View {
        HStack(spacing: 5) {
            Text(verbatim: from).foregroundStyle(QingYuTheme.inkSecondary)
            Image(systemName: "arrow.right").font(.qingYu(.caption)).foregroundStyle(QingYuTheme.inkTertiary)
            Text(verbatim: to).fontWeight(.semibold).foregroundStyle(QingYuTheme.ink)
        }
        .font(.qingYu(.action))
        .lineLimit(1)
    }

    private func learnedChip(_ item: LearnedCorrection) -> some View {
        HStack(spacing: 2) {
            pair(item.from, item.to)
            Button { viewModel.undoLearned(item) } label: {
                Image(systemName: "xmark")
                    .font(.system(size: 9, weight: .semibold))
                    .foregroundStyle(QingYuTheme.inkTertiary)
                    .frame(width: 22, height: 22)
                    .contentShape(Rectangle())
            }
            .buttonStyle(.plain)
            .help(uiText("撤销，以后也不再学"))
            .accessibilityLabel(uiText("撤销「\(item.from) → \(item.to)」"))
        }
        .padding(.leading, 10)
        .padding(.trailing, 2)
        .background(Capsule().fill(QingYuTheme.accentSoft))
    }

    private func doubtRow(_ doubt: LexiconDoubt) -> some View {
        HStack(spacing: 10) {
            Image(systemName: "questionmark.circle").foregroundStyle(QingYuTheme.warning)
            switch doubt.kind {
            case .misheard(let from, let to):
                Text(uiText("是不是听错了？")).font(.qingYu(.action)).foregroundStyle(QingYuTheme.inkSecondary)
                pair(from, to)
                if doubt.count > 1 {
                    Text(uiText("出现 \(doubt.count) 次")).font(.qingYu(.caption)).foregroundStyle(QingYuTheme.inkTertiary)
                }
                Spacer(minLength: 8)
                action(uiText("是，以后都改"), strong: true) { viewModel.resolve(doubt, accept: true) }
                action(uiText("不用改")) { viewModel.resolve(doubt, accept: false) }
            case .oddRule(let from, let to):
                Text(uiText("这条规则像是学错了")).font(.qingYu(.action)).foregroundStyle(QingYuTheme.inkSecondary)
                pair(from, to)
                Spacer(minLength: 8)
                action(uiText("删掉"), strong: true) { viewModel.resolve(doubt, accept: true) }
                action(uiText("保留")) { viewModel.resolve(doubt, accept: false) }
            }
        }
        .padding(.horizontal, 16)
        .padding(.vertical, 8)
    }

    private func action(_ title: String, strong: Bool = false, _ run: @escaping () -> Void) -> some View {
        Button(action: run) {
            Text(title)
                .font(.qingYu(.action, weight: strong ? .semibold : .medium))
                .foregroundStyle(strong ? QingYuTheme.accent : QingYuTheme.inkSecondary)
                .padding(.horizontal, 10)
                .padding(.vertical, 4)
                .background(Capsule().fill(strong ? QingYuTheme.accentSoft : .clear))
                .contentShape(Capsule())
        }
        .buttonStyle(.plain)
        .fixedSize()
    }
}
