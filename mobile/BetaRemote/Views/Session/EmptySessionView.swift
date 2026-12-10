import SwiftUI

struct EmptySessionView: View {
    let name: String
    let workspace: String

    var body: some View {
        VStack(spacing: 4) {
            Text(name)
                .font(Theme.title)
                .foregroundStyle(Theme.foreground)
            if !workspace.isEmpty {
                Text(workspace)
                    .font(Theme.mono)
                    .foregroundStyle(Theme.secondary)
                    .lineLimit(1)
                    .truncationMode(.middle)
            }
            Text("Send a message to start")
                .font(Theme.secondaryText)
                .foregroundStyle(Theme.secondary)
                .padding(.top, 8)
        }
        .multilineTextAlignment(.center)
        .padding(24)
        .frame(maxWidth: .infinity, maxHeight: .infinity)
    }
}
