import SwiftUI

struct ComputerRow: View {
    let computer: Computer
    let current: Bool

    var body: some View {
        HStack(spacing: 12) {
            Image(systemName: "laptopcomputer")
                .font(.system(size: 20))
                .foregroundStyle(current ? Theme.accent : Theme.dim)
                .frame(width: 30)
            VStack(alignment: .leading, spacing: 3) {
                Text(computer.name)
                    .font(Theme.body.weight(.semibold))
                    .foregroundStyle(Color.white)
                    .lineLimit(1)
                Text(computer.address)
                    .font(.footnote.monospaced())
                    .foregroundStyle(Theme.dim)
                Text(lastSeen)
                    .font(.caption)
                    .foregroundStyle(Theme.dim)
            }
            Spacer(minLength: 0)
            if current {
                Image(systemName: "checkmark")
                    .font(.caption.weight(.bold))
                    .foregroundStyle(Theme.accent)
            }
        }
        .padding(.vertical, 4)
        .contentShape(Rectangle())
    }

    private var lastSeen: String {
        guard let date = computer.lastSeen else { return "Never connected" }
        return "Last seen \(date.formatted(.relative(presentation: .named)))"
    }
}
