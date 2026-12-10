import XCTest
@testable import BetaRemote

final class TerminalScreenTests: XCTestCase {
    private func screen(_ text: String, columns: Int = 12, rows: Int = 4) -> TerminalScreen {
        var screen = TerminalScreen(columns: columns, rows: rows)
        screen.feed(text)
        return screen
    }

    func testRowsAreAddressedOneBasedAndCleared() {
        var screen = screen("\u{1b}[1;1H\u{1b}[2Kfirst\u{1b}[3;1H\u{1b}[2Kthird")
        XCTAssertEqual(screen.grid.text(ofRow: 0), "first       ")
        XCTAssertEqual(screen.grid.text(ofRow: 2), "third       ")
        screen.feed("\u{1b}[1;1H\u{1b}[2Kab")
        XCTAssertEqual(screen.grid.text(ofRow: 0), "ab          ")
    }

    func testTextPastTheLastColumnIsDropped() {
        let screen = screen("\u{1b}[1;1Habcdefghijklmnop\u{1b}[2;1Hx")
        XCTAssertEqual(screen.grid.text(ofRow: 0), "abcdefghijkl")
        XCTAssertEqual(screen.grid.text(ofRow: 1), "x           ")
    }

    func testCursorPlacementAndVisibility() {
        var screen = screen("\u{1b}[?25l\u{1b}[3;7H")
        XCTAssertFalse(screen.grid.cursorVisible)
        XCTAssertEqual(screen.grid.cursor, CellPosition(row: 2, column: 6))
        screen.feed("\u{1b}[2;4H\u{1b}[?25h")
        XCTAssertTrue(screen.grid.cursorVisible)
        XCTAssertEqual(screen.grid.cursor, CellPosition(row: 1, column: 3))
    }

    func testCursorMovesAreClamped() {
        let screen = screen("\u{1b}[99;99H")
        XCTAssertEqual(screen.grid.cursor, CellPosition(row: 3, column: 12))
        let moved = self.screen("\u{1b}[2;5H\u{1b}[A\u{1b}[2C\u{1b}[D\u{1b}[B\u{1b}[3G")
        XCTAssertEqual(moved.grid.cursor, CellPosition(row: 1, column: 2))
    }

    func testSynchronizedOutputIsFlagged() {
        var screen = screen("\u{1b}[?2026h\u{1b}[1;1Hx")
        XCTAssertTrue(screen.synchronizing)
        screen.feed("\u{1b}[?2026l")
        XCTAssertFalse(screen.synchronizing)
        XCTAssertEqual(screen.grid[0, 0].scalar, "x")
    }

    func testEraseLineModes() {
        var screen = screen("\u{1b}[1;1Habcdef\u{1b}[1;3H\u{1b}[K")
        XCTAssertEqual(screen.grid.text(ofRow: 0), "ab          ")
        screen.feed("\u{1b}[2;1Habcdef\u{1b}[2;3H\u{1b}[1K")
        XCTAssertEqual(screen.grid.text(ofRow: 1), "   def      ")
    }

    func testEraseDisplay() {
        var screen = screen("\u{1b}[1;1Ha\u{1b}[2;1Hb\u{1b}[3;1Hc")
        screen.feed("\u{1b}[2;1H\u{1b}[J")
        XCTAssertEqual((0..<4).map { screen.grid.text(ofRow: $0).trimmingCharacters(in: .whitespaces) }, ["a", "", "", ""])
        screen.feed("\u{1b}[2J")
        XCTAssertEqual(screen.grid.text(ofRow: 0), "            ")
    }

    func testCarriageReturnAndLineFeed() {
        let screen = screen("ab\r\ncd\rX")
        XCTAssertEqual(screen.grid.text(ofRow: 0), "ab          ")
        XCTAssertEqual(screen.grid.text(ofRow: 1), "Xd          ")
    }

    func testSGRSetsAndResetsAttributes() {
        let screen = screen("\u{1b}[1;2;3;7mA\u{1b}[22;23;27mB\u{1b}[1mC\u{1b}[0mD\u{1b}[1mE\u{1b}[mF")
        XCTAssertEqual(screen.grid[0, 0].style, CellStyle(bold: true, dim: true, italic: true, reverse: true))
        XCTAssertEqual(screen.grid[0, 1].style, CellStyle())
        XCTAssertEqual(screen.grid[0, 2].style, CellStyle(bold: true))
        XCTAssertEqual(screen.grid[0, 3].style, CellStyle())
        XCTAssertEqual(screen.grid[0, 5].style, CellStyle())
    }

    func testSGRBasicAndBrightColors() {
        let screen = screen("\u{1b}[31;42mA\u{1b}[91;103mB\u{1b}[39;49mC\u{1b}[37mD")
        XCTAssertEqual(screen.grid[0, 0].style, CellStyle(foreground: .indexed(1), background: .indexed(2)))
        XCTAssertEqual(screen.grid[0, 1].style, CellStyle(foreground: .indexed(9), background: .indexed(11)))
        XCTAssertEqual(screen.grid[0, 2].style, CellStyle())
        XCTAssertEqual(screen.grid[0, 3].style.foreground, .indexed(7))
    }

    func testSGRExtendedColors() {
        let screen = screen("\u{1b}[38;5;173;48;5;237mA\u{1b}[38;2;215;119;87;1mB\u{1b}[48;2;1;2;3mC")
        XCTAssertEqual(screen.grid[0, 0].style, CellStyle(foreground: .indexed(173), background: .indexed(237)))
        XCTAssertEqual(screen.grid[0, 1].style, CellStyle(foreground: .rgb(215, 119, 87), background: .indexed(237), bold: true))
        XCTAssertEqual(screen.grid[0, 2].style.background, .rgb(1, 2, 3))
    }

    func testTruncatedExtendedColorIsIgnored() {
        let screen = screen("\u{1b}[38;2;9mA\u{1b}[38;5mB")
        XCTAssertEqual(screen.grid[0, 0].style, CellStyle())
        XCTAssertEqual(screen.grid[0, 1].style, CellStyle())
    }

    func testHyperlinksTagTheirCells() {
        let screen = screen("\u{1b}]8;;https://a.test\u{1b}\\go\u{1b}]8;;\u{1b}\\!\u{1b}]8;id=7;https://b.test\u{07}x\u{1b}]8;;\u{07}")
        XCTAssertEqual(screen.grid[0, 0].link, "https://a.test")
        XCTAssertEqual(screen.grid[0, 1].link, "https://a.test")
        XCTAssertNil(screen.grid[0, 2].link)
        XCTAssertEqual(screen.grid[0, 3].link, "https://b.test")
        XCTAssertEqual(screen.grid.text(ofRow: 0), "go!x        ")
    }

    func testClipboardIsReported() {
        var screen = TerminalScreen(columns: 4, rows: 1)
        XCTAssertEqual(screen.feed("\u{1b}]52;c;Y29weSDinJM=\u{07}ok"), [.copy("copy ✓")])
        XCTAssertEqual(screen.feed("\u{1b}]52;c;?\u{07}"), [])
        XCTAssertEqual(screen.grid.text(ofRow: 0), "ok  ")
    }

    func testUnknownEscapesAreSkipped() {
        let screen = screen("\u{1b}[?1049h\u{1b}[>1u\u{1b}[<u\u{1b}]11;?\u{1b}\\\u{1b}P+q\u{1b}\\\u{1b}(B\u{1b}=\u{1b}[0 q\u{1b}[5ta")
        XCTAssertEqual(screen.grid.text(ofRow: 0), "a           ")
        XCTAssertEqual(screen.grid[0, 0].style, CellStyle())
    }

    func testEscapesSplitAcrossMessagesAreJoined() {
        var screen = TerminalScreen(columns: 8, rows: 2)
        for part in ["\u{1b}", "[2;", "3H\u{1b}[3", "1mx\u{1b}]8;;htt", "ps://a\u{1b}", "\\y"] {
            screen.feed(part)
        }
        XCTAssertEqual(screen.grid[1, 2].scalar, "x")
        XCTAssertEqual(screen.grid[1, 2].style.foreground, .indexed(1))
        XCTAssertEqual(screen.grid[1, 3].link, "https://a")
    }

    func testEveryScalarTakesOneColumn() {
        let screen = screen("\u{1b}[1;1H⏺⎿✻✢✳✶✽∴◉❯─│\u{1b}[2;1H╭╮╰╯😀中文é!")
        XCTAssertEqual(screen.grid.text(ofRow: 0), "⏺⎿✻✢✳✶✽∴◉❯─│")
        XCTAssertEqual(screen.grid[1, 4].scalar, "😀")
        XCTAssertEqual(screen.grid[1, 5].scalar, "中")
        XCTAssertEqual(screen.grid[1, 6].scalar, "文")
        XCTAssertEqual(screen.grid[1, 7].scalar, "é")
        XCTAssertEqual(screen.grid[1, 8].scalar, "!")
    }

    func testCombiningMarksStillTakeTheirOwnColumn() {
        let screen = screen("e\u{301}x")
        XCTAssertEqual(screen.grid[0, 0].scalar, "e")
        XCTAssertEqual(screen.grid[0, 1].scalar, "\u{301}")
        XCTAssertEqual(screen.grid[0, 2].scalar, "x")
    }

    func testRealCLIFrameParses() {
        let frame = "\u{1b}[?2026h\u{1b}[?25l\u{1b}[1;1H\u{1b}[2K  \u{1b}[38;2;215;119;87m✻\u{1b}[39m \u{1b}[1mbeta\u{1b}[22m\u{1b}[2;1H\u{1b}[2K  \u{1b}[38;2;140;140;140m╭────╮\u{1b}[39m\u{1b}[3;1H\u{1b}[2K  \u{1b}[38;2;140;140;140m│\u{1b}[39m \u{1b}[38;2;215;119;87m\u{1b}[1m❯\u{1b}[22m\u{1b}[39m  \u{1b}[38;2;140;140;140m│\u{1b}[39m\u{1b}[3;7H\u{1b}[?25h\u{1b}[?2026l"
        let screen = screen(frame)
        XCTAssertFalse(screen.synchronizing)
        XCTAssertEqual(screen.grid.text(ofRow: 0), "  ✻ beta    ")
        XCTAssertEqual(screen.grid[0, 2].style.foreground, .rgb(215, 119, 87))
        XCTAssertTrue(screen.grid[0, 4].style.bold)
        XCTAssertEqual(screen.grid.text(ofRow: 2), "  │ ❯  │    ")
        XCTAssertEqual(screen.grid.cursor, CellPosition(row: 2, column: 6))
        XCTAssertTrue(screen.grid.cursorVisible)
    }
}
