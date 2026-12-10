import SwiftUI

struct QueueList: View {
    let items: [String]

    var body: some View {
        VStack(alignment: .leading, spacing: 2) {
            ForEach(Array(items.enumerated()), id: \.offset) { _, item in
                HStack(alignment: .firstTextBaseline, spacing: 6) {
                    Image(systemName: "clock")
                        .font(.system(size: 10))
                    Text(item)
                        .font(Theme.secondaryText)
                        .lineLimit(2)
                        .truncationMode(.tail)
                    Spacer(minLength: 0)
                }
                .foregroundStyle(Theme.secondary.opacity(0.85))
                .padding(.horizontal, 10)
                .padding(.vertical, 5)
                .background(Theme.editor, in: RoundedRectangle(cornerRadius: Theme.radiusMedium))
                .overlay(RoundedRectangle(cornerRadius: Theme.radiusMedium).strokeBorder(Theme.inputBorder, style: StrokeStyle(lineWidth: 0.5, dash: [3, 2])))
            }
        }
        .accessibilityElement(children: .combine)
        .accessibilityLabel("Queued: \(items.joined(separator: ", "))")
    }
}
