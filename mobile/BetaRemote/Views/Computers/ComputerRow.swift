import SwiftUI

struct ComputerRow: View {
    let computer: Computer
    let current: Bool

    var body: some View {
        HStack(spacing: 8) {
            Image(systemName: "laptopcomputer")
                .font(.system(size: 13))
                .foregroundStyle(current ? Theme.orange : Theme.secondary)
                .frame(width: 18)
            VStack(alignment: .leading, spacing: 1) {
                Text(computer.name)
                    .font(.system(size: Theme.bodySize, weight: current ? .semibold : .regular))
                    .foregroundStyle(Theme.foreground)
                    .lineLimit(1)
                Text(computer.address)
                    .font(Theme.mono)
                    .foregroundStyle(Theme.secondary)
                    .lineLimit(1)
            }
            Spacer(minLength: 8)
            Text(lastSeen)
                .font(Theme.meta)
                .foregroundStyle(Theme.secondary)
                .opacity(0.7)
                .lineLimit(1)
        }
        .padding(.horizontal, 8)
        .padding(.vertical, 6)
        .contentShape(Rectangle())
    }

    private var lastSeen: String {
        guard let date = computer.lastSeen else { return "Never" }
        return date.formatted(.relative(presentation: .named))
    }
}
