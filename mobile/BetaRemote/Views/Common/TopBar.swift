import SwiftUI

struct TopBar: View {
    let title: String
    let phase: Connection.Phase
    var onBack: (() -> Void)?
    let onShowComputers: () -> Void

    var body: some View {
        HStack(spacing: 12) {
            if let onBack {
                Button(action: onBack) {
                    Image(systemName: "chevron.left")
                        .font(.system(size: 17, weight: .semibold))
                        .foregroundStyle(Theme.text)
                        .frame(width: 28, height: 32)
                }
                .accessibilityLabel("Sessions")
            }
            Text(title)
                .font(.headline)
                .foregroundStyle(Color.white)
                .lineLimit(1)
                .truncationMode(.tail)
                .frame(maxWidth: .infinity, alignment: .leading)
            ConnectionDot(phase: phase)
            Button(action: onShowComputers) {
                Image(systemName: "clock")
                    .font(.system(size: 17))
                    .foregroundStyle(Theme.text)
                    .frame(width: 32, height: 32)
            }
            .accessibilityLabel("Computers")
        }
        .padding(.leading, onBack == nil ? 16 : 8)
        .padding(.trailing, 10)
        .padding(.vertical, 6)
        .overlay(alignment: .bottom) {
            Rectangle().fill(Theme.border).frame(height: 1)
        }
    }
}
