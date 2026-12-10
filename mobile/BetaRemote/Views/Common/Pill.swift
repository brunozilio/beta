import SwiftUI

struct Pill<Leading: View>: View {
    let text: String
    var suffix: String?
    @ViewBuilder let leading: Leading

    var body: some View {
        HStack(spacing: 4) {
            leading
            Text(text)
                .foregroundStyle(Theme.foreground)
            if let suffix {
                Text(suffix)
                    .foregroundStyle(Theme.secondary)
            }
        }
        .font(Theme.meta)
        .lineLimit(1)
        .fixedSize()
        .padding(.horizontal, 8)
        .frame(minHeight: 20)
        .background(Theme.pill, in: Capsule())
    }
}

extension Pill where Leading == EmptyView {
    init(text: String, suffix: String? = nil) {
        self.init(text: text, suffix: suffix) { EmptyView() }
    }
}

struct FooterItem: View {
    let symbol: String
    var text: String?

    var body: some View {
        HStack(spacing: 3) {
            Image(systemName: symbol)
                .font(.system(size: 12))
            if let text {
                Text(text)
                    .font(Theme.meta)
                    .lineLimit(1)
            }
        }
        .foregroundStyle(Theme.secondary)
        .padding(.horizontal, 5)
        .frame(minWidth: 26, minHeight: 26)
        .contentShape(Rectangle())
    }
}
