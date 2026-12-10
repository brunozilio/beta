import SwiftUI

struct PromptCard<Content: View>: View {
    @ViewBuilder let content: Content

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            content
        }
        .padding(8)
        .frame(maxWidth: .infinity, alignment: .leading)
        .background(Theme.input, in: RoundedRectangle(cornerRadius: Theme.radiusLarge))
        .overlay(RoundedRectangle(cornerRadius: Theme.radiusLarge).strokeBorder(Theme.inputBorder, lineWidth: 1))
    }
}

struct PromptOption: View {
    let number: Int?
    let title: String
    var focused = false
    let action: () -> Void

    var body: some View {
        Button(action: action) {
            HStack(alignment: .firstTextBaseline, spacing: 4) {
                if let number {
                    Text("\(number)")
                        .opacity(0.6)
                }
                Text(title)
                    .multilineTextAlignment(.leading)
                Spacer(minLength: 0)
            }
            .font(.system(size: Theme.bodySize, weight: focused ? .bold : .medium))
            .foregroundStyle(focused ? Color.white : Theme.foreground)
            .padding(.horizontal, 8)
            .padding(.vertical, 7)
            .background(focused ? Theme.focus : Color.clear, in: RoundedRectangle(cornerRadius: Theme.radiusSmall))
            .overlay {
                if !focused {
                    RoundedRectangle(cornerRadius: Theme.radiusSmall).strokeBorder(Theme.innerBorder, lineWidth: 1)
                }
            }
            .contentShape(Rectangle())
        }
        .buttonStyle(PressedFill())
    }
}

struct PressedFill: ButtonStyle {
    func makeBody(configuration: Configuration) -> some View {
        configuration.label
            .background(configuration.isPressed ? Theme.listHover : Color.clear, in: RoundedRectangle(cornerRadius: Theme.radiusSmall))
    }
}

struct ScrollingBody<Content: View>: View {
    let maxHeight: CGFloat
    @ViewBuilder let content: Content
    @State private var contentHeight: CGFloat = 0

    var body: some View {
        ScrollView {
            content
                .onGeometryChange(for: CGFloat.self) { $0.size.height } action: { contentHeight = $0 }
        }
        .scrollBounceBehavior(.basedOnSize)
        .frame(height: min(contentHeight, maxHeight))
    }
}
