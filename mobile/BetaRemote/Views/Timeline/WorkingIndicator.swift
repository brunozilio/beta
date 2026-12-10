import SwiftUI

struct WorkingIndicator: View {
    private static let verbs = ["Mulling…", "Brewing…", "Creating…", "Honking…", "Spelunking…", "Unraveling…", "Percolating…", "Contemplating…", "Reticulating…", "Hatching…"]

    var body: some View {
        HStack(spacing: 0) {
            WorkingDots(size: 3.5, color: Theme.stop)
                .frame(width: Theme.gutter, alignment: .leading)
                .padding(.leading, 4)
                .padding(.trailing, -4)
            SwiftUI.TimelineView(.periodic(from: .now, by: 4)) { context in
                Text(Self.verbs[Int(context.date.timeIntervalSinceReferenceDate / 4) % Self.verbs.count])
                    .font(Theme.body)
                    .foregroundStyle(Theme.foreground)
            }
        }
        .frame(height: Theme.bodySize * 1.85)
        .padding(.top, 4)
        .accessibilityElement(children: .combine)
        .accessibilityLabel("Working")
    }
}
