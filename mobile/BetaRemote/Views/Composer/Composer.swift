import SwiftUI

struct Composer: View {
    @Binding var text: String
    let busy: Bool
    let model: String
    let context: Int
    let onSend: () -> Void
    let onInterrupt: () -> Void
    @FocusState private var focused: Bool
    @State private var showingCommands = false

    private var isEmpty: Bool {
        text.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty
    }

    private var showsStop: Bool {
        busy && isEmpty
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 10) {
            TextField("Message", text: $text, prompt: Text(busy ? "Queue another message…" : "Message beta…").foregroundStyle(Theme.dim), axis: .vertical)
                .lineLimit(1...6)
                .font(Theme.body)
                .foregroundStyle(Theme.text)
                .focused($focused)
            HStack(spacing: 6) {
                slashButton
                ViewThatFits(in: .horizontal) {
                    HStack(spacing: 6) {
                        Pill(text: "Remote Control", fill: Theme.indigo)
                        modelPill
                        Pill(text: "\(context)%")
                    }
                    HStack(spacing: 6) {
                        Pill(text: "Remote Control", fill: Theme.indigo)
                        Pill(text: "\(context)%")
                    }
                    Pill(text: "\(context)%")
                }
                Spacer(minLength: 4)
                actionButton
            }
        }
        .padding(.horizontal, 12)
        .padding(.top, 12)
        .padding(.bottom, 9)
        .background(Theme.raised, in: RoundedRectangle(cornerRadius: 14))
        .overlay(RoundedRectangle(cornerRadius: 14).strokeBorder(Theme.accent, lineWidth: 1.5))
        .contentShape(Rectangle())
        .onTapGesture { focused = true }
    }

    @ViewBuilder
    private var modelPill: some View {
        if !model.isEmpty {
            Pill(text: ModelName.display(model))
        }
    }

    private var slashButton: some View {
        Button {
            if text.isEmpty {
                text = "/"
            }
            showingCommands = true
        } label: {
            Text("/")
                .font(.system(.callout, design: .monospaced).weight(.semibold))
                .foregroundStyle(Theme.text)
                .frame(width: 26, height: 24)
                .overlay(RoundedRectangle(cornerRadius: 6).strokeBorder(Theme.cardBorder, lineWidth: 1))
        }
        .accessibilityLabel("Commands")
        .popover(isPresented: $showingCommands, arrowEdge: .bottom) {
            CommandMenu { command in
                text = command + " "
                showingCommands = false
                focused = true
            }
            .presentationCompactAdaptation(.popover)
        }
    }

    private var actionButton: some View {
        Button {
            if showsStop {
                onInterrupt()
            } else {
                onSend()
            }
        } label: {
            ZStack {
                RoundedRectangle(cornerRadius: 7)
                    .fill(Theme.accent.opacity(showsStop || !isEmpty ? 1 : 0.35))
                if showsStop {
                    RoundedRectangle(cornerRadius: 2).fill(Color.white).frame(width: 10, height: 10)
                } else {
                    Image(systemName: "arrow.up")
                        .font(.system(size: 14, weight: .bold))
                        .foregroundStyle(Color.white.opacity(isEmpty ? 0.6 : 1))
                }
            }
            .frame(width: 30, height: 30)
        }
        .disabled(!showsStop && isEmpty)
        .accessibilityLabel(showsStop ? "Stop" : "Send")
    }
}
