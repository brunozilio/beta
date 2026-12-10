import SwiftUI

struct NoteView: View {
    let text: String

    var body: some View {
        Text(text)
            .font(Theme.small)
            .italic()
            .foregroundStyle(Theme.dim)
            .frame(maxWidth: .infinity, alignment: .leading)
            .padding(.leading, 20)
            .padding(.vertical, 6)
    }
}

struct ErrorNoteView: View {
    let text: String

    var body: some View {
        Text(text)
            .font(Theme.small)
            .foregroundStyle(Theme.failure)
            .frame(maxWidth: .infinity, alignment: .leading)
            .padding(.horizontal, 10)
            .padding(.vertical, 7)
            .background(Theme.failure.opacity(0.12), in: RoundedRectangle(cornerRadius: 8))
            .padding(.leading, 20)
            .padding(.vertical, 4)
            .textSelection(.enabled)
    }
}
