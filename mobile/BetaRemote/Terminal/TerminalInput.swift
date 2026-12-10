import Foundation

enum TerminalKey: Equatable, Sendable {
    case enter
    case newline
    case backspace
    case escape
    case tab
    case backTab
    case up
    case down
    case left
    case right
    case pageUp
    case pageDown
    case home
    case end
    case interrupt
    case expand

    var bytes: String {
        switch self {
        case .enter: "\r"
        case .newline: "\u{1b}\r"
        case .backspace: "\u{7f}"
        case .escape: "\u{1b}"
        case .tab: "\t"
        case .backTab: "\u{1b}[Z"
        case .up: "\u{1b}[A"
        case .down: "\u{1b}[B"
        case .left: "\u{1b}[D"
        case .right: "\u{1b}[C"
        case .pageUp: "\u{1b}[5~"
        case .pageDown: "\u{1b}[6~"
        case .home: "\u{01}"
        case .end: "\u{05}"
        case .interrupt: "\u{03}"
        case .expand: "\u{0f}"
        }
    }
}

enum MouseAction: Equatable, Sendable {
    case press
    case drag
    case release
}

enum TerminalInput: Equatable, Sendable {
    case text(String)
    case key(TerminalKey)
    case paste(String)
    case mouse(MouseAction, CellPosition)
    case wheel(up: Bool, at: CellPosition)

    static func typed(_ text: String) -> TerminalInput {
        if text == "\n" || text == "\r" {
            return .key(.enter)
        }
        if text.count > 1, text.contains(where: \.isNewline) {
            return .paste(text)
        }
        return .text(text)
    }

    var bytes: String {
        switch self {
        case .text(let text):
            return text
        case .key(let key):
            return key.bytes
        case .paste(let text):
            return "\u{1b}[200~\(text)\u{1b}[201~"
        case .mouse(let action, let cell):
            let code = action == .drag ? 32 : 0
            let final = action == .release ? "m" : "M"
            return "\u{1b}[<\(code);\(cell.column + 1);\(cell.row + 1)\(final)"
        case .wheel(let up, let cell):
            return "\u{1b}[<\(up ? 64 : 65);\(cell.column + 1);\(cell.row + 1)M"
        }
    }
}
