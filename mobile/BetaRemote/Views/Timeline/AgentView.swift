import SwiftUI

private struct StopAgentKey: EnvironmentKey {
    static let defaultValue: @MainActor (String) -> Void = { _ in }
}

extension EnvironmentValues {
    var stopAgent: @MainActor (String) -> Void {
        get { self[StopAgentKey.self] }
        set { self[StopAgentKey.self] = newValue }
    }
}

struct AgentView: View {
    let run: AgentRun
    let running: Bool
    @Environment(\.stopAgent) private var stopAgent
    @State private var showingPrompt = false
    @State private var showingTranscript = false

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            Text("\(Text("Agent:").bold().foregroundStyle(Color.white)) \(Text(run.label).font(.system(.callout, design: .monospaced)).foregroundStyle(Color.white))  \(Text(run.agent).foregroundStyle(Theme.dim))")
                .font(Theme.body)
                .lineLimit(1)
            IOBox {
                IORow(label: "IN", onExpand: { showingPrompt = true }) {
                    MonoText(text: run.prompt, lineLimit: 4)
                }
                if !run.entries.isEmpty {
                    IODivider()
                    IORow(label: "LOG", onExpand: { showingTranscript = true }) {
                        MonoText(text: AgentTranscript.summary(of: run), lineLimit: 2, color: Theme.dim)
                    }
                }
            }
            if let outcome = run.outcome {
                ClippedMarkdown(title: run.label, text: outcome.text, failed: !outcome.ok)
            } else if running {
                HStack(spacing: 6) {
                    Circle().fill(Theme.success).frame(width: 6, height: 6)
                    Text(progress)
                        .font(Theme.small)
                        .foregroundStyle(Theme.dim)
                        .lineLimit(1)
                    Spacer(minLength: 8)
                    Button("Stop") { stopAgent(run.id) }
                        .font(Theme.small.weight(.medium))
                        .foregroundStyle(Theme.failure)
                        .buttonStyle(.plain)
                }
            }
        }
        .sheet(isPresented: $showingPrompt) {
            ExpandedSheet(title: run.label) { MonoText(text: run.prompt) }
        }
        .sheet(isPresented: $showingTranscript) {
            ExpandedSheet(title: run.label) { AgentTranscript(run: run) }
        }
    }

    private var progress: String {
        let step = run.step.map { "Working: \($0)" } ?? "Working"
        return "\(step) · \(run.tokens.formatted()) tokens"
    }
}
