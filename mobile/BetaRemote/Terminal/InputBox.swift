import Foundation

enum InputBox {
    static func tapToType(in grid: TerminalGrid) -> ClosedRange<Int>? {
        guard grid.rows > 0 else { return nil }
        let all = 0...(grid.rows - 1)
        guard dialogShown(in: grid) else { return all }
        let footer = text(row: grid.rows - 1, in: grid)
        if footer.contains("type your answer") {
            return all
        }
        if footer.contains("type to search"), let row = all.first(where: { text(row: $0, in: grid).contains("Search:") }) {
            return row...row
        }
        return nil
    }

    static func dialogShown(in grid: TerminalGrid) -> Bool {
        guard grid.rows >= 2 else { return false }
        let row = grid.rows - 2
        let corner = (0..<grid.columns).lazy.map { grid[row, $0] }.first { $0.scalar != " " }
        guard let corner else { return false }
        return corner.scalar == "╰" && TerminalPalette.isAccent(corner.style.foreground)
    }

    private static func text(row: Int, in grid: TerminalGrid) -> String {
        var scalars = String.UnicodeScalarView()
        scalars.append(contentsOf: (0..<grid.columns).map { grid[row, $0].scalar })
        return String(scalars)
    }
}
