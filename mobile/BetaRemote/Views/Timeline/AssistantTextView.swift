import SwiftUI

struct AssistantTextView: View {
    let text: String

    var body: some View {
        MarkdownView(source: text)
            .textSelection(.enabled)
    }
}
