import SwiftUI
import QingYuCore

struct ModesView: View {
    @ObservedObject var viewModel: AppViewModel
    private let sampleRaw = "嗯，那个，我们先把Mac上的原型跑通,不对,是先测一下延迟!第一，响应够快。第二，支持中文排版。"

    private enum RepairMode: CaseIterable {
        case off, suggest, auto
        var title: String {
            switch self {
            case .off: return uiText("关")
            case .suggest: return uiText("只提示")
            case .auto: return uiText("自动改")
            }
        }
    }

    private var scene: SceneMode { viewModel.settings.defaultScene }

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 12) {
                Text(uiText("场景与排版"))
                    .font(.qingYu(.title, weight: .bold))
                    .foregroundStyle(QingYuTheme.ink)

                group(uiText("场景"), note: uiText("本机整理和 AI 润色都会参考"))
                sceneCard

                group(uiText("排版"), note: uiText("本机整理和 AI 润色都生效"))
                typographyCard

                group(uiText("口语整理"), note: uiText("只管本机整理，交给 AI 润色的句子由 AI 处理"))
                spokenCard
            }
            .padding(24)
        }
    }

    private var sceneCard: some View {
        SectionCard(padding: 0) {
            VStack(spacing: 0) {
                SettingRow(uiText("使用场景"), sceneNote) {
                    SegmentedPicker(SceneMode.allCases, selection: scene, minWidth: 62, title: { $0.shortTitle }) {
                        viewModel.settings.defaultScene = $0
                        viewModel.persistSettings()
                    }
                }
                preview
                    .padding(.horizontal, 16)
                    .padding(.bottom, 16)
            }
        }
    }

    private var sceneNote: String {
        switch scene {
        case .auto: return uiText("按当前应用自动选，比如微信用聊天，VS Code 用代码")
        case .coding: return uiText("保留英文术语和代码格式，不自动触发 AI 润色")
        default: return scene.subtitle
        }
    }

    /// Runs the real offline formatter, so every switch below shows its effect here.
    private var preview: some View {
        let output = ChineseFormatter.format(
            rawText: sampleRaw,
            scene: scene == .auto ? .general : scene,
            settings: viewModel.settings,
            entries: viewModel.entries
        )
        let pendingRepair = output.edits.contains { $0.kind == .selfCorrection && !$0.applied }
        return Grid(alignment: .leadingFirstTextBaseline, horizontalSpacing: 12, verticalSpacing: 10) {
            SampleLine(uiText("原话"), sampleRaw, strong: false)
            SampleLine(uiText("本机整理"), output.primaryText, strong: true)
            if pendingRepair {
                SampleLine(uiText("提示"), uiText("检测到一处改口，可在浮窗的「建议」里确认"), strong: false)
            }
        }
        .padding(13)
        .frame(maxWidth: .infinity, alignment: .leading)
        .background(RoundedRectangle(cornerRadius: 10, style: .continuous).fill(QingYuTheme.surfaceSubtle))
    }

    private var typographyCard: some View {
        let style = viewModel.settings.punctuationStyle
        return SectionCard(padding: 0) {
            VStack(spacing: 0) {
                SettingRow(uiText("标点风格"), style.summary) {
                    SegmentedPicker(PunctuationStyle.allCases, selection: style, minWidth: 76, title: { $0.title }) {
                        viewModel.settings.punctuationStyle = $0
                        viewModel.persistSettings()
                    }
                }
                if style != .standard {
                    SettingRowDivider()
                    SettingSwitch(uiText("只在聊天时用这种标点"), uiText("文档、邮件和代码保持标准标点"),
                                  isOn: setting(\.punctuationChatOnly))
                }
                SettingRowDivider()
                SettingSwitch(uiText("中英文之间加空格"), uiText("在 Mac 上用 Swift 开发"), isOn: setting(\.autoSpaceCJK))
                SettingRowDivider()
                SettingSwitch(uiText("统一成中文标点"), uiText("中文旁边的 , ? ! 转成全角，网址和数字不变"),
                              isOn: setting(\.normalizePunctuation))
            }
        }
    }

    private var spokenCard: some View {
        SectionCard(padding: 0) {
            VStack(spacing: 0) {
                SettingSwitch(uiText("去掉口水词"), uiText("去掉「嗯、啊、那个」，保留「那个文件」这类正常用语"),
                              isOn: setting(\.removeFillers))
                SettingRowDivider()
                SettingRow(uiText("中途改口"), repairNote) {
                    SegmentedPicker(RepairMode.allCases, selection: repairMode, minWidth: 62, title: { $0.title }) { mode in
                        viewModel.settings.applySelfCorrection = mode != .off
                        viewModel.settings.autoApplyHighRiskEdits = mode == .auto
                        viewModel.persistSettings()
                    }
                }
                SettingRowDivider()
                SettingSwitch(uiText("自动分点"), uiText("说「第一、第二」或「首先、其次」时排成列表"),
                              isOn: setting(\.autoBulletedList))
            }
        }
    }

    private var repairMode: RepairMode {
        guard viewModel.settings.applySelfCorrection else { return .off }
        return viewModel.settings.autoApplyHighRiskEdits ? .auto : .suggest
    }

    private var repairNote: String {
        switch repairMode {
        case .suggest: return uiText("听到「不对，是……」时给出建议，由你确认")
        case .auto: return uiText("直接删掉改口前的话，词库里的高风险别名也会自动替换")
        case .off:
            // Settings saved by older versions can still combine these two.
            return viewModel.settings.autoApplyHighRiskEdits
                ? uiText("不检测改口，词库里的高风险别名仍会自动替换")
                : uiText("不检测「不对，是……」这类改口")
        }
    }

    private func setting(_ key: WritableKeyPath<AppSettings, Bool>) -> Binding<Bool> {
        Binding(
            get: { viewModel.settings[keyPath: key] },
            set: { viewModel.settings[keyPath: key] = $0; viewModel.persistSettings() }
        )
    }

    private func group(_ title: String, note: String) -> some View {
        HStack(alignment: .firstTextBaseline, spacing: 8) {
            Text(title)
                .font(.qingYu(.section, weight: .semibold))
                .foregroundStyle(QingYuTheme.ink)
            Text(note)
                .font(.qingYu(.caption))
                .foregroundStyle(QingYuTheme.inkTertiary)
        }
        .padding(.leading, 2)
        .padding(.top, 2)
    }
}
