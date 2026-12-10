import Foundation

struct MenuEntry: Decodable, Equatable, Sendable {
    let name: String
    let description: String

    init(name: String, description: String) {
        self.name = name
        self.description = description
    }

    private enum Key: String, CodingKey {
        case name, description
    }

    init(from decoder: Decoder) throws {
        let container = try decoder.container(keyedBy: Key.self)
        name = try container.decode(String.self, forKey: .name)
        description = try container.decodeIfPresent(String.self, forKey: .description) ?? ""
    }
}

struct MenuArguments: Decodable, Equatable, Sendable {
    let command: String
    let entries: [MenuEntry]
}

struct SlashMenu: Equatable, Sendable {
    var commands: [MenuEntry] = []
    var arguments: [MenuArguments] = []

    func entries(for command: String) -> [MenuEntry] {
        let wanted = SlashMenu.bare(command)
        return arguments.first { SlashMenu.bare($0.command) == wanted }?.entries ?? []
    }

    static func bare(_ name: String) -> String {
        name.hasPrefix("/") ? String(name.dropFirst()) : name
    }
}

extension SlashMenu: Decodable {
    private enum Key: String, CodingKey {
        case commands, arguments
    }

    init(from decoder: Decoder) throws {
        let container = try decoder.container(keyedBy: Key.self)
        commands = try container.decodeIfPresent([MenuEntry].self, forKey: .commands) ?? []
        arguments = try container.decodeIfPresent([MenuArguments].self, forKey: .arguments) ?? []
    }
}
