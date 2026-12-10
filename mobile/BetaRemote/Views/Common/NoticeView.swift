import SwiftUI

struct NoticeView: View {
    let notice: Notice
    let onDismiss: () -> Void

    var body: some View {
        HStack(alignment: .top, spacing: 8) {
            Text(notice.text)
                .font(.footnote)
                .italic(notice.tone == .info)
                .foregroundStyle(notice.tone == .error ? Theme.failure : Theme.dim)
                .frame(maxWidth: .infinity, alignment: .leading)
            Button(action: onDismiss) {
                Image(systemName: "xmark")
                    .font(.caption2.weight(.bold))
                    .foregroundStyle(Theme.dim)
            }
            .accessibilityLabel("Dismiss")
        }
        .padding(.horizontal, 12)
        .padding(.vertical, 8)
        .background(Theme.raised, in: RoundedRectangle(cornerRadius: 10))
        .transition(.move(edge: .top).combined(with: .opacity))
        .task(id: notice) {
            try? await Task.sleep(for: .seconds(6))
            if !Task.isCancelled {
                onDismiss()
            }
        }
    }
}
