import SwiftUI

struct CodeBlockView: View {
    let language: String
    let code: String

    var body: some View {
        ScrollView(.horizontal, showsIndicators: false) {
            Text(code)
                .font(Theme.code)
                .foregroundStyle(Theme.foreground)
                .fixedSize(horizontal: true, vertical: true)
                .padding(8)
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .background(Theme.codeBlock, in: RoundedRectangle(cornerRadius: Theme.radiusSmall))
        .overlay(alignment: .topTrailing) {
            if !language.isEmpty {
                Text(language)
                    .font(.system(size: Theme.scaled(9.5), design: .monospaced))
                    .foregroundStyle(Theme.secondary.opacity(0.7))
                    .padding(.horizontal, 6)
                    .padding(.vertical, 3)
            }
        }
        .textSelection(.enabled)
    }
}
