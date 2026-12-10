import SwiftUI

struct NoteView: View {
    let text: String
    var color: Color = Theme.secondary
    @State private var expanded = false

    private var expandable: Bool {
        text.count > 60 || text.contains("\n")
    }

    var body: some View {
        Button {
            if expandable {
                withAnimation(.snappy(duration: 0.2)) { expanded.toggle() }
            }
        } label: {
            HStack(alignment: .firstTextBaseline, spacing: 4) {
                Text(text)
                    .font(Theme.secondaryText)
                    .italic()
                    .foregroundStyle(color.opacity(0.85))
                    .lineLimit(expanded ? nil : 1)
                    .truncationMode(.tail)
                    .multilineTextAlignment(.leading)
                if expandable {
                    Image(systemName: "chevron.right")
                        .font(.system(size: 9, weight: .semibold))
                        .foregroundStyle(color.opacity(0.85))
                        .rotationEffect(.degrees(expanded ? 90 : 0))
                }
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .padding(.leading, Theme.gutter)
        .padding(.vertical, 6)
    }
}
