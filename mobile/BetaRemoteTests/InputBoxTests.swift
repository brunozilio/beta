import XCTest
@testable import BetaRemote

final class InputBoxTests: XCTestCase {
    private func grid(_ lines: [String], dialog: Bool = false) -> TerminalGrid {
        var screen = TerminalScreen(columns: 12, rows: lines.count)
        let color = dialog ? "38;2;215;119;87" : "38;2;140;140;140"
        for (row, line) in lines.enumerated() {
            let framed = line.unicodeScalars.contains { "─│╭╮╰╯".unicodeScalars.contains($0) }
            screen.feed("\u{1b}[\(row + 1);1H\u{1b}[2K" + (framed ? "\u{1b}[\(color)m\(line)\u{1b}[39m" : line))
        }
        return screen.grid
    }

    func testTheBoxSpansItsTwoRules() {
        let grid = grid(["⏺ hi", "", "  ╭──────╮", "  │ ❯ ab │", "  │      │", "  ╰──────╯", "  footer"])
        XCTAssertEqual(InputBox.rows(in: grid), 2...5)
    }

    func testTheLastTwoRulesWin() {
        let grid = grid(["  ──────────", "  / help", "  ╭──────╮", "  │ ❯ /  │", "  ╰──────╯", "  footer"])
        XCTAssertEqual(InputBox.rows(in: grid), 2...4)
    }

    func testDialogFramesAreNotTheInputBox() {
        let grid = grid(["", "  ╭──────╮", "  │ pick │", "  ╰──────╯", "  footer"], dialog: true)
        XCTAssertNil(InputBox.rows(in: grid))
    }

    func testRowsWithTextAreNotRules() {
        let grid = grid(["── a ──", "─────", "x"])
        XCTAssertFalse(InputBox.isRule(row: 0, in: grid))
        XCTAssertTrue(InputBox.isRule(row: 1, in: grid))
        XCTAssertNil(InputBox.rows(in: grid))
    }
}
