import SwiftUI

struct MarkdownTableView: View {
    let header: [String]
    let rows: [[String]]

    var body: some View {
        ScrollView(.horizontal, showsIndicators: false) {
            Grid(alignment: .topLeading, horizontalSpacing: 0, verticalSpacing: 0) {
                GridRow {
                    ForEach(Array(header.enumerated()), id: \.offset) { _, cell in
                        TableCell(text: cell, isHeader: true)
                    }
                }
                ForEach(Array(rows.enumerated()), id: \.offset) { _, row in
                    GridRow {
                        ForEach(Array(row.enumerated()), id: \.offset) { _, cell in
                            TableCell(text: cell, isHeader: false)
                        }
                    }
                }
            }
            .overlay(Rectangle().strokeBorder(Theme.inputBorder, lineWidth: 1))
        }
    }
}

private struct TableCell: View {
    let text: String
    let isHeader: Bool

    var body: some View {
        Text(InlineMarkdown.render(text))
            .font(isHeader ? Theme.bodyBold : Theme.body)
            .foregroundStyle(Theme.foreground)
            .frame(maxWidth: 220, maxHeight: .infinity, alignment: .topLeading)
            .fixedSize(horizontal: false, vertical: true)
            .padding(.horizontal, 6)
            .padding(.vertical, 3)
            .frame(maxHeight: .infinity, alignment: .topLeading)
            .border(Theme.inputBorder, width: 0.5)
    }
}
