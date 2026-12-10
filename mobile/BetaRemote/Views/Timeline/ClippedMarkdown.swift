import SwiftUI

struct ClippedMarkdown: View {
    let title: String
    let text: String
    let failed: Bool
    @State private var expanded = false

    private var isLong: Bool {
        text.count > 500 || text.components(separatedBy: "\n").count > 10
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            Group {
                if failed {
                    Text(text).font(Theme.body).foregroundStyle(Theme.failure)
                } else {
                    MarkdownView(source: text)
                }
            }
            .frame(maxHeight: isLong ? 200 : nil, alignment: .top)
            .clipped()
            .mask {
                LinearGradient(stops: [.init(color: .black, location: 0.75), .init(color: .black.opacity(isLong ? 0 : 1), location: 1)], startPoint: .top, endPoint: .bottom)
            }
            if isLong {
                Button("Show full report") { expanded = true }
                    .font(Theme.small.weight(.medium))
                    .foregroundStyle(Theme.accent)
            }
        }
        .sheet(isPresented: $expanded) {
            ExpandedSheet(title: title) { MarkdownView(source: text) }
        }
    }
}
