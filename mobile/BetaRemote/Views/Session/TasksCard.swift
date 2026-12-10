import SwiftUI

struct TasksCard: View {
    let tasks: [TaskEntry]
    @State private var expanded = true

    private var finished: Int {
        tasks.filter { $0.status == .finished }.count
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            Button {
                withAnimation(.snappy(duration: 0.2)) { expanded.toggle() }
            } label: {
                HStack(spacing: 6) {
                    Text("Tasks")
                        .foregroundStyle(Theme.foreground)
                    Text("\(finished)/\(tasks.count)")
                        .foregroundStyle(Theme.secondary)
                    if !expanded, let current = tasks.first(where: { $0.status == .running }) {
                        Text(current.content)
                            .foregroundStyle(Theme.secondary)
                            .lineLimit(1)
                    }
                    Spacer(minLength: 0)
                    Image(systemName: "chevron.down")
                        .font(.system(size: 9, weight: .semibold))
                        .foregroundStyle(Theme.secondary)
                        .rotationEffect(.degrees(expanded ? 0 : -90))
                }
                .font(Theme.secondaryText)
                .contentShape(Rectangle())
            }
            .buttonStyle(.plain)
            if expanded {
                ScrollingBody(maxHeight: 120) {
                    VStack(alignment: .leading, spacing: 4) {
                        ForEach(Array(tasks.enumerated()), id: \.offset) { _, task in
                            TaskRow(task: task)
                        }
                    }
                }
            }
        }
        .padding(.horizontal, 10)
        .padding(.vertical, 7)
        .background(Theme.editor, in: RoundedRectangle(cornerRadius: Theme.radiusMedium))
        .overlay(RoundedRectangle(cornerRadius: Theme.radiusMedium).strokeBorder(Theme.inputBorder, lineWidth: 0.5))
    }
}

private struct TaskRow: View {
    let task: TaskEntry

    var body: some View {
        HStack(alignment: .firstTextBaseline, spacing: 8) {
            Image(systemName: symbol)
                .font(.system(size: 10, weight: .semibold))
                .foregroundStyle(task.status == .running ? Theme.orange : Theme.secondary)
                .frame(width: 12)
            Text(task.content)
                .font(Theme.secondaryText)
                .strikethrough(task.status == .finished)
                .foregroundStyle(Theme.foreground)
                .opacity(task.status == .finished ? 0.5 : 1)
        }
    }

    private var symbol: String {
        switch task.status {
        case .pending: "circle"
        case .running: "circle.lefthalf.filled"
        case .finished: "checkmark"
        }
    }
}
