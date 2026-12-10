import SwiftUI

struct Composer: View {
    @Binding var text: String
    let context: ComposerContext
    let onSend: () -> Void
    let onInterrupt: () -> Void
    let onCommand: (String) -> Void
    let onMode: (String) -> Void
    @Environment(\.demoScene) private var demoScene
    @FocusState private var focused: Bool
    @State private var open: ComposerPopover?

    private var isEmpty: Bool {
        text.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty
    }

    private var showsStop: Bool {
        context.busy && isEmpty
    }

    private var suggestions: [SlashCompletion.Suggestion] {
        SlashCompletion.suggestions(for: text, in: context.menu)
    }

    private var showsPalette: Bool {
        !suggestions.isEmpty || (text.hasPrefix("/") && !text.contains(" ") && !text.contains("\n"))
    }

    private var border: Color {
        if context.busy { return Theme.busyBorder }
        return focused ? Theme.secondary.opacity(0.55) : Theme.inputBorder
    }

    var body: some View {
        VStack(spacing: 6) {
            if showsPalette {
                CommandPalette(text: text, suggestions: suggestions, onPick: pick)
                    .transition(.opacity)
            }
            box
        }
        .animation(.snappy(duration: 0.15), value: showsPalette)
        .onAppear(perform: stage)
    }

    private var box: some View {
        VStack(spacing: 0) {
            field
            ComposerToolbar(
                context: context,
                open: $open,
                showsStop: showsStop,
                canSend: !isEmpty,
                onSlash: slash,
                onMention: mention,
                onCommand: command,
                onMode: mode,
                onAction: act
            )
        }
        .background(Theme.input, in: RoundedRectangle(cornerRadius: Theme.radiusLarge))
        .overlay(RoundedRectangle(cornerRadius: Theme.radiusLarge).strokeBorder(border, lineWidth: 1))
        .shadow(color: .black.opacity(0.25), radius: 6, y: 2)
    }

    private var field: some View {
        let mentioned = !Mentions.ranges(in: text).isEmpty
        return ZStack(alignment: .topLeading) {
            if mentioned {
                Text(highlighted)
                    .font(Theme.body)
                    .lineSpacing(Theme.lineSpacing)
                    .frame(maxWidth: .infinity, alignment: .leading)
                    .allowsHitTesting(false)
                    .accessibilityHidden(true)
            }
            TextField("Message", text: $text, prompt: Text(context.busy ? "Queue another message…" : "Message beta…").foregroundStyle(Theme.secondary.opacity(0.8)), axis: .vertical)
                .lineLimit(1...8)
                .font(Theme.body)
                .lineSpacing(Theme.lineSpacing)
                .foregroundStyle(mentioned ? Color.clear : Theme.foreground)
                .tint(Theme.orange)
                .focused($focused)
        }
        .padding(.horizontal, 10)
        .padding(.top, 9)
        .padding(.bottom, 7)
    }

    private var highlighted: AttributedString {
        var styled = AttributedString(text)
        styled.foregroundColor = Theme.foreground
        for range in Mentions.ranges(in: text) {
            let start = text.distance(from: text.startIndex, to: range.lowerBound)
            let length = text.distance(from: range.lowerBound, to: range.upperBound)
            let lower = styled.characters.index(styled.startIndex, offsetBy: start)
            let upper = styled.characters.index(lower, offsetBy: length)
            styled[lower..<upper].foregroundColor = Theme.link
        }
        return styled
    }

    private func stage() {
        switch demoScene {
        case .palette: text = "/"
        case .mention: text = "@crates/remote/src/link/mod.rs split the requests out"
        case .models: open = .model
        case .modes: open = .mode
        case .agents: open = .agents
        case .plus: open = .plus
        case .chat: break
        }
    }

    private func slash() {
        if !text.hasPrefix("/") {
            text = "/"
        }
        focused = true
    }

    private func mention() {
        open = nil
        text = Mentions.inserting(into: text)
        focused = true
    }

    private func pick(_ suggestion: SlashCompletion.Suggestion) {
        text = suggestion.completedText
        if suggestion.sendsAtOnce {
            onSend()
        } else {
            focused = true
        }
    }

    private func command(_ line: String) {
        open = nil
        onCommand(line)
    }

    private func mode(_ name: String) {
        open = nil
        onMode(name)
    }

    private func act() {
        if showsStop {
            onInterrupt()
        } else {
            onSend()
        }
    }
}
