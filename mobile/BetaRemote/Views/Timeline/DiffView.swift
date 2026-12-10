import SwiftUI

struct DiffView: View {
    let diff: String
    var lineLimit: Int?

    var body: some View {
        let lines = diff.components(separatedBy: "\n").filter { !Self.isFileHeader($0) }
        let shown = lineLimit.map { Array(lines.prefix($0)) } ?? lines
        VStack(alignment: .leading, spacing: 0) {
            ForEach(Array(shown.enumerated()), id: \.offset) { _, line in
                DiffLine(line: line)
            }
            if shown.count < lines.count {
                Text("\(lines.count - shown.count) more lines")
                    .font(Theme.mono)
                    .foregroundStyle(Theme.secondary.opacity(0.7))
                    .padding(.horizontal, 6)
                    .padding(.vertical, 3)
            }
        }
    }

    private static func isFileHeader(_ line: String) -> Bool {
        line.hasPrefix("+++") || line.hasPrefix("---") || line.hasPrefix("diff ") || line.hasPrefix("index ")
    }
}

private struct DiffLine: View {
    let line: String

    var body: some View {
        Text(line.isEmpty ? " " : line)
            .font(Theme.mono)
            .foregroundStyle(foreground)
            .lineLimit(1)
            .truncationMode(.tail)
            .frame(maxWidth: .infinity, alignment: .leading)
            .padding(.horizontal, 6)
            .padding(.vertical, 0.5)
            .background(background)
    }

    private var foreground: Color {
        if line.hasPrefix("@@") { return Theme.secondary.opacity(0.7) }
        return Theme.foreground
    }

    private var background: Color {
        if line.hasPrefix("+") { return Theme.addedLine }
        if line.hasPrefix("-") { return Theme.removedLine }
        return .clear
    }
}
