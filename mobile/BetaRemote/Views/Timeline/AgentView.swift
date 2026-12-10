import SwiftUI

struct AgentView: View {
    let run: AgentRun
    let running: Bool
    @State private var showingPrompt = false

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            Text("\(Text("Agent:").bold().foregroundStyle(Color.white)) \(Text(run.label).font(.system(.callout, design: .monospaced)).foregroundStyle(Color.white))  \(Text(run.agent).foregroundStyle(Theme.dim))")
                .font(Theme.body)
                .lineLimit(1)
            IOBox {
                IORow(label: "IN", onExpand: { showingPrompt = true }) {
                    MonoText(text: run.prompt, lineLimit: 4)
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
                }
            }
        }
        .sheet(isPresented: $showingPrompt) {
            ExpandedSheet(title: run.label) { MonoText(text: run.prompt) }
        }
    }

    private var progress: String {
        let step = run.step.map { "Working: \($0)" } ?? "Working"
        return "\(step) · \(run.tokens.formatted()) tokens"
    }
}
