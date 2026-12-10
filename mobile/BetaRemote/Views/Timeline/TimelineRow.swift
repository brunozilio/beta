import SwiftUI

struct TimelineRow: View {
    let item: Item
    let previous: Item?
    let next: Item?
    let live: Bool

    var body: some View {
        VStack(alignment: .leading, spacing: 2) {
            if showsTime {
                Text(item.date.formatted(date: .omitted, time: .shortened))
                    .font(.caption2)
                    .foregroundStyle(Theme.dim)
                    .frame(maxWidth: .infinity, alignment: .trailing)
                    .padding(.top, 10)
            }
            content
        }
    }

    private var showsTime: Bool {
        if case .user = item.body { return true }
        return item.isStep && !(previous?.isStep ?? false) && !isAfterNote
    }

    private var isAfterNote: Bool {
        switch previous?.body {
        case .note, .error: true
        default: false
        }
    }

    @ViewBuilder
    private var content: some View {
        switch item.body {
        case .user(let text):
            UserMessageView(text: text)
                .padding(.vertical, 6)
        case .note(let text):
            NoteView(text: text)
        case .text(let text):
            step(Theme.dim) { AssistantTextView(text: text) }
        case .thinking(let thought):
            step(Theme.dim) { ThinkingView(thought: thought) }
        case .call(let call):
            step(color(ok: call.result?.ok), pulsing: running(call.result == nil)) { ToolCallView(call: call) }
        case .agent(let run):
            step(color(ok: run.outcome?.ok), pulsing: running(run.outcome == nil)) { AgentView(run: run, running: running(run.outcome == nil)) }
        case .error(let text):
            ErrorNoteView(text: text)
        }
    }

    private func step<Content: View>(_ bullet: Color, pulsing: Bool = false, @ViewBuilder content: () -> Content) -> some View {
        StepRow(bullet: bullet, pulsing: pulsing, lineAbove: previous?.isStep ?? false, lineBelow: next?.isStep ?? false, content: content)
    }

    private func running(_ unfinished: Bool) -> Bool {
        unfinished && live
    }

    private func color(ok: Bool?) -> Color {
        switch ok {
        case .some(true): Theme.success
        case .some(false): Theme.failure
        case .none: Theme.dim
        }
    }
}
