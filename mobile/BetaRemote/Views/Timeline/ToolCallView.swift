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
        VStack(alignment: .leading, spacing: 0) {
            ToolHeader(name: ToolSummary.displayName(call.name), detail: ToolSummary.detail(tool: call.name, args: call.args))
            IOBox {
                if let diff = call.diff {
                    DiffView(diff: diff, lineLimit: 8)
                        .padding(.vertical, 4)
                        .contentShape(Rectangle())
                        .onTapGesture { expanded = .diff }
                } else {
                    IORow(label: "IN", onExpand: { expanded = .input }) {
                        ClippedMono(text: input)
                    }
                }
                if let result = call.result {
                    IORow(label: "OUT", divided: true, shaded: true, onExpand: { expanded = .output }) {
                        ClippedMono(text: result.text, color: result.ok ? Theme.foreground : Theme.error)
                    }
                }
            }
        }
        .sheet(item: $expanded) { kind in
            ExpandedSheet(title: ToolSummary.displayName(call.name)) {
                switch kind {
                case .input: SheetMono(text: input)
                case .output: SheetMono(text: call.result?.text ?? "")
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
        Text("\(Text(name).fontWeight(.semibold).foregroundStyle(Theme.foreground))  \(Text(detail).foregroundStyle(Theme.secondary))")
            .font(Theme.body)
            .lineLimit(2)
    }
}

struct SheetMono: View {
    let text: String
    var color: Color = Theme.foreground

    var body: some View {
        Text(text.isEmpty ? "(empty)" : text)
            .font(Theme.mono)
            .foregroundStyle(color)
            .fixedSize(horizontal: false, vertical: true)
    }
}
