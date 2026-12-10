import Foundation

enum TerminalEffect: Equatable, Sendable {
    case copy(String)
}

struct TerminalScreen: Equatable, Sendable {
    private static let carryLimit = 1 << 20
    private(set) var grid: TerminalGrid
    private(set) var synchronizing = false
    private var style = CellStyle()
    private var link: String?
    private var carry: [Unicode.Scalar] = []

    init(columns: Int, rows: Int) {
        grid = TerminalGrid(columns: columns, rows: rows)
    }

    mutating func resize(columns: Int, rows: Int) {
        grid = grid.resized(columns: columns, rows: rows)
    }

    @discardableResult
    mutating func feed(_ text: String) -> [TerminalEffect] {
        let scalars = carry + Array(text.unicodeScalars)
        carry = []
        var effects: [TerminalEffect] = []
        var index = 0
        while index < scalars.count {
            let scalar = scalars[index]
            guard scalar == "\u{1b}" else {
                take(scalar)
                index += 1
                continue
            }
            guard let sequence = EscapeSequence.read(scalars, from: index) else {
                carry = scalars.count - index > Self.carryLimit ? [] : Array(scalars[index...])
                break
            }
            effects += run(sequence.kind)
            index = sequence.end
        }
        return effects
    }

    private mutating func take(_ scalar: Unicode.Scalar) {
        switch scalar.value {
        case 0x0D:
            grid.move(row: grid.cursor.row, column: 0)
        case 0x0A:
            grid.move(row: grid.cursor.row + 1, column: grid.cursor.column)
        case 0x08:
            grid.move(row: grid.cursor.row, column: grid.cursor.column - 1)
        case 0x09:
            grid.move(row: grid.cursor.row, column: (grid.cursor.column / 8 + 1) * 8)
        case 0x00..<0x20, 0x7F..<0xA0:
            break
        default:
            grid.write(scalar, style: style, link: link)
        }
    }

    private mutating func run(_ kind: EscapeSequence.Kind) -> [TerminalEffect] {
        switch kind {
        case .control(let control):
            apply(control)
        case .command(let command):
            return apply(command)
        case .ignored:
            break
        }
        return []
    }

    private mutating func apply(_ control: ControlSequence) {
        let first = control.number(0, default: 1)
        switch (control.marker, control.final) {
        case (nil, "H"), (nil, "f"):
            grid.move(row: first - 1, column: control.number(1, default: 1) - 1)
        case (nil, "K"):
            grid.eraseLine(control.number(0, default: 0))
        case (nil, "J"):
            grid.eraseDisplay(control.number(0, default: 0))
        case (nil, "A"):
            grid.move(row: grid.cursor.row - first, column: grid.cursor.column)
        case (nil, "B"):
            grid.move(row: grid.cursor.row + first, column: grid.cursor.column)
        case (nil, "C"):
            grid.move(row: grid.cursor.row, column: grid.cursor.column + first)
        case (nil, "D"):
            grid.move(row: grid.cursor.row, column: grid.cursor.column - first)
        case (nil, "G"):
            grid.move(row: grid.cursor.row, column: first - 1)
        case (nil, "d"):
            grid.move(row: first - 1, column: grid.cursor.column)
        case (nil, "m"):
            style = SelectGraphicRendition.apply(control.parameters, to: style)
        case ("?", "h"), ("?", "l"):
            let on = control.final == "h"
            for mode in control.parameters {
                switch mode {
                case 25: grid.cursorVisible = on
                case 2026: synchronizing = on
                default: break
                }
            }
        default:
            break
        }
    }

    private mutating func apply(_ command: String) -> [TerminalEffect] {
        let parts = command.split(separator: ";", maxSplits: 2, omittingEmptySubsequences: false).map(String.init)
        switch parts.first {
        case "8" where parts.count == 3:
            link = parts[2].isEmpty ? nil : parts[2]
        case "52" where parts.count == 3:
            if let data = Data(base64Encoded: parts[2]), let text = String(data: data, encoding: .utf8) {
                return [.copy(text)]
            }
        default:
            break
        }
        return []
    }
}
