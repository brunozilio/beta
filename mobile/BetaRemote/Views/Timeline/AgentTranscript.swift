import SwiftUI

struct AgentTranscript: View {
    let run: AgentRun

    var body: some View {
        VStack(alignment: .leading, spacing: 12) {
            MonoText(text: "> \(run.prompt)", color: Theme.dim)
            ForEach(Array(run.entries.enumerated()), id: \.offset) { _, entry in
                row(entry)
            }
        }
    }

    @ViewBuilder
    private func row(_ entry: AgentEntry) -> some View {
        switch entry {
        case .step(let step):
            HStack(alignment: .top, spacing: 6) {
                Circle().fill(Theme.success).frame(width: 6, height: 6).padding(.top, 6)
                MonoText(text: step)
            }
        case .text(let text):
            Text(text)
                .font(Theme.body)
                .foregroundStyle(Theme.text)
                .fixedSize(horizontal: false, vertical: true)
        case .result(let ok, let text):
            MonoText(text: text, lineLimit: 6, color: ok ? Theme.dim : Theme.failure)
                .padding(.leading, 12)
        }
    }

    static func summary(of run: AgentRun) -> String {
        let steps = run.entries.filter { if case .step = $0 { true } else { false } }.count
        let last = run.entries.last.map { entry -> String in
            switch entry {
            case .step(let step): step
            case .text(let text): text
            case .result(_, let text): text
            }
        } ?? ""
        let line = last.split(separator: "\n").first.map(String.init) ?? ""
        return "\(steps) step\(steps == 1 ? "" : "s") · \(line)"
    }
}
