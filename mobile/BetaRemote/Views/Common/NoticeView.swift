import SwiftUI

struct NoticeView: View {
    let notice: Notice
    let onDismiss: () -> Void

    var body: some View {
        Banner(text: notice.text, color: notice.tone == .error ? Theme.error : Theme.warning, onDismiss: onDismiss)
            .task(id: notice) {
                try? await Task.sleep(for: .seconds(6))
                if !Task.isCancelled {
                    onDismiss()
                }
            }
    }
}

struct Banner: View {
    let text: String
    var color: Color = Theme.warning
    let onDismiss: () -> Void

    var body: some View {
        HStack(alignment: .firstTextBaseline, spacing: 8) {
            Text(text)
                .font(.system(size: Theme.scaled(11), weight: .medium))
                .foregroundStyle(color)
                .frame(maxWidth: .infinity, alignment: .leading)
            CloseButton(color: color, action: onDismiss)
        }
        .padding(.leading, 10)
        .padding(.trailing, 4)
        .padding(.vertical, 4)
        .background(color.opacity(0.14), in: RoundedRectangle(cornerRadius: Theme.radiusMedium))
        .transition(.opacity)
    }
}

struct CloseButton: View {
    var color: Color = Theme.secondary
    let action: () -> Void

    var body: some View {
        Button(action: action) {
            Image(systemName: "xmark")
                .font(.system(size: 9, weight: .semibold))
                .foregroundStyle(color)
                .frame(width: 22, height: 22)
                .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .accessibilityLabel("Dismiss")
    }
}
