import SwiftUI

struct AskCard: View {
    let question: Question
    let maxBodyHeight: CGFloat
    let onReply: ([String]?) -> Void
    @State private var selected: Set<String> = []

    var body: some View {
        PromptCard {
            ScrollingBody(maxHeight: maxBodyHeight) {
                VStack(alignment: .leading, spacing: 8) {
                    Text(InlineMarkdown.render(question.text, size: Theme.bodySize * 1.05))
                        .font(.system(size: Theme.bodySize * 1.05, weight: .bold))
                        .foregroundStyle(Theme.foreground)
                        .fixedSize(horizontal: false, vertical: true)
                    VStack(spacing: 6) {
                        ForEach(question.choices, id: \.label) { choice in
                            ChoiceRow(choice: choice, multi: question.multi, selected: selected.contains(choice.label)) {
                                choose(choice.label)
                            }
                        }
                    }
                }
            }
            VStack(spacing: 4) {
                if question.multi {
                    PromptOption(number: nil, title: selected.isEmpty ? "Pick at least one" : "Send", focused: !selected.isEmpty) {
                        if !selected.isEmpty {
                            onReply(question.choices.map(\.label).filter(selected.contains))
                        }
                    }
                }
                PromptOption(number: nil, title: "Dismiss") { onReply(nil) }
            }
            .padding(.top, 8)
        }
    }

    private func choose(_ label: String) {
        guard question.multi else {
            onReply([label])
            return
        }
        if selected.contains(label) {
            selected.remove(label)
        } else {
            selected.insert(label)
        }
    }
}

private struct ChoiceRow: View {
    let choice: Choice
    let multi: Bool
    let selected: Bool
    let action: () -> Void

    var body: some View {
        Button(action: action) {
            HStack(alignment: .top, spacing: 8) {
                if multi {
                    Image(systemName: selected ? "checkmark.square.fill" : "square")
                        .font(.system(size: 14))
                        .foregroundStyle(selected ? Theme.activeBorder : Theme.secondary)
                }
                VStack(alignment: .leading, spacing: 2) {
                    Text(choice.label)
                        .font(.system(size: Theme.bodySize, weight: .medium))
                        .foregroundStyle(Theme.foreground)
                    if let hint = choice.hint, !hint.isEmpty {
                        Text(hint)
                            .font(Theme.secondaryText)
                            .foregroundStyle(Theme.secondary)
                    }
                }
                .multilineTextAlignment(.leading)
                Spacer(minLength: 0)
            }
            .padding(8)
            .background(selected ? Theme.listHover : Theme.editor, in: RoundedRectangle(cornerRadius: Theme.radiusSmall))
            .overlay(RoundedRectangle(cornerRadius: Theme.radiusSmall).strokeBorder(selected ? Theme.activeBorder : Theme.inputBorder, lineWidth: 1))
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
    }
}
