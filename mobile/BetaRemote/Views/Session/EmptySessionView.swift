import SwiftUI

struct EmptySessionView: View {
    let name: String
    let workspace: String

    var body: some View {
        VStack(spacing: 6) {
            Text(name)
                .font(.title3.weight(.semibold))
                .foregroundStyle(Color.white)
            if !workspace.isEmpty {
                Text(workspace)
                    .font(.footnote.monospaced())
                    .foregroundStyle(Theme.dim)
                    .lineLimit(1)
                    .truncationMode(.middle)
            }
            Text("Send a message to start")
                .font(Theme.body)
                .foregroundStyle(Theme.dim)
                .padding(.top, 10)
        }
        .multilineTextAlignment(.center)
        .padding(24)
        .frame(maxWidth: .infinity, maxHeight: .infinity)
    }
}
