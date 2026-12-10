import SwiftUI

struct AskCard: View {
    let question: Question
    let maxBodyHeight: CGFloat
    let onReply: ([String]?) -> Void
    @State private var selected: Set<String> = []

    var body: some View {
        PromptCard {
            ScrollingBody(maxHeight: maxBodyHeight) {
                VStack(alignment: .leading, spacing: 12) {
                    MarkdownView(source: question.text)
                    VStack(spacing: 8) {
                        ForEach(question.choices, id: \.label) { choice in
                            ChoiceRow(choice: choice, multi: question.multi, selected: selected.contains(choice.label)) {
                                choose(choice.label)
                            }
                        }
                    }
                }
            }
            HStack(spacing: 8) {
                PromptButton(title: "Dismiss", style: .secondary) { onReply(nil) }
                if question.multi {
                    PromptButton(title: "Send", style: .primary) {
                        onReply(question.choices.map(\.label).filter(selected.contains))
                    }
                    .disabled(selected.isEmpty)
                    .opacity(selected.isEmpty ? 0.5 : 1)
                }
            }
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
            HStack(alignment: .top, spacing: 10) {
                if multi {
                    Image(systemName: selected ? "checkmark.square.fill" : "square")
                        .foregroundStyle(selected ? Theme.accent : Theme.dim)
                        .font(.system(size: 17))
                }
                VStack(alignment: .leading, spacing: 3) {
                    Text(choice.label)
                        .font(Theme.body.weight(.medium))
                        .foregroundStyle(Color.white)
                    if let hint = choice.hint, !hint.isEmpty {
                        Text(hint)
                            .font(Theme.small)
                            .foregroundStyle(Theme.dim)
                    }
                }
                .multilineTextAlignment(.leading)
                Spacer(minLength: 0)
            }
            .padding(10)
            .background(Theme.surface, in: RoundedRectangle(cornerRadius: 10))
            .overlay(RoundedRectangle(cornerRadius: 10).strokeBorder(selected ? Theme.accent : Theme.cardBorder, lineWidth: 1))
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
    }
}
