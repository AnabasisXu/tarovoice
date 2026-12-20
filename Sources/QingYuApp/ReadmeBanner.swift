import SwiftUI
import QingYuCore

/// Rendered by --render-previews using the same views as desktop dictation.
struct ReadmeBanner: View {
    let viewModel: AppViewModel
    static let size = CGSize(width: 1060, height: 450)

    var body: some View {
        HStack(spacing: 10) {
            VStack(alignment: .leading, spacing: 0) {
                HStack(spacing: 12) {
                    QingYuLogoMark(size: 56)
                    VStack(alignment: .leading, spacing: 0) {
                        Text(uiText("清语输入法")).font(.system(size: 25, weight: .bold))
                        Text("TaroVoice").font(.system(size: 15, weight: .medium))
                            .foregroundStyle(.secondary)
                    }
                }
                Spacer()
                VStack(alignment: .leading, spacing: 0) {
                    Text(uiText("开口说话。"))
                    Text(uiText("落笔成文。")).foregroundStyle(QingYuTheme.birdFlame)
                }
                .font(.system(size: 49, weight: .bold))
                .lineLimit(1).minimumScaleFactor(0.8)
                Spacer()
                HStack(spacing: 9) {
                    Image(systemName: "apple.logo")
                    Text("macOS 14+   ·   Apple silicon")
                }
                .font(.system(size: 16, weight: .medium))
                .foregroundStyle(.secondary)
            }
            .foregroundStyle(Color(red: 0.16, green: 0.12, blue: 0.10))
            .frame(width: 397, height: 268, alignment: .leading)

            VStack(spacing: 40) {
                FloatingLauncher(viewModel: viewModel)
                RecordingCapsuleView(appName: uiText("备忘录"), scene: .chat, location: .local, elapsed: 2.8,
                    levels: [0.34, 0.56, 0.82, 0.64, 0.92, 0.88, 0.58, 0.42, 0.78, 0.9, 0.6, 0.36, 0.52, 0.22],
                    onStop: {}, onCancel: {})
                CommittedToastCapsule(toast: CommittedToast(
                    text: uiText("周六下午三点见。"), rawText: uiText("周六下午三点见。"),
                    insertedIntoSandbox: true, outcomeTitle: uiText("已上屏"),
                    outcomeNote: uiText("已插入到试写区"), isClipboardFallback: false,
                    previousSandboxText: nil, location: .local),
                    onCopy: {}, onUndo: {}, onRevertRaw: {}, onClose: {})
            }
            .fixedSize()
            .frame(width: 530)
        }
        .frame(width: Self.size.width, height: Self.size.height)
        .background {
            ZStack {
                RadialGradient(colors: [Color(red: 1, green: 0.85, blue: 0.75),
                                        Color(red: 0.99, green: 0.975, blue: 0.95)],
                               center: UnitPoint(x: 0.78, y: 0.4), startRadius: 0, endRadius: 500)
                Canvas { context, size in
                    for i in 0..<26 {
                        let d = CGFloat(i) * 3
                        var wave = Path()
                        wave.move(to: CGPoint(x: 0, y: size.height - d / 2))
                        wave.addCurve(to: CGPoint(x: 540, y: 413 + d / 2),
                                      control1: CGPoint(x: 240, y: 345 - d / 3),
                                      control2: CGPoint(x: 320, y: 550 + d))
                        wave.addCurve(to: CGPoint(x: size.width, y: 384 - d / 2),
                                      control1: CGPoint(x: 740, y: 305 + d),
                                      control2: CGPoint(x: 810, y: 535 - d / 2))
                        context.stroke(wave, with: .color(QingYuTheme.birdFlame.opacity(0.18)), lineWidth: 0.6)
                    }
                }
            }
        }
    }
}
