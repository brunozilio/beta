import Foundation

struct TerminalGrid: Equatable, Sendable {
    private(set) var columns: Int
    private(set) var rows: Int
    private var cells: [Cell]
    var cursor = CellPosition(row: 0, column: 0)
    var cursorVisible = true

    init(columns: Int, rows: Int) {
        self.columns = max(columns, 1)
        self.rows = max(rows, 1)
        cells = Array(repeating: .blank, count: self.columns * self.rows)
    }

    subscript(row: Int, column: Int) -> Cell {
        guard contains(row: row, column: column) else { return .blank }
        return cells[row * columns + column]
    }

    func contains(row: Int, column: Int) -> Bool {
        (0..<rows).contains(row) && (0..<columns).contains(column)
    }

    func text(ofRow row: Int) -> String {
        guard (0..<rows).contains(row) else { return "" }
        var text = String.UnicodeScalarView()
        for column in 0..<columns {
            text.append(self[row, column].scalar)
        }
        return String(text)
    }

    func resized(columns: Int, rows: Int) -> TerminalGrid {
        var grid = TerminalGrid(columns: columns, rows: rows)
        for row in 0..<min(rows, self.rows) {
            for column in 0..<min(columns, self.columns) {
                grid.cells[row * grid.columns + column] = self[row, column]
            }
        }
        grid.move(row: cursor.row, column: cursor.column)
        grid.cursorVisible = cursorVisible
        return grid
    }

    mutating func write(_ scalar: Unicode.Scalar, style: CellStyle, link: String?) {
        if contains(row: cursor.row, column: cursor.column) {
            cells[cursor.row * columns + cursor.column] = Cell(scalar: scalar, style: style, link: link)
        }
        cursor.column += 1
    }

    mutating func move(row: Int, column: Int) {
        cursor = CellPosition(row: min(max(row, 0), rows - 1), column: min(max(column, 0), columns))
    }

    mutating func eraseLine(_ mode: Int) {
        guard (0..<rows).contains(cursor.row) else { return }
        let column = min(cursor.column, columns)
        let range: Range<Int>
        switch mode {
        case 1: range = 0..<min(column + 1, columns)
        case 2: range = 0..<columns
        default: range = column..<columns
        }
        clear(row: cursor.row, columns: range)
    }

    mutating func eraseDisplay(_ mode: Int) {
        switch mode {
        case 1:
            for row in 0..<cursor.row {
                clear(row: row, columns: 0..<columns)
            }
            eraseLine(1)
        case 2, 3:
            cells = Array(repeating: .blank, count: columns * rows)
        default:
            eraseLine(0)
            for row in (cursor.row + 1)..<max(rows, cursor.row + 1) {
                clear(row: row, columns: 0..<columns)
            }
        }
    }

    private mutating func clear(row: Int, columns range: Range<Int>) {
        for column in range {
            cells[row * columns + column] = .blank
        }
    }
}
