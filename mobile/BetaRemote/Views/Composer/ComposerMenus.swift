import SwiftUI

struct PlusMenu: View {
    let onMention: () -> Void

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            MenuRow(symbol: "doc.text", title: "Mention file", action: onMention)
        }
    }
}

struct ModelMenu: View {
    let context: ComposerContext
    let onCommand: (String) -> Void

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            MenuHeading(text: "Select a model")
            if context.models.isEmpty {
                Text("This session lists no models.")
                    .font(Theme.secondaryText)
                    .foregroundStyle(Theme.secondary)
                    .padding(.horizontal, 16)
                    .padding(.vertical, 6)
            }
            ScrollView {
                VStack(spacing: 0) {
                    ForEach(context.models, id: \.name) { entry in
                        MenuRow(
                            title: ModelName.display(entry.name),
                            detail: entry.description.isEmpty ? entry.name : entry.description,
                            checked: isCurrent(entry.name)
                        ) {
                            onCommand("/model \(entry.name)")
                        }
                    }
                }
            }
            .scrollBounceBehavior(.basedOnSize)
            .frame(maxHeight: 330)
            if !context.efforts.isEmpty {
                MenuSeparator()
                EffortRow(levels: context.efforts, current: context.effort) { onCommand("/effort \($0)") }
            }
        }
    }

    private func isCurrent(_ name: String) -> Bool {
        name == context.model || ModelName.display(name) == ModelName.display(context.model)
    }
}

struct ModeMenu: View {
    let context: ComposerContext
    let onMode: (String) -> Void
    let onCommand: (String) -> Void

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            MenuHeading(text: "Mode")
            ForEach(context.modes, id: \.self) { mode in
                MenuRow(
                    symbol: ModeName.symbol(mode),
                    title: ModeName.display(mode),
                    detail: context.modeDescription(mode),
                    checked: mode == context.mode
                ) {
                    onMode(mode)
                }
            }
            if !context.efforts.isEmpty {
                MenuSeparator()
                EffortRow(levels: context.efforts, current: context.effort) { onCommand("/effort \($0)") }
            }
        }
    }
}

struct AgentCard: View {
    let context: ComposerContext

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            HStack(spacing: 6) {
                Circle()
                    .fill(context.busy ? Theme.statusBusy : Theme.secondary)
                    .frame(width: 6, height: 6)
                Text(context.title)
                    .font(Theme.bodyBold)
                    .foregroundStyle(Theme.foreground)
                    .lineLimit(1)
            }
            Text(summary)
                .font(Theme.meta)
                .foregroundStyle(Theme.secondary)
            VStack(alignment: .leading, spacing: 1) {
                Text(context.agents == 1 ? "1 agent" : "\(context.agents) agents")
                    .font(Theme.body)
                    .foregroundStyle(Theme.foreground)
                Text("\(context.runningAgents) working")
                    .font(Theme.meta)
                    .foregroundStyle(Theme.secondary)
            }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .padding(.horizontal, 14)
        .padding(.vertical, 8)
    }

    private var summary: String {
        let state = context.busy ? "Working" : "Idle"
        let model = context.model.isEmpty ? [] : [ModelName.display(context.model)]
        return ([state] + model + ["\(context.context)% of context used"]).joined(separator: " · ")
    }
}
