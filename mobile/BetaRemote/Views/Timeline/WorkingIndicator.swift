import SwiftUI

struct WorkingIndicator: View {
    private static let verbs = ["Mulling…", "Thinking…", "Working…"]

    var body: some View {
        HStack(spacing: 10) {
            WorkingDots()
            SwiftUI.TimelineView(.periodic(from: .now, by: 3)) { context in
                Text(Self.verbs[Int(context.date.timeIntervalSinceReferenceDate / 3) % Self.verbs.count])
                    .font(Theme.body)
                    .foregroundStyle(Color.white)
                    .contentTransition(.opacity)
            }
        }
        .padding(.vertical, 12)
        .accessibilityElement(children: .combine)
        .accessibilityLabel("Working")
    }
}
