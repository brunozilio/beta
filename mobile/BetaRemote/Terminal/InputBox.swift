import Foundation

enum InputBox {
    static let reach = 14
    private static let frame: Set<Unicode.Scalar> = ["─", "╭", "╮", "╰", "╯", "┌", "┐", "└", "┘"]

    static func rows(in grid: TerminalGrid) -> ClosedRange<Int>? {
        let bottom = grid.rows - 1
        let top = max(grid.rows - reach, 0)
        let rules = (top...bottom).reversed().filter { isRule(row: $0, in: grid) }
        guard rules.count >= 2 else { return nil }
        let lower = rules[0]
        let upper = rules[1]
        return upper...lower
    }

    static func isRule(row: Int, in grid: TerminalGrid) -> Bool {
        var dashes = 0
        var seen = false
        for column in 0..<grid.columns {
            let cell = grid[row, column]
            if cell.scalar == " " {
                continue
            }
            guard frame.contains(cell.scalar), !TerminalPalette.isAccent(cell.style.foreground) else { return false }
            seen = true
            if cell.scalar == "─" {
                dashes += 1
            }
        }
        return seen && dashes >= 3
    }
}
