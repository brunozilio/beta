import Foundation

struct CellStyle: Equatable, Hashable, Sendable {
    var foreground: TerminalColor = .standard
    var background: TerminalColor = .standard
    var bold = false
    var dim = false
    var italic = false
    var reverse = false
}

struct Cell: Equatable, Sendable {
    var scalar: Unicode.Scalar = " "
    var style = CellStyle()
    var link: String?

    static let blank = Cell()
}

struct CellPosition: Equatable, Hashable, Sendable {
    var row: Int
    var column: Int
}
