import SwiftUI

struct ToolCallView: View {
    let call: ToolCall
    @State private var expanded: Expanded?

    private enum Expanded: String, Identifiable {
        case input
        case output
        case diff

        var id: String { rawValue }
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            ToolHeader(name: ToolSummary.displayName(call.name), detail: ToolSummary.detail(tool: call.name, args: call.args))
            IOBox {
                if let diff = call.diff {
                    DiffView(diff: diff, lineLimit: 14)
                        .padding(.vertical, 6)
                        .padding(.horizontal, 4)
                        .contentShape(Rectangle())
                        .onTapGesture { expanded = .diff }
                } else {
                    IORow(label: "IN", onExpand: { expanded = .input }) {
                        MonoText(text: input, lineLimit: 6)
                    }
                }
                if let result = call.result {
                    IODivider()
                    IORow(label: "OUT", onExpand: { expanded = .output }) {
                        MonoText(text: result.text, lineLimit: 8, color: result.ok ? Theme.text : Theme.failure)
                    }
                }
            }
        }
        .sheet(item: $expanded) { kind in
            ExpandedSheet(title: ToolSummary.displayName(call.name)) {
                switch kind {
                case .input: MonoText(text: input)
                case .output: MonoText(text: call.result?.text ?? "")
                case .diff: DiffView(diff: call.diff ?? "")
                }
            }
        }
    }

    private var input: String {
        ToolSummary.input(tool: call.name, args: call.args)
    }
}

struct ToolHeader: View {
    let name: String
    let detail: String

    var body: some View {
        Text("\(Text(name).bold().foregroundStyle(Color.white))  \(Text(detail).foregroundStyle(Theme.dim))")
            .font(Theme.body)
            .lineLimit(2)
    }
}
