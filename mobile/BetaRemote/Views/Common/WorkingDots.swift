import SwiftUI

struct WorkingDots: View {
    var size: CGFloat = 4
    var color: Color = Theme.orange

    var body: some View {
        SwiftUI.TimelineView(.animation(minimumInterval: 1 / 30)) { context in
            let time = context.date.timeIntervalSinceReferenceDate
            HStack(spacing: size * 0.8) {
                ForEach(0..<3, id: \.self) { index in
                    Circle()
                        .fill(color)
                        .frame(width: size, height: size)
                        .opacity(0.3 + 0.7 * Self.pulse(time, index))
                }
            }
        }
        .accessibilityHidden(true)
    }

    private static func pulse(_ time: TimeInterval, _ index: Int) -> Double {
        (sin((time * 1.4 - Double(index) * 0.2) * 2 * .pi) + 1) / 2
    }
}
