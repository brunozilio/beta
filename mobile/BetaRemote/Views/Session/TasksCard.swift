import SwiftUI

struct TasksCard: View {
    let tasks: [TaskEntry]
    @State private var expanded = true

    private var finished: Int {
        tasks.filter { $0.status == .finished }.count
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            Button {
                withAnimation(.snappy(duration: 0.2)) { expanded.toggle() }
            } label: {
                HStack(spacing: 8) {
                    Image(systemName: "checklist")
                        .foregroundStyle(Theme.dim)
                    Text("Tasks")
                        .font(Theme.small.weight(.semibold))
                        .foregroundStyle(Color.white)
                    Text("\(finished)/\(tasks.count)")
                        .font(Theme.small)
                        .foregroundStyle(Theme.dim)
                    if !expanded, let current = tasks.first(where: { $0.status == .running }) {
                        Text(current.content)
                            .font(Theme.small)
                            .foregroundStyle(Theme.text)
                            .lineLimit(1)
                    }
                    Spacer(minLength: 0)
                    Image(systemName: "chevron.down")
                        .font(.caption2.weight(.semibold))
                        .foregroundStyle(Theme.dim)
                        .rotationEffect(.degrees(expanded ? 0 : -90))
                }
                .contentShape(Rectangle())
            }
            .buttonStyle(.plain)
            if expanded {
                ScrollingBody(maxHeight: 150) {
                    VStack(alignment: .leading, spacing: 6) {
                        ForEach(Array(tasks.enumerated()), id: \.offset) { _, task in
                            TaskRow(task: task)
                        }
                    }
                }
            }
        }
        .padding(.horizontal, 12)
        .padding(.vertical, 10)
        .background(Theme.raised, in: RoundedRectangle(cornerRadius: 10))
        .overlay(RoundedRectangle(cornerRadius: 10).strokeBorder(Theme.border, lineWidth: 1))
    }
}

private struct TaskRow: View {
    let task: TaskEntry

    var body: some View {
        HStack(alignment: .firstTextBaseline, spacing: 8) {
            Image(systemName: symbol)
                .font(.caption.weight(.semibold))
                .foregroundStyle(task.status == .running ? Theme.accent : Theme.dim)
                .frame(width: 14)
            Text(task.content)
                .font(Theme.small)
                .strikethrough(task.status == .finished, color: Theme.dim)
                .foregroundStyle(task.status == .finished ? Theme.dim : Theme.text)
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
