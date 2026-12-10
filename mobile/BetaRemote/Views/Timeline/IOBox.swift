import SwiftUI

struct IOBox<Content: View>: View {
    @ViewBuilder let content: Content

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            content
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .background(Theme.editor)
        .clipShape(RoundedRectangle(cornerRadius: Theme.toolRadius))
        .overlay(RoundedRectangle(cornerRadius: Theme.toolRadius).strokeBorder(Theme.inputBorder, lineWidth: 0.5))
        .padding(.top, 6)
        .padding(.bottom, 2)
    }
}

struct IORow<Body: View>: View {
    let label: String
    var divided = false
    var shaded = false
    var onExpand: (() -> Void)?
    @ViewBuilder let content: Body

    var body: some View {
        HStack(alignment: .top, spacing: 0) {
            Text(label)
                .font(.system(size: Theme.scaled(9.5), design: .monospaced))
                .foregroundStyle(Theme.secondary.opacity(0.55))
                .frame(width: Theme.scaled(24), alignment: .leading)
                .padding(.top, 1)
            content
                .padding(.horizontal, shaded ? 6 : 0)
                .padding(.vertical, shaded ? 4 : 0)
                .frame(maxWidth: .infinity, alignment: .leading)
                .background(shaded ? Theme.outBlock : Color.clear, in: RoundedRectangle(cornerRadius: 3))
        }
        .padding(.leading, 8)
        .padding(.trailing, shaded ? 4 : 8)
        .padding(.vertical, shaded ? 4 : 7)
        .overlay(alignment: .top) {
            if divided {
                Rectangle().fill(Theme.inputBorder).frame(height: 0.5)
            }
        }
        .contentShape(Rectangle())
        .onTapGesture { onExpand?() }
    }
}

struct ClippedMono: View {
    let text: String
    var color: Color = Theme.foreground
    var lines = Theme.ioLines

    private var maxHeight: CGFloat {
        Theme.monoLineHeight * CGFloat(lines)
    }

    @State private var fullHeight: CGFloat = 0

    private var clipped: Bool {
        fullHeight > maxHeight + 1
    }

    var body: some View {
        Text(text.isEmpty ? "(no output)" : text)
            .font(Theme.mono)
            .foregroundStyle(text.isEmpty ? Theme.secondary : color)
            .fixedSize(horizontal: false, vertical: true)
            .onGeometryChange(for: CGFloat.self) { $0.size.height } action: { fullHeight = $0 }
            .frame(maxWidth: .infinity, maxHeight: maxHeight, alignment: .topLeading)
            .clipped()
            .mask {
                VStack(spacing: 0) {
                    Color.black
                    if clipped {
                        LinearGradient(colors: [.black, .black.opacity(0.1)], startPoint: .top, endPoint: .bottom)
                            .frame(height: Theme.monoLineHeight)
                    }
                }
            }
    }
}
