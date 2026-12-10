import SwiftUI

extension EnvironmentValues {
    @Entry var stopAgent: @MainActor (String) -> Void = { _ in }
}

struct AgentView: View {
    let run: AgentRun
    let running: Bool
    @Environment(\.stopAgent) private var stopAgent
    @State private var expanded: Expanded?

    private enum Expanded: String, Identifiable {
        case prompt
        case log
        case report

        var id: String { rawValue }
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            ToolHeader(name: "Agent", detail: run.label)
            IOBox {
                IORow(label: "IN", onExpand: { expanded = .prompt }) {
                    ClippedMono(text: run.prompt)
                }
                if !run.entries.isEmpty {
                    IORow(label: "LOG", divided: true, onExpand: { expanded = .log }) {
                        Text(AgentTranscript.summary(of: run))
                            .font(Theme.mono)
                            .foregroundStyle(Theme.secondary)
                            .lineLimit(1)
                            .truncationMode(.tail)
                    }
                }
                if let outcome = run.outcome {
                    IORow(label: "OUT", divided: true, shaded: true, onExpand: { expanded = .report }) {
                        ClippedMono(text: outcome.text, color: outcome.ok ? Theme.foreground : Theme.error)
                    }
                }
            }
            if running {
                HStack(spacing: 6) {
                    Circle().fill(Theme.statusBusy).frame(width: 6, height: 6)
                    Text(progress)
                        .font(Theme.secondaryText)
                        .foregroundStyle(Theme.secondary)
                        .lineLimit(1)
                    Spacer(minLength: 8)
                    Button("Stop") { stopAgent(run.id) }
                        .font(.system(size: Theme.scaled(11), weight: .medium))
                        .foregroundStyle(Theme.error)
                        .buttonStyle(.plain)
                        .frame(minHeight: 24)
                        .accessibilityLabel("Stop \(run.label)")
                }
                .padding(.top, 4)
            }
        }
        .sheet(item: $expanded) { kind in
            ExpandedSheet(title: run.label) {
                switch kind {
                case .prompt: SheetMono(text: run.prompt)
                case .log: AgentTranscript(run: run)
                case .report: MarkdownView(source: run.outcome?.text ?? "")
                }
            }
        }
    }

    private var progress: String {
        let tokens = TokenCount.format(run.tokens)
        let step = run.step.map { "Working: \($0)" } ?? "Working in the background"
        return "\(step) · \(tokens) tokens"
    }
}
