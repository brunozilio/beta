import SwiftUI

struct MarkdownView: View {
    let source: String

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            ForEach(Array(MarkdownParser.parse(source).enumerated()), id: \.offset) { _, block in
                MarkdownBlockView(block: block)
            }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
    }
}

private struct MarkdownBlockView: View {
    let block: MarkdownBlock

    var body: some View {
        switch block {
        case .heading(let level, let text):
            Text(InlineMarkdown.render(text, size: headingSize(level)))
                .font(.system(size: headingSize(level), weight: .semibold))
                .foregroundStyle(Theme.foreground)
                .padding(.top, 2)
        case .paragraph(let text):
            BodyText(text: text)
        case .list(let items):
            MarkdownListView(items: items)
        case .code(let language, let text):
            CodeBlockView(language: language, code: text)
        case .table(let header, let rows):
            MarkdownTableView(header: header, rows: rows)
        case .quote(let text):
            BodyText(text: text, color: Theme.secondary)
                .padding(.leading, 10)
                .overlay(alignment: .leading) {
                    Rectangle().fill(Theme.inputBorder).frame(width: 2)
                }
        case .rule:
            Rectangle().fill(Theme.inputBorder).frame(height: 1)
        }
    }

    private func headingSize(_ level: Int) -> CGFloat {
        switch level {
        case 1: Theme.bodySize * 1.25
        case 2: Theme.bodySize * 1.12
        default: Theme.bodySize
        }
    }
}

struct BodyText: View {
    let text: String
    var color: Color = Theme.foreground

    var body: some View {
        Text(InlineMarkdown.render(text))
            .font(Theme.body)
            .foregroundStyle(color)
            .lineSpacing(Theme.lineSpacing)
            .fixedSize(horizontal: false, vertical: true)
    }
}

private struct MarkdownListView: View {
    let items: [MarkdownListItem]

    var body: some View {
        VStack(alignment: .leading, spacing: 3) {
            ForEach(Array(items.enumerated()), id: \.offset) { _, item in
                HStack(alignment: .firstTextBaseline, spacing: 6) {
                    Text(item.marker)
                        .font(Theme.body)
                        .foregroundStyle(Theme.secondary)
                        .frame(width: 16, alignment: .trailing)
                    BodyText(text: item.text)
                }
                .padding(.leading, CGFloat(item.depth) * 18)
            }
        }
    }
}
