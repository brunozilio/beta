import SwiftUI

struct ConnectionDot: View {
    let phase: Connection.Phase

    var body: some View {
        Circle()
            .fill(color)
            .frame(width: 6, height: 6)
            .accessibilityLabel(label)
    }

    private var color: Color {
        switch phase {
        case .online: Theme.dotSuccess
        case .connecting, .reconnecting: Theme.warning
        case .offline: Theme.secondary.opacity(0.4)
        case .rejected: Theme.error
        }
    }

    private var label: String {
        switch phase {
        case .online: "Connected"
        case .connecting: "Connecting"
        case .reconnecting: "Reconnecting"
        case .offline: "Offline"
        case .rejected: "Key rejected"
        }
    }
}
