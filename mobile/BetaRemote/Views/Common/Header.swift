import SwiftUI

struct Header<Actions: View>: View {
    let title: String
    let phase: Connection.Phase
    @ViewBuilder let actions: Actions

    var body: some View {
        HStack(spacing: 4) {
            Text(title)
                .font(.system(size: Theme.scaled(15), weight: .semibold))
                .foregroundStyle(Theme.foreground)
                .lineLimit(1)
                .truncationMode(.tail)
            ConnectionDot(phase: phase)
                .padding(.leading, 6)
            Spacer(minLength: 12)
            actions
        }
        .padding(.leading, 16)
        .padding(.trailing, 8)
        .frame(minHeight: 52)
        .background(Theme.page)
        .overlay(alignment: .bottom) {
            Rectangle().fill(Theme.line).frame(height: 1)
        }
    }
}

struct HeaderButton: View {
    let symbol: String
    let label: String
    let action: () -> Void

    var body: some View {
        Button(action: action) {
            Image(systemName: symbol)
                .font(.system(size: 16, weight: .regular))
                .foregroundStyle(Theme.foreground)
                .frame(width: 36, height: 36)
                .background(Circle().fill(Theme.input))
                .frame(width: 44, height: 44)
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
