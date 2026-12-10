import SwiftUI

struct IOBox<Content: View>: View {
    @ViewBuilder let content: Content

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            content
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .background(Theme.well)
        .clipShape(RoundedRectangle(cornerRadius: 8))
        .overlay(RoundedRectangle(cornerRadius: 8).strokeBorder(Theme.border, lineWidth: 1))
    }
}

struct IORow<Body: View>: View {
    let label: String
    var onExpand: (() -> Void)?
    @ViewBuilder let content: Body

    var body: some View {
        if let onExpand {
            Button(action: onExpand) { row }
                .buttonStyle(.plain)
        } else {
            row
        }
    }

    private var row: some View {
        HStack(alignment: .top, spacing: 10) {
            Text(label)
                .font(.caption2.monospaced().weight(.medium))
                .foregroundStyle(Theme.dim)
                .frame(width: 28, alignment: .leading)
                .padding(.top, 2)
            content
                .frame(maxWidth: .infinity, alignment: .leading)
        }
        .padding(.horizontal, 10)
        .padding(.vertical, 8)
        .contentShape(Rectangle())
    }
}

struct IODivider: View {
    var body: some View {
        Rectangle().fill(Theme.border).frame(height: 1)
    }
}

struct MonoText: View {
    let text: String
    var lineLimit: Int?
    var color: Color = Theme.text

    var body: some View {
        Text(text.isEmpty ? "(empty)" : text)
            .font(Theme.code)
            .foregroundStyle(text.isEmpty ? Theme.dim : color)
            .lineLimit(lineLimit)
            .fixedSize(horizontal: false, vertical: true)
    }
}
