import SwiftUI

struct ThinkingView: View {
    let thought: Thought
    @State private var expanded = false

    var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            Button {
                withAnimation(.snappy(duration: 0.2)) { expanded.toggle() }
            } label: {
                HStack(spacing: 5) {
                    Text(title).italic()
                    Image(systemName: "chevron.right")
                        .font(.caption2.weight(.semibold))
                        .rotationEffect(.degrees(expanded ? 90 : 0))
                }
                .font(Theme.body)
                .foregroundStyle(Theme.dim)
            }
            .buttonStyle(.plain)
            if expanded {
                Text(thought.text)
                    .font(Theme.small)
                    .foregroundStyle(Theme.dim)
                    .textSelection(.enabled)
            }
        }
    }

    private var title: String {
        guard let ended = thought.ended else { return "Thinking…" }
        let seconds = Int(ended.timeIntervalSince(thought.started).rounded())
        return seconds >= 1 ? "Thought for \(seconds)s" : "Thought"
    }
}
