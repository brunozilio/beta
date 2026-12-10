import SwiftUI

struct ThinkingView: View {
    let thought: Thought
    @State private var expanded = false

    var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            Button {
                withAnimation(.snappy(duration: 0.2)) { expanded.toggle() }
            } label: {
                Text(title)
                    .font(Theme.body)
                    .foregroundStyle(Theme.secondary.opacity(0.8))
                    .frame(maxWidth: .infinity, alignment: .leading)
                    .contentShape(Rectangle())
            }
            .buttonStyle(.plain)
            .accessibilityHint(expanded ? "Hides the reasoning" : "Shows the reasoning")
            if expanded {
                Text(thought.text)
                    .font(Theme.secondaryText)
                    .foregroundStyle(Theme.secondary)
                    .lineSpacing(3)
                    .textSelection(.enabled)
            }
        }
    }

    private var title: String {
        guard let ended = thought.ended else {
            return "Thinking… · \(TokenCount.estimate(thought.text)) tokens"
        }
        let seconds = Int(ended.timeIntervalSince(thought.started).rounded())
        return seconds >= 1 ? "Thought for \(seconds)s" : "Thought"
    }
}
