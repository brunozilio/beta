import XCTest
@testable import BetaRemote

final class InputBoxTests: XCTestCase {
    private func grid(_ lines: [String], dialog: Bool = false) -> TerminalGrid {
        var screen = TerminalScreen(columns: 30, rows: lines.count)
        let color = dialog ? "38;2;215;119;87" : "38;2;140;140;140"
        for (row, line) in lines.enumerated() {
            let framed = line.unicodeScalars.contains { "─│╭╮╰╯".unicodeScalars.contains($0) }
            screen.feed("\u{1b}[\(row + 1);1H\u{1b}[2K" + (framed ? "\u{1b}[\(color)m\(line)\u{1b}[39m" : line))
        }
        return screen.grid
    }

    func testAnyTapTypesWhileTheInputBoxShows() {
        let grid = grid(["⏺ hi", "", "  ╭──────╮", "  │ ❯ ab │", "  ╰──────╯", "  footer"])
        XCTAssertEqual(InputBox.tapToType(in: grid), 0...5)
        XCTAssertFalse(InputBox.dialogShown(in: grid))
    }

    func testAnAccentBoxInTheConversationIsNoDialog() {
        let grid = grid(["  ╭──────╮", "  │ beta │", "  ╰──────╯", "", "  footer"], dialog: true)
        XCTAssertFalse(InputBox.dialogShown(in: grid))
        XCTAssertEqual(InputBox.tapToType(in: grid), 0...4)
    }

    func testTapsOnAChoiceDialogPickInsteadOfTyping() {
        let grid = grid(["", "  ╭──────╮", "  │ pick │", "  ╰──────╯", "  enter to select"], dialog: true)
        XCTAssertTrue(InputBox.dialogShown(in: grid))
        XCTAssertNil(InputBox.tapToType(in: grid))
    }

    func testADialogWaitingForAnAnswerOpensTheKeyboardAnywhere() {
        let grid = grid(["", "  ╭──────╮", "  │ name │", "  ╰──────╯", "  type your answer"], dialog: true)
        XCTAssertEqual(InputBox.tapToType(in: grid), 0...4)
    }

    func testASearchableDialogTypesOnlyOnItsSearchRow() {
        let grid = grid(["  ╭──────╮", "  │ Search: │", "  │ a    │", "  ╰──────╯", "  type to search"], dialog: true)
        XCTAssertEqual(InputBox.tapToType(in: grid), 1...1)
    }
}
