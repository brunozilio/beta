import SwiftUI

struct CommandPalette: View {
    let text: String
    let suggestions: [SlashCompletion.Suggestion]
    let onPick: (SlashCompletion.Suggestion) -> Void

    private let rowHeight: CGFloat = 30
    private let visibleRows = 8

    private var filter: String {
        String(text.dropFirst())
    }

    private var section: String {
        if case .argument(let command, _) = suggestions.first {
            return "/\(command)"
        }
        return "Commands"
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            HStack(spacing: 6) {
                Image(systemName: "magnifyingglass")
                    .font(.system(size: 10))
                Text(filter.isEmpty ? "Filter commands…" : filter)
                    .foregroundStyle(filter.isEmpty ? Theme.secondary.opacity(0.7) : Theme.foreground)
                    .lineLimit(1)
                    .truncationMode(.head)
            }
            .font(Theme.secondaryText)
            .foregroundStyle(Theme.secondary.opacity(0.7))
            .padding(.horizontal, 12)
            .frame(height: 30)
            MenuSeparator().padding(.vertical, -4)
            if suggestions.isEmpty {
                Text("No matching commands")
                    .font(Theme.secondaryText)
                    .foregroundStyle(Theme.secondary)
                    .padding(.horizontal, 12)
                    .frame(height: rowHeight)
            } else {
                MenuHeading(text: section)
                ScrollView {
                    VStack(spacing: 0) {
                        ForEach(Array(suggestions.enumerated()), id: \.offset) { _, suggestion in
                            row(suggestion)
                        }
                    }
                }
                .scrollBounceBehavior(.basedOnSize)
                .frame(height: rowHeight * CGFloat(min(suggestions.count, visibleRows)))
            }
            MenuSeparator().padding(.bottom, -4)
            HStack {
                Text("Beta Remote")
                Spacer()
                Text(Self.version)
            }
            .font(.system(size: Theme.scaled(10)))
            .foregroundStyle(Theme.secondary.opacity(0.7))
            .padding(.horizontal, 12)
            .frame(height: 24)
        }
        .background(Theme.popover, in: RoundedRectangle(cornerRadius: Theme.radiusMedium))
        .overlay(RoundedRectangle(cornerRadius: Theme.radiusMedium).strokeBorder(Theme.inputBorder, lineWidth: 0.5))
        .shadow(color: .black.opacity(0.35), radius: 10, y: 3)
    }

    private func row(_ suggestion: SlashCompletion.Suggestion) -> some View {
        Button {
            onPick(suggestion)
        } label: {
            HStack(spacing: 8) {
                Text(title(of: suggestion))
                    .foregroundStyle(Theme.foreground)
                    .lineLimit(1)
                    .layoutPriority(1)
                Text(suggestion.entry.description)
                    .foregroundStyle(Theme.secondary)
                    .lineLimit(1)
                Spacer(minLength: 0)
            }
            .font(Theme.body)
            .padding(.horizontal, 12)
            .frame(height: rowHeight)
            .contentShape(Rectangle())
        }
        .buttonStyle(PressedFill())
        .padding(.horizontal, 4)
    }

    private func title(of suggestion: SlashCompletion.Suggestion) -> String {
        switch suggestion {
        case .command(let entry): "/\(entry.name)"
        case .argument(_, let entry): entry.name
        }
    }

    private static var version: String {
        let short = Bundle.main.object(forInfoDictionaryKey: "CFBundleShortVersionString") as? String ?? ""
        return short.isEmpty ? "" : "v\(short)"
    }
}
