import SwiftUI

struct PanelSheet: View {
    let panel: Panel
    let onReply: (String?) -> Void
    @State private var typed = ""
    @State private var contentHeight: CGFloat = 200
    @FocusState private var focused: Bool

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            HStack {
                Text(panel.title)
                    .font(Theme.bodyBold)
                    .foregroundStyle(Theme.foreground)
                    .lineLimit(2)
                Spacer(minLength: 8)
                CloseButton { onReply(nil) }
            }
            .padding(.leading, 16)
            .padding(.trailing, 8)
            .padding(.top, 14)
            .padding(.bottom, 6)
            ScrollView {
                VStack(alignment: .leading, spacing: 8) {
                    if !panel.lines.isEmpty {
                        PanelLines(panel: panel)
                            .padding(.horizontal, 16)
                            .padding(.bottom, 4)
                    }
                    if panel.asksText {
                        field
                    }
                    VStack(spacing: 0) {
                        ForEach(Array(panel.choices.enumerated()), id: \.offset) { _, choice in
                            MenuRow(title: choice) { onReply(choice) }
                        }
                    }
                }
                .onGeometryChange(for: CGFloat.self) { $0.size.height } action: { contentHeight = $0 }
            }
            .scrollBounceBehavior(.basedOnSize)
        }
        .padding(.bottom, 8)
        .presentationDetents([.height(contentHeight + 76), .large])
        .presentationDragIndicator(.visible)
        .presentationBackground(Theme.popover)
        .presentationCornerRadius(14)
        .onAppear { focused = panel.asksText }
    }

    private var field: some View {
        HStack(spacing: 6) {
            TextField("", text: $typed, prompt: Text("Type here").foregroundStyle(Theme.secondary.opacity(0.7)))
                .font(Theme.body)
                .foregroundStyle(Theme.foreground)
                .tint(Theme.orange)
                .focused($focused)
                .submitLabel(.send)
                .onSubmit(send)
            Button(action: send) {
                Image(systemName: "arrow.up")
                    .font(.system(size: 11, weight: .bold))
                    .foregroundStyle(Theme.ivory)
                    .frame(width: 24, height: 24)
                    .background(Theme.clay, in: RoundedRectangle(cornerRadius: Theme.toolRadius))
            }
            .buttonStyle(.plain)
            .accessibilityLabel("Send")
        }
        .padding(.leading, 10)
        .padding(.trailing, 4)
        .padding(.vertical, 4)
        .background(Theme.input, in: RoundedRectangle(cornerRadius: Theme.radiusLarge))
        .overlay(RoundedRectangle(cornerRadius: Theme.radiusLarge).strokeBorder(Theme.inputBorder, lineWidth: 1))
        .padding(.horizontal, 12)
    }

    private func send() {
        onReply(typed)
    }
}
