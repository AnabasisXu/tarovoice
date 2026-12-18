import SwiftUI
import QingYuCore

enum LocalSetup {
    static let modelURL = URL(string: "https://huggingface.co/Qwen/Qwen3-ASR-0.6B/tree/main")!
    static let guideURL = URL(string: "https://github.com/cloveric/tarobird-voice/blob/main/docs/LOCAL_ASR.md")!
    static let prompt = "请按 \(guideURL.absoluteString) 配好清语本机千问并测试。"
}

struct LocalSetupView: View {
    @ObservedObject var viewModel: AppViewModel
    var compact = false
    @State private var copied: Bool?

    var body: some View {
        let ready = viewModel.engineHealth.isHealthy && viewModel.engineHealth.location == .local
        VStack(spacing: compact ? 12 : 18) {
            VStack(spacing: 7) {
                Text(ready ? "本机千问已就绪" : "设置本机千问")
                    .font(.qingYu(compact ? .editor : .title, weight: .bold))
                Text(ready ? viewModel.engineHealth.detail : "Qwen3-ASR-0.6B · 语音在这台 Mac 上识别")
                    .font(.qingYu(.action)).foregroundStyle(QingYuTheme.inkSecondary)
            }
            if ready {
                Label("已连接本机服务，无需重复安装", systemImage: "checkmark.circle.fill")
                    .font(.qingYu(.body, weight: .medium)).foregroundStyle(QingYuTheme.success)
                    .padding(.vertical, 8)
            } else {
                Text("把提示词发给 AI 助手代装，或下载模型后按指南启动本机服务。")
                    .font(.qingYu(.body)).foregroundStyle(QingYuTheme.inkSecondary)
                    .lineSpacing(4).multilineTextAlignment(.center)
                    .fixedSize(horizontal: false, vertical: true)
                HStack(spacing: 12) {
                    Button {
                        copied = viewModel.copyText(LocalSetup.prompt)
                    } label: {
                        Label(copied == true ? "已复制提示词" : "复制安装提示词",
                              systemImage: copied == true ? "checkmark" : "doc.on.doc")
                            .frame(maxWidth: .infinity, minHeight: 46)
                            .foregroundStyle(QingYuTheme.accentButtonFg)
                            .background(QingYuTheme.accentButtonBg, in: RoundedRectangle(cornerRadius: 13))
                            .contentShape(Rectangle())
                    }
                    .help(LocalSetup.prompt)
                    Link(destination: LocalSetup.modelURL) {
                        Label("模型下载页", systemImage: "arrow.up.right")
                            .frame(maxWidth: .infinity, minHeight: 46)
                            .foregroundStyle(QingYuTheme.accent)
                            .background(QingYuTheme.accentSoft, in: RoundedRectangle(cornerRadius: 13))
                            .contentShape(Rectangle())
                    }
                    .help(LocalSetup.modelURL.absoluteString)
                }
                .buttonStyle(.plain).font(.qingYu(.action, weight: .semibold))
                if copied == false {
                    Text(LocalSetup.prompt).textSelection(.enabled).font(.qingYu(.note))
                }
            }
            HStack(spacing: 24) {
                Link("安装指南", destination: LocalSetup.guideURL)
                Button {
                    Task { await viewModel.refreshEngineHealth() }
                } label: {
                    Label(viewModel.isCheckingHealth ? "正在检测…" : "重新检测", systemImage: "arrow.clockwise")
                        .frame(minHeight: 30).contentShape(Rectangle())
                }
            }
            .font(.qingYu(.action, weight: .medium)).buttonStyle(.plain)
            .foregroundStyle(QingYuTheme.accent)
        }
        .foregroundStyle(QingYuTheme.ink)
    }
}

/// A local illustration that follows the current palette without remote assets.
struct VoiceIllustration: View {
    let symbol: String

    var body: some View {
        let flame = QingYuTheme.birdFlame
        let accent = QingYuTheme.accent
        return ZStack {
            Canvas { context, size in
                let middle = CGPoint(x: size.width / 2, y: size.height / 2)
                for direction: CGFloat in [-1, 1] {
                    for i in 0..<19 {
                        let t = CGFloat(i) / 18
                        let x = middle.x + direction * (60 + t * (middle.x - 72))
                        let envelope: CGFloat = 0.65 + 0.34 * cos(t * 11)
                        let oscillation: CGFloat = 0.64 + 0.36 * sin(t * 35)
                        let magnitude = (1 - t) * envelope * oscillation
                        let h = max(4, magnitude * 64)
                        let rect = CGRect(x: x - 2, y: middle.y - h / 2, width: 4, height: h)
                        context.fill(Path(roundedRect: rect, cornerRadius: 2),
                                     with: .color((i < 10 ? flame : accent).opacity(0.92 - 0.68 * Double(t))))
                    }
                }
            }
            Circle().fill(flame.opacity(0.055)).frame(width: 116, height: 116)
            Circle().stroke(flame.opacity(0.15)).frame(width: 96, height: 96)
            Image(systemName: symbol)
                .font(.system(size: 32, weight: .medium))
                .foregroundStyle(flame).frame(width: 76, height: 76)
                .background(LinearGradient(colors: [flame.opacity(0.17), flame.opacity(0.06)],
                                           startPoint: .top, endPoint: .bottom), in: Circle())
        }
        .frame(height: 118)
        .accessibilityHidden(true)
    }
}
