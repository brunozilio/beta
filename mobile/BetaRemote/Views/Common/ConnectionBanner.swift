import SwiftUI

struct ConnectionBanner: View {
    let phase: Connection.Phase
    let onRetry: () -> Void

    var body: some View {
        if let message {
            HStack(spacing: 8) {
                if phase == .connecting || phase == .reconnecting {
                    ProgressView().controlSize(.mini).tint(Theme.dim)
                }
                Text(message)
                    .font(.caption.weight(.medium))
                    .foregroundStyle(phase == .rejected ? Theme.failure : Theme.text)
                Spacer(minLength: 0)
                if phase == .offline || phase == .rejected {
                    Button("Retry", action: onRetry)
                        .font(.caption.weight(.semibold))
                        .foregroundStyle(Theme.accent)
                }
            }
            .padding(.horizontal, 16)
            .padding(.vertical, 6)
            .background(Theme.raised)
            .overlay(alignment: .bottom) {
                Rectangle().fill(Theme.border).frame(height: 1)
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
