import Foundation

struct MarkdownListItem: Equatable, Sendable {
    let marker: String
    let text: String
    let depth: Int
}

enum MarkdownBlock: Equatable, Sendable {
    case heading(level: Int, text: String)
    case paragraph(String)
    case list([MarkdownListItem])
    case code(language: String, text: String)
    case table(header: [String], rows: [[String]])
    case quote(String)
    case rule
}
