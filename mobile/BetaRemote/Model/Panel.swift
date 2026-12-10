import Foundation

struct Panel: Equatable, Identifiable, Sendable {
    let id: Int
    let title: String
    let lines: [String]
    let choices: [String]
    let asksText: Bool

    init(id: Int, title: String, lines: [String] = [], choices: [String] = [], asksText: Bool = false) {
        self.id = id
        self.title = title
        self.lines = lines
        self.choices = choices
        self.asksText = asksText
    }

    var isNote: Bool { id == 0 }

    var looksTabular: Bool {
        lines.contains { $0.contains("  ") || $0.contains("│") || $0.contains("─") || $0.contains("\t") }
    }
}

extension Panel: Decodable {
    private enum Key: String, CodingKey {
        case id, title, lines, choices, input
    }

    init(from decoder: Decoder) throws {
        let container = try decoder.container(keyedBy: Key.self)
        id = try container.decode(Int.self, forKey: .id)
        title = try container.decodeIfPresent(String.self, forKey: .title) ?? ""
        lines = try container.decodeIfPresent([String].self, forKey: .lines) ?? []
        choices = try container.decodeIfPresent([String].self, forKey: .choices) ?? []
        asksText = try container.decodeIfPresent(String.self, forKey: .input) == "text"
    }
}
