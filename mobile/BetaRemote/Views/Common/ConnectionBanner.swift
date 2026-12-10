import SwiftUI

struct ConnectionBanner: View {
    let phase: Connection.Phase
    let onRetry: () -> Void

    var body: some View {
        if let message {
            HStack(spacing: 6) {
                if phase == .connecting || phase == .reconnecting {
                    ProgressView().controlSize(.mini).tint(Theme.secondary)
                }
                Text(message)
                    .font(Theme.meta)
                    .foregroundStyle(phase == .rejected ? Theme.error : Theme.secondary)
                    .lineLimit(2)
                Spacer(minLength: 0)
                if phase == .offline || phase == .rejected {
                    Button("Retry", action: onRetry)
                        .font(Theme.meta.weight(.medium))
                        .foregroundStyle(Theme.link)
                }
            }
            .padding(.horizontal, 12)
            .frame(minHeight: 24)
            .background(Theme.editor)
            .overlay(alignment: .bottom) {
                Rectangle().fill(Theme.line).frame(height: 0.5)
            }
        }
    }

    private var message: String? {
        switch phase {
        case .online: nil
        case .connecting: "Connecting…"
        case .reconnecting: "Reconnecting…"
        case .offline: "Offline"
        case .rejected: "The computer rejected the key. Scan its QR code again."
        }
    }
}
