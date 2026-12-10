import SwiftUI

struct DiffView: View {
    let diff: String
    var lineLimit: Int?

    var body: some View {
        let lines = diff.components(separatedBy: "\n")
        let shown = lineLimit.map { Array(lines.prefix($0)) } ?? lines
        VStack(alignment: .leading, spacing: 0) {
            ForEach(Array(shown.enumerated()), id: \.offset) { _, line in
                DiffLine(line: line)
            }
            if shown.count < lines.count {
                Text("… \(lines.count - shown.count) more lines")
                    .font(Theme.code)
                    .foregroundStyle(Theme.dim)
                    .padding(.horizontal, 4)
                    .padding(.top, 4)
            }
        }
    }
}

private struct DiffLine: View {
    let line: String

    var body: some View {
        Text(line.isEmpty ? " " : line)
            .font(Theme.code)
            .foregroundStyle(foreground)
            .fixedSize(horizontal: false, vertical: true)
            .frame(maxWidth: .infinity, alignment: .leading)
            .padding(.horizontal, 4)
            .background(background)
    }

    private var isHeader: Bool {
        line.hasPrefix("+++") || line.hasPrefix("---") || line.hasPrefix("@@") || line.hasPrefix("diff ") || line.hasPrefix("index ")
    }

    private var foreground: Color {
        if isHeader { return Theme.dim }
        if line.hasPrefix("+") { return Color(hex: 0xB5E8BE) }
        if line.hasPrefix("-") { return Color(hex: 0xF2B8B4) }
        return Theme.text
    }

    private var background: Color {
        if isHeader { return .clear }
        if line.hasPrefix("+") { return Theme.success.opacity(0.16) }
        if line.hasPrefix("-") { return Theme.failure.opacity(0.16) }
        return .clear
    }
}
