import Foundation

enum SlashCompletion {
    enum Suggestion: Equatable, Sendable {
        case command(MenuEntry)
        case argument(command: String, entry: MenuEntry)

        var entry: MenuEntry {
            switch self {
            case .command(let entry): entry
            case .argument(_, let entry): entry
            }
        }

        var completedText: String {
            switch self {
            case .command(let entry): "/\(SlashMenu.bare(entry.name)) "
            case .argument(let command, let entry): "/\(SlashMenu.bare(command)) \(entry.name)"
            }
        }

        var sendsAtOnce: Bool {
            if case .argument = self { return true }
            return false
        }
    }

    static func suggestions(for text: String, in menu: SlashMenu) -> [Suggestion] {
        guard text.hasPrefix("/"), !text.contains("\n") else { return [] }
        let body = text.dropFirst()
        guard let space = body.firstIndex(of: " ") else {
            return ranked(menu.commands, matching: String(body)) { SlashMenu.bare($0.name) }.map(Suggestion.command)
        }
        let command = String(body[..<space])
        let rest = body[body.index(after: space)...].trimmingCharacters(in: .whitespaces)
        return ranked(menu.entries(for: command), matching: rest, key: \.name).map { .argument(command: command, entry: $0) }
    }

    private static func ranked(_ entries: [MenuEntry], matching typed: String, key: (MenuEntry) -> String) -> [MenuEntry] {
        let query = typed.lowercased()
        guard !query.isEmpty else { return entries }
        let starting = entries.filter { key($0).lowercased().hasPrefix(query) }
        let containing = entries.filter { !key($0).lowercased().hasPrefix(query) && key($0).lowercased().contains(query) }
        return starting + containing
    }
}
