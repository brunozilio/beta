import SwiftUI

struct StepRow<Content: View>: View {
    let bullet: Color
    let pulsing: Bool
    let lineAbove: Bool
    let lineBelow: Bool
    @ViewBuilder let content: Content

    private let bulletCenter: CGFloat = 17
    private let bulletSize: CGFloat = 7

    var body: some View {
        content
            .frame(maxWidth: .infinity, alignment: .leading)
            .padding(.vertical, 7)
            .padding(.leading, 20)
            .background(alignment: .topLeading) { gutter }
    }

    private var gutter: some View {
        ZStack(alignment: .top) {
            VStack(spacing: 0) {
                Rectangle()
                    .fill(lineAbove ? Theme.border : Color.clear)
                    .frame(width: 1, height: bulletCenter)
                Rectangle()
                    .fill(lineBelow ? Theme.border : Color.clear)
                    .frame(width: 1)
                    .frame(maxHeight: .infinity)
            }
            BulletDot(color: bullet, pulsing: pulsing, size: bulletSize)
                .padding(.top, bulletCenter - bulletSize / 2)
        }
        .frame(width: bulletSize)
        .frame(maxHeight: .infinity, alignment: .top)
    }
}

private struct BulletDot: View {
    let color: Color
    let pulsing: Bool
    let size: CGFloat

    var body: some View {
        if pulsing {
            Circle()
                .fill(color)
                .frame(width: size, height: size)
                .phaseAnimator([1.0, 0.3]) { dot, opacity in
                    dot.opacity(opacity)
                } animation: { _ in
                    .easeInOut(duration: 0.7)
                }
        } else {
            Circle()
                .fill(color)
                .frame(width: size, height: size)
        }
    }
}
