import SwiftUI

struct PanelNote: View {
    let panel: Panel
    let onDismiss: () -> Void

    private var short: Bool {
        panel.lines.count <= 1
    }

    var body: some View {
        Group {
            if short {
                Banner(text: ([panel.title] + panel.lines).filter { !$0.isEmpty }.joined(separator: " · "), onDismiss: onDismiss)
                    .task(id: panel) {
                        try? await Task.sleep(for: .seconds(6))
                        if !Task.isCancelled {
                            onDismiss()
                        }
                    }
            } else {
                card
            }
        }
    }

    private var card: some View {
        VStack(alignment: .leading, spacing: 4) {
            HStack {
                Text(panel.title)
                    .font(Theme.bodyBold)
                    .foregroundStyle(Theme.foreground)
                Spacer()
                CloseButton(action: onDismiss)
            }
            ScrollView {
                PanelLines(panel: panel)
            }
            .scrollBounceBehavior(.basedOnSize)
            .frame(maxHeight: 220)
        }
        .padding(.leading, 10)
        .padding(.trailing, 4)
        .padding(.vertical, 6)
        .background(Theme.popover, in: RoundedRectangle(cornerRadius: Theme.radiusLarge))
        .overlay(RoundedRectangle(cornerRadius: Theme.radiusLarge).strokeBorder(Theme.inputBorder, lineWidth: 0.5))
    }
}

struct PanelLines: View {
    let panel: Panel

    var body: some View {
        VStack(alignment: .leading, spacing: 2) {
            ForEach(Array(panel.lines.enumerated()), id: \.offset) { _, line in
                Text(line.isEmpty ? " " : line)
                    .font(panel.looksTabular ? Theme.mono : Theme.secondaryText)
                    .foregroundStyle(Theme.foreground.opacity(0.9))
                    .fixedSize(horizontal: false, vertical: true)
            }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .textSelection(.enabled)
    }
}
