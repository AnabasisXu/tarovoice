import SwiftUI
import QingYuCore

enum InterfaceLanguage: String, CaseIterable, Identifiable {
    case system, chinese = "zh-Hans", english = "en", japanese = "ja"
    var id: String { rawValue }
    var locale: Locale { Locale(identifier: resolved().rawValue) }
    static let preference = "interfaceLanguage"
    @MainActor private(set) static var active: Self = .chinese

    var name: String {
        switch self {
        case .system: return uiText("跟随系统")
        case .chinese: return "简体中文"
        case .english: return "English"
        case .japanese: return "日本語"
        }
    }

    func resolved(preferences: [String] = Locale.preferredLanguages) -> Self {
        guard self == .system else { return self }
        for language in preferences {
            switch Locale(identifier: language).language.languageCode?.identifier {
            case "zh": return .chinese
            case "en": return .english
            case "ja": return .japanese
            default: continue
            }
        }
        return .chinese
    }

    static func saved(in defaults: UserDefaults = .standard) -> Self {
        Self(rawValue: defaults.string(forKey: preference) ?? "") ?? .system
    }

    var table: [String: String] {
        let locale = resolved()
        guard locale != .chinese,
              let file = Bundle.module.url(forResource: "Localizable", withExtension: "strings",
                                           subdirectory: nil, localization: locale.rawValue),
              let data = try? Data(contentsOf: file),
              let strings = try? PropertyListSerialization.propertyList(from: data, format: nil) as? [String: String]
        else { return [:] }
        return strings
    }

    @MainActor func activate() {
        Self.active = self
        InterfaceLocalization.shared.install(table)
    }
}

struct InterfaceLanguageMenu: View {
    @ObservedObject var viewModel: AppViewModel
    var compact = false

    var body: some View {
        Menu {
            Picker(uiText("界面语言"), selection: Binding(
                get: { viewModel.interfaceLanguage },
                set: { viewModel.selectLanguage($0) }
            )) {
                ForEach(InterfaceLanguage.allCases) { option in
                    Text(option.name).tag(option)
                }
            }
            .pickerStyle(.inline)
        } label: {
            HStack(spacing: 6) {
                Image(systemName: "globe")
                if !compact {
                    Text(viewModel.interfaceLanguage.resolved().name)
                    Image(systemName: "chevron.down").font(.caption)
                }
            }
            .font(.qingYu(.action, weight: .medium))
            .frame(minWidth: 30, minHeight: 32)
            .contentShape(Rectangle())
        }
        .menuStyle(.button)
        .buttonStyle(.plain)
        .menuIndicator(.hidden)
        .fixedSize()
        .foregroundStyle(QingYuTheme.inkSecondary)
        .accessibilityLabel(uiText("选择界面语言"))
        .accessibilityValue(viewModel.interfaceLanguage.name)
        .help(uiText("切换界面语言不会改变语音识别语言。"))
    }
}
