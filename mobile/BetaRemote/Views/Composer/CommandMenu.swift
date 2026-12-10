import SwiftUI

struct CommandMenu: View {
    private static let commands = [
        ("/compact", "Summarize and shrink the context"),
        ("/clear", "Start over with an empty context"),
        ("/context", "Show context usage"),
        ("/model", "Switch the model"),
        ("/status", "Show session status"),
        ("/recap", "Recap the session so far"),
    ]

    let onPick: (String) -> Void

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            ForEach(Self.commands, id: \.0) { command, hint in
                Button {
                    onPick(command)
                } label: {
                    VStack(alignment: .leading, spacing: 2) {
                        Text(command)
                            .font(.system(.callout, design: .monospaced).weight(.medium))
                            .foregroundStyle(Color.white)
                        Text(hint)
                            .font(.caption)
                            .foregroundStyle(Theme.dim)
                    }
                    .frame(maxWidth: .infinity, alignment: .leading)
                    .padding(.horizontal, 14)
                    .padding(.vertical, 8)
                    .contentShape(Rectangle())
                }
                .buttonStyle(.plain)
            }
        }
        .padding(.vertical, 6)
        .frame(width: 260)
        .presentationBackground(Theme.raised)
    }
}
