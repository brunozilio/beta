import SwiftUI

struct MarkdownView: View {
    let source: String

    var body: some View {
        VStack(alignment: .leading, spacing: 10) {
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
            Text(InlineMarkdown.render(text))
                .font(headingFont(level))
                .foregroundStyle(Color.white)
                .padding(.top, 4)
        case .paragraph(let text):
            Text(InlineMarkdown.render(text))
                .font(Theme.body)
                .foregroundStyle(Theme.text)
                .fixedSize(horizontal: false, vertical: true)
        case .list(let items):
            MarkdownListView(items: items)
        case .code(let language, let text):
            CodeBlockView(language: language, code: text)
        case .table(let header, let rows):
            MarkdownTableView(header: header, rows: rows)
        case .quote(let text):
            Text(InlineMarkdown.render(text))
                .font(Theme.body)
                .foregroundStyle(Theme.dim)
                .padding(.leading, 10)
                .overlay(alignment: .leading) {
                    Rectangle().fill(Theme.cardBorder).frame(width: 2)
                }
        case .rule:
            Rectangle().fill(Theme.border).frame(height: 1)
        }
    }

    private func headingFont(_ level: Int) -> Font {
        switch level {
        case 1: .title3.weight(.semibold)
        case 2: .headline
        default: .callout.weight(.semibold)
        }
    }
}

private struct MarkdownListView: View {
    let items: [MarkdownListItem]

    var body: some View {
        VStack(alignment: .leading, spacing: 5) {
            ForEach(Array(items.enumerated()), id: \.offset) { _, item in
                HStack(alignment: .firstTextBaseline, spacing: 7) {
                    Text(item.marker)
                        .font(Theme.body)
                        .foregroundStyle(Theme.dim)
                        .frame(minWidth: 12, alignment: .trailing)
                    Text(InlineMarkdown.render(item.text))
                        .font(Theme.body)
                        .foregroundStyle(Theme.text)
                        .fixedSize(horizontal: false, vertical: true)
                }
                .padding(.leading, CGFloat(item.depth) * 18)
            }
        }
    }
}
