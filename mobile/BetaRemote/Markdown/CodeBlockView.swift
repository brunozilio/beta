import SwiftUI

struct CodeBlockView: View {
    let language: String
    let code: String

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            if !language.isEmpty {
                Text(language)
                    .font(.caption2.monospaced())
                    .foregroundStyle(Theme.dim)
                    .padding(.horizontal, 10)
                    .padding(.top, 7)
            }
            ScrollView(.horizontal, showsIndicators: false) {
                Text(code)
                    .font(Theme.code)
                    .foregroundStyle(Theme.text)
                    .fixedSize(horizontal: true, vertical: true)
                    .padding(10)
            }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .background(Theme.well, in: RoundedRectangle(cornerRadius: 8))
        .overlay(RoundedRectangle(cornerRadius: 8).strokeBorder(Theme.border, lineWidth: 1))
        .textSelection(.enabled)
    }
}
