import SwiftUI

struct TimelineRow: View {
    let item: Item
    let stamped: Bool
    let live: Bool

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            if stamped && item.isStep {
                Stamp(date: item.date)
                    .padding(.top, 6)
            }
            content
        }
    }

    @ViewBuilder
    private var content: some View {
        switch item.body {
        case .user(let text, let files):
            UserMessageView(text: text, files: files)
                .padding(.vertical, 4)
        case .note(let text):
            NoteView(text: text)
        case .error(let text):
            NoteView(text: text, color: Theme.error)
        case .divider(let text):
            SwitchDivider(text: text)
        case .text(let text):
            StepRow(dot: .text) { AssistantTextView(text: text) }
        case .thinking(let thought):
            StepRow(dot: .text) { ThinkingView(thought: thought) }
        case .call(let call):
            StepRow(dot: state(ok: call.result?.ok)) { ToolCallView(call: call) }
        case .agent(let run):
            StepRow(dot: state(ok: run.outcome?.ok)) { AgentView(run: run, running: live && run.outcome == nil) }
        }
    }

    private func state(ok: Bool?) -> StepDot {
        switch ok {
        case .some(true): .success
        case .some(false): .failure
        case .none: live ? .progress : .text
        }
    }
}
