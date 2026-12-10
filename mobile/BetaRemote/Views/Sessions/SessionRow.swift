import SwiftUI

struct SessionRow: View {
    let session: SessionSummary

    var body: some View {
        HStack(spacing: 10) {
            VStack(alignment: .leading, spacing: 1) {
                Text(SessionTitle.of(session))
                    .font(Theme.body)
                    .foregroundStyle(Theme.foreground)
                    .lineLimit(1)
                    .truncationMode(.tail)
                Text(SessionTitle.shortPath(session.workspace))
                    .font(Theme.meta)
                    .foregroundStyle(Theme.secondary.opacity(0.8))
                    .lineLimit(1)
                    .truncationMode(.head)
            }
            Spacer(minLength: 8)
            SessionStateLabel(state: session.state)
        }
        .padding(.horizontal, 10)
        .padding(.vertical, 7)
        .contentShape(Rectangle())
        .accessibilityElement(children: .combine)
    }
}

struct SessionStateLabel: View {
    let state: SessionState

    var body: some View {
        HStack(spacing: 5) {
            dot
            Text(word)
                .font(Theme.meta)
                .foregroundStyle(state == .idle ? Theme.secondary.opacity(0.7) : color)
        }
        .fixedSize()
    }

    @ViewBuilder
    private var dot: some View {
        let circle = Circle().fill(color).frame(width: 6, height: 6)
        if state == .working {
            circle.phaseAnimator([1.0, 0.3]) { view, opacity in
                view.opacity(opacity)
            } animation: { _ in
                .easeInOut(duration: 0.7)
            }
        } else {
            circle
        }
    }

    private var word: String {
        switch state {
        case .working: "Working"
        case .waiting: "Needs you"
        case .idle: "Idle"
        }
    }

    private var color: Color {
        switch state {
        case .working: Theme.orange
        case .waiting: Theme.waiting
        case .idle: Theme.secondary.opacity(0.5)
        }
    }
}
