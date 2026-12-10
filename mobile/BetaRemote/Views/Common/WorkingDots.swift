import SwiftUI

struct WorkingDots: View {
    var size: CGFloat = 6

    var body: some View {
        SwiftUI.TimelineView(.animation(minimumInterval: 1 / 30)) { context in
            let time = context.date.timeIntervalSinceReferenceDate
            HStack(spacing: size * 0.6) {
                ForEach(0..<3, id: \.self) { index in
                    Circle()
                        .fill(Theme.accent)
                        .frame(width: size, height: size)
                        .opacity(0.25 + 0.75 * Self.pulse(time, index))
                }
            }
        }
        .accessibilityHidden(true)
    }

    private static func pulse(_ time: TimeInterval, _ index: Int) -> Double {
        (sin((time * 1.6 - Double(index) * 0.22) * 2 * .pi) + 1) / 2
    }
}
