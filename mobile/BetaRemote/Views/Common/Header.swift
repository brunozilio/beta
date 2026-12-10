import SwiftUI

struct Header<Actions: View>: View {
    let title: String
    let phase: Connection.Phase
    @ViewBuilder let actions: Actions

    var body: some View {
        HStack(spacing: 2) {
            Text(title)
                .font(Theme.title)
                .foregroundStyle(Theme.foreground)
                .lineLimit(1)
                .truncationMode(.tail)
            ConnectionDot(phase: phase)
                .padding(.leading, 6)
            Spacer(minLength: 12)
            actions
        }
        .padding(.leading, 12)
        .padding(.trailing, 6)
        .frame(minHeight: 40)
        .background(Theme.page)
    }
}

struct HeaderButton: View {
    let symbol: String
    let label: String
    let action: () -> Void

    var body: some View {
        Button(action: action) {
            Image(systemName: symbol)
                .font(.system(size: 14, weight: .regular))
                .foregroundStyle(Theme.secondary)
                .frame(width: 30, height: 32)
                .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .accessibilityLabel(label)
    }
}

struct DiffCounter: View {
    let count: DiffCount

    var body: some View {
        HStack(spacing: 3) {
            Text("+\(count.added)").foregroundStyle(Theme.added)
            Text("−\(count.removed)").foregroundStyle(Theme.removed)
        }
        .font(.system(size: Theme.scaled(11), weight: .medium).monospacedDigit())
        .padding(.trailing, 6)
        .accessibilityElement(children: .ignore)
        .accessibilityLabel("\(count.added) lines added, \(count.removed) removed")
    }
}
