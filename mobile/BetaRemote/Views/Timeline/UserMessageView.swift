import SwiftUI

struct UserMessageView: View {
    let text: String
    let files: [String]
    @State private var expanded = false
    @State private var fullHeight: CGFloat = 0

    private var collapsedHeight: CGFloat {
        Theme.bodyLineHeight * 2
    }

    private var isLong: Bool {
        fullHeight > collapsedHeight + 2
    }

    private var clipped: Bool {
        isLong && !expanded
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            if !files.isEmpty {
                ScrollView(.horizontal, showsIndicators: false) {
                    HStack(spacing: 4) {
                        ForEach(files, id: \.self) { file in
                            FileChip(path: file)
                        }
                    }
                }
            }
            Text(text)
                .font(Theme.body)
                .foregroundStyle(Theme.foreground)
                .lineSpacing(Theme.lineSpacing)
                .fixedSize(horizontal: false, vertical: true)
                .onGeometryChange(for: CGFloat.self) { $0.size.height } action: { fullHeight = $0 }
                .frame(maxWidth: .infinity, alignment: .leading)
                .frame(maxHeight: clipped ? collapsedHeight : nil, alignment: .top)
                .clipped()
                .mask {
                    VStack(spacing: 0) {
                        Color.black
                        if clipped {
                            LinearGradient(colors: [.black.opacity(0.45), .black.opacity(0.08)], startPoint: .top, endPoint: .bottom)
                                .frame(height: Theme.bodyLineHeight)
                        }
                    }
                }
            if isLong && expanded {
                Button("Show less") {
                    withAnimation(.snappy(duration: 0.2)) { expanded = false }
                }
                .font(Theme.meta)
                .foregroundStyle(Theme.foreground)
                .padding(.horizontal, 8)
                .frame(height: 22)
                .background(Theme.inputBorder, in: RoundedRectangle(cornerRadius: Theme.radiusSmall))
                .buttonStyle(.plain)
                .frame(maxWidth: .infinity)
            }
        }
        .padding(.horizontal, 8)
        .padding(.vertical, 6)
        .background(Theme.input, in: RoundedRectangle(cornerRadius: Theme.radiusMedium))
        .overlay(RoundedRectangle(cornerRadius: Theme.radiusMedium).strokeBorder(Theme.inputBorder, lineWidth: 1))
        .contentShape(Rectangle())
        .onTapGesture {
            if clipped {
                withAnimation(.snappy(duration: 0.2)) { expanded = true }
            }
        }
    }
}

struct FileChip: View {
    let path: String

    var body: some View {
        HStack(spacing: 4) {
            Image(systemName: "chevron.left.forwardslash.chevron.right")
                .font(.system(size: 9, weight: .semibold))
                .foregroundStyle(Theme.secondary)
            Text(path.split(separator: "/").last.map(String.init) ?? path)
                .font(Theme.meta)
                .foregroundStyle(Theme.foreground)
                .lineLimit(1)
        }
        .padding(.leading, 5)
        .padding(.trailing, 7)
        .frame(height: 22)
        .background(Color(hex: 0x3B3B3B), in: RoundedRectangle(cornerRadius: Theme.radiusSmall))
        .overlay(RoundedRectangle(cornerRadius: Theme.radiusSmall).strokeBorder(Theme.inputBorder, lineWidth: 1))
    }
}
