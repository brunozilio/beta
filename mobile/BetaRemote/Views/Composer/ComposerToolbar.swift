import SwiftUI

struct ComposerToolbar: View {
    let context: ComposerContext
    @Binding var open: ComposerPopover?
    let showsStop: Bool
    let canSend: Bool
    let onSlash: () -> Void
    let onMention: () -> Void
    let onCommand: (String) -> Void
    let onMode: (String) -> Void
    let onAction: () -> Void

    var body: some View {
        HStack(spacing: 0) {
            ToolbarIcon(symbol: "plus", label: "Add") { open = .plus }
                .popover(isPresented: shown(.plus), arrowEdge: .bottom) {
                    PlusMenu(onMention: onMention).popoverStyle(width: 200)
                }
            slashButton
            ViewThatFits(in: .horizontal) {
                status(full: true)
                status(full: false)
            }
            Spacer(minLength: 4)
            if !context.mode.isEmpty {
                modeChip
            }
            actionButton
                .padding(.leading, 4)
        }
        .padding(.horizontal, 4)
        .padding(.vertical, 4)
    }

    private func status(full: Bool) -> some View {
        HStack(spacing: 4) {
            ContextRing(percent: context.context, showsText: full)
                .padding(.horizontal, 4)
            if context.agents > 0 {
                Button { open = .agents } label: {
                    Pill(text: context.agents == 1 ? "1 agent" : "\(context.agents) agents") {
                        Circle()
                            .fill(context.runningAgents > 0 ? Theme.statusBusy : Theme.secondary)
                            .frame(width: 5, height: 5)
                    }
                }
                .buttonStyle(.plain)
                .popover(isPresented: shown(.agents), arrowEdge: .bottom) {
                    AgentCard(context: context).popoverStyle(width: 270)
                }
            }
            if !context.model.isEmpty {
                Button { open = .model } label: {
                    Pill(text: ModelName.display(context.model), suffix: context.effort.isEmpty || !full ? nil : EffortName.display(context.effort))
                }
                .buttonStyle(.plain)
                .accessibilityLabel("Model \(ModelName.display(context.model))")
                .popover(isPresented: shown(.model), arrowEdge: .bottom) {
                    ModelMenu(context: context, onCommand: onCommand).popoverStyle()
                }
            }
        }
    }

    private var modeChip: some View {
        Button { open = .mode } label: {
            HStack(spacing: 3) {
                Image(systemName: ModeName.symbol(context.mode))
                    .font(.system(size: 11))
                Text(ModeName.display(context.mode))
                    .font(Theme.meta)
                    .lineLimit(1)
            }
            .foregroundStyle(Theme.secondary)
            .fixedSize()
            .padding(.horizontal, 5)
            .frame(minHeight: 26)
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .accessibilityLabel("Permission mode \(ModeName.display(context.mode))")
        .popover(isPresented: shown(.mode), arrowEdge: .bottom) {
            ModeMenu(context: context, onMode: onMode, onCommand: onCommand).popoverStyle()
        }
    }

    private var slashButton: some View {
        Button(action: onSlash) {
            Text("/")
                .font(.system(size: 10, weight: .semibold, design: .monospaced))
                .foregroundStyle(Theme.secondary)
                .frame(width: 14, height: 14)
                .overlay(RoundedRectangle(cornerRadius: 3).strokeBorder(Theme.secondary, lineWidth: 1))
                .frame(width: 26, height: 26)
                .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .accessibilityLabel("Commands")
    }

    private var actionButton: some View {
        Button(action: onAction) {
            ZStack {
                RoundedRectangle(cornerRadius: Theme.toolRadius)
                    .fill(showsStop ? Theme.stop : Theme.clay.opacity(canSend ? 1 : 0.45))
                if showsStop {
                    RoundedRectangle(cornerRadius: 1.5).fill(Color.white).frame(width: 8, height: 8)
                } else {
                    Image(systemName: "arrow.up")
                        .font(.system(size: 11, weight: .bold))
                        .foregroundStyle(Theme.ivory.opacity(canSend ? 1 : 0.6))
                }
            }
            .frame(width: 24, height: 24)
            .frame(width: 28, height: 28)
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .disabled(!showsStop && !canSend)
        .accessibilityLabel(showsStop ? "Stop" : "Send")
    }

    private func shown(_ popover: ComposerPopover) -> Binding<Bool> {
        Binding(get: { open == popover }, set: { if !$0, open == popover { open = nil } })
    }
}

struct ToolbarIcon: View {
    let symbol: String
    let label: String
    let action: () -> Void

    var body: some View {
        Button(action: action) {
            Image(systemName: symbol)
                .font(.system(size: 13))
                .foregroundStyle(Theme.secondary)
                .frame(width: 26, height: 26)
                .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .accessibilityLabel(label)
    }
}

struct ContextRing: View {
    let percent: Int
    var showsText = true

    var body: some View {
        HStack(spacing: 4) {
            ZStack {
                Circle().stroke(Theme.inputBorder, lineWidth: 2)
                Circle()
                    .trim(from: 0, to: CGFloat(min(max(percent, 0), 100)) / 100)
                    .stroke(Theme.orange, style: StrokeStyle(lineWidth: 2, lineCap: .round))
                    .rotationEffect(.degrees(-90))
            }
            .frame(width: 12, height: 12)
            if showsText {
                Text("\(percent)%")
                    .font(Theme.meta)
                    .foregroundStyle(Theme.secondary)
                    .fixedSize()
            }
        }
        .frame(minHeight: 26)
        .accessibilityElement(children: .ignore)
        .accessibilityLabel("Context used \(percent)%")
    }
}
