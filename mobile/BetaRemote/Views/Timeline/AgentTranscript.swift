import SwiftUI

struct AgentTranscript: View {
    let run: AgentRun

    var body: some View {
        VStack(alignment: .leading, spacing: 12) {
            SheetMono(text: "> \(run.prompt)", color: Theme.secondary)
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
                Circle().fill(Theme.dotSuccess).frame(width: 6, height: 6).padding(.top, 4)
                SheetMono(text: step)
            }
        case .text(let text):
            Text(text)
                .font(Theme.body)
                .foregroundStyle(Theme.foreground)
                .lineSpacing(Theme.lineSpacing)
                .fixedSize(horizontal: false, vertical: true)
        case .result(let ok, let text):
            ClippedMono(text: text, color: ok ? Theme.secondary : Theme.error, lines: 6)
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
