import SwiftUI
import QingYuCore

/// The message is an example. The recording bar is the same view used on the desktop.
struct ReadmeBanner: View {
    static let size = CGSize(width: 1200, height: 448)
    private let ink = Color(red: 0.16, green: 0.12, blue: 0.10)
    private let orange = Color(red: 0.86, green: 0.27, blue: 0.04)

    private var copy: (line1: String, line2: String, app: String, first: String, last: String) {
        switch InterfaceLanguage.active.resolved() {
        case .english: return ("Your voice,", "at the cursor.", "Team chat", "Let’s meet tomorrow at 3:30.", "I’ll bring the API docs.")
        case .japanese: return ("話した言葉を、", "カーソルの先へ。", "チームチャット", "明日の打ち合わせは15時半から。", "API の資料を持っていきます。")
        default: return ("开口说话，", "字落光标处。", "团队聊天", "明天下午 3 点半开会。", "我会带上 API 文档。")
        }
    }

    var body: some View {
        HStack(spacing: 0) {
            VStack(alignment: .leading, spacing: 0) {
                HStack(spacing: 11) {
                    QingYuLogoMark(size: 54)
                    Text(uiText("清语输入法")).font(.system(size: 29, weight: .bold))
                    Text("TaroVoice").font(.system(size: 21, weight: .medium)).foregroundStyle(ink.opacity(0.55))
                }
                Spacer()
                VStack(alignment: .leading, spacing: 0) {
                    Text(copy.line1)
                    Text(copy.line2).foregroundStyle(orange)
                }
                .font(.system(size: 67, weight: .bold))
                .tracking(-1.8)
                .lineLimit(1).minimumScaleFactor(0.76)
                Spacer()
                HStack(spacing: 12) {
                    Image(systemName: "apple.logo")
                    Text("macOS")
                    Text("·").foregroundStyle(orange)
                    Grid(horizontalSpacing: 2, verticalSpacing: 2) {
                        ForEach(0..<2) { _ in
                            GridRow { Rectangle().frame(width: 8, height: 8); Rectangle().frame(width: 8, height: 8) }
                        }
                    }
                    Text("Windows")
                }
                .font(.system(size: 20, weight: .semibold))
                .foregroundStyle(ink.opacity(0.72))
            }
            .frame(width: 486, height: 326, alignment: .leading)

            VStack(spacing: 26) {
                VStack(alignment: .leading, spacing: 16) {
                    HStack(spacing: 10) {
                        Image(systemName: "bubble.left.and.bubble.right.fill").foregroundStyle(orange)
                        Text(copy.app)
                        Spacer()
                        Image(systemName: "ellipsis")
                    }
                    .font(.system(size: 18, weight: .semibold)).foregroundStyle(ink.opacity(0.65))
                    Divider()
                    VStack(alignment: .leading, spacing: 6) {
                        Text(copy.first)
                        HStack(spacing: 3) {
                            Text(copy.last)
                            Capsule().fill(orange).frame(width: 3, height: 30)
                        }
                    }
                    .font(.system(size: 26, weight: .medium))
                }
                .padding(.horizontal, 30).padding(.vertical, 25)
                .frame(width: 514, alignment: .leading)
                .background(.white.opacity(0.96), in: RoundedRectangle(cornerRadius: 25))
                .shadow(color: ink.opacity(0.15), radius: 28, y: 14)

                RecordingCapsuleView(appName: copy.app, scene: .chat, location: .local, elapsed: 2.8,
                    levels: [0.34, 0.56, 0.82, 0.64, 0.92, 0.88, 0.58, 0.42, 0.78, 0.9, 0.6, 0.36, 0.52, 0.22],
                    onStop: {}, onCancel: {})
                    .fixedSize()
            }
            .frame(width: 590)
        }
        .foregroundStyle(ink)
        .frame(width: Self.size.width, height: Self.size.height)
        .background {
            ZStack {
                LinearGradient(colors: [Color(red: 1, green: 0.985, blue: 0.955),
                                         Color(red: 1, green: 0.94, blue: 0.87),
                                         Color(red: 1, green: 0.74, blue: 0.56)],
                               startPoint: .leading, endPoint: .trailing)
                Canvas { context, size in
                    for i in 0..<52 {
                        let t = CGFloat(i) / 51
                        var wave = Path()
                        wave.move(to: CGPoint(x: 250, y: 456 + 55 * t))
                        wave.addCurve(to: CGPoint(x: 790, y: 108 + 270 * t),
                                      control1: CGPoint(x: 540, y: 398 + 52 * t),
                                      control2: CGPoint(x: 567, y: 60 + 350 * t))
                        wave.addCurve(to: CGPoint(x: size.width + 10, y: -75 + 300 * t),
                                      control1: CGPoint(x: 938, y: 140 + 250 * t),
                                      control2: CGPoint(x: 1102, y: 128 + 370 * t))
                        context.stroke(wave, with: .color(orange.opacity(0.32)), lineWidth: 1.2)
                    }
                }
            }
        }
        .clipped()
    }
}
