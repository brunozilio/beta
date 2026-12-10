import SwiftUI

struct ConnectionDot: View {
    let phase: Connection.Phase

    var body: some View {
        Circle()
            .fill(color)
            .frame(width: 8, height: 8)
            .accessibilityLabel(label)
    }

    private var color: Color {
        switch phase {
        case .online: Theme.success
        case .connecting, .reconnecting: Theme.warning
        case .offline: Theme.dim
        case .rejected: Theme.failure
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
