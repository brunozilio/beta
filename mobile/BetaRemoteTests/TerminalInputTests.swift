import XCTest
@testable import BetaRemote

final class TerminalInputTests: XCTestCase {
    func testTypedTextIsUTF8AndReturnIsEnter() {
        XCTAssertEqual(TerminalInput.typed("é😀").bytes, "é😀")
        XCTAssertEqual(TerminalInput.typed("\n"), .key(.enter))
        XCTAssertEqual(TerminalInput.typed("\n").bytes, "\r")
        XCTAssertEqual(TerminalInput.typed("a\nb"), .paste("a\nb"))
    }

    func testKeyBytes() {
        let expected: [(TerminalKey, String)] = [
            (.enter, "\r"), (.newline, "\u{1b}\r"), (.backspace, "\u{7f}"), (.escape, "\u{1b}"), (.tab, "\t"),
            (.backTab, "\u{1b}[Z"), (.up, "\u{1b}[A"), (.down, "\u{1b}[B"), (.left, "\u{1b}[D"), (.right, "\u{1b}[C"),
            (.pageUp, "\u{1b}[5~"), (.pageDown, "\u{1b}[6~"), (.home, "\u{01}"), (.end, "\u{05}"),
            (.interrupt, "\u{03}"), (.expand, "\u{0f}"),
        ]
        for (key, bytes) in expected {
            XCTAssertEqual(TerminalInput.key(key).bytes, bytes, "\(key)")
        }
    }

    func testPasteIsBracketed() {
        XCTAssertEqual(TerminalInput.paste("a\nb").bytes, "\u{1b}[200~a\nb\u{1b}[201~")
    }

    func testMouseUsesSGRWithOneBasedCells() {
        let cell = CellPosition(row: 4, column: 9)
        XCTAssertEqual(TerminalInput.mouse(.press, cell).bytes, "\u{1b}[<0;10;5M")
        XCTAssertEqual(TerminalInput.mouse(.drag, cell).bytes, "\u{1b}[<32;10;5M")
        XCTAssertEqual(TerminalInput.mouse(.release, cell).bytes, "\u{1b}[<0;10;5m")
    }

    func testWheel() {
        let cell = CellPosition(row: 0, column: 0)
        XCTAssertEqual(TerminalInput.wheel(up: true, at: cell).bytes, "\u{1b}[<64;1;1M")
        XCTAssertEqual(TerminalInput.wheel(up: false, at: cell).bytes, "\u{1b}[<65;1;1M")
    }

    func testWheelStepsEveryThreeLines() {
        var wheel = WheelAccumulator(lineHeight: 10)
        XCTAssertEqual(wheel.scroll(by: 29), [])
        XCTAssertEqual(wheel.scroll(by: 1), [true])
        XCTAssertEqual(wheel.scroll(by: 65), [true, true])
        XCTAssertEqual(wheel.scroll(by: -10), [])
        XCTAssertEqual(wheel.scroll(by: -30), [false])
        wheel.reset()
        XCTAssertEqual(wheel.scroll(by: -29), [])
    }

    func testGridFitsWholeCells() {
        XCTAssertEqual(GridSize.fitting(width: 394, height: 760, cellWidth: 7.2, lineHeight: 15.84), GridSize(columns: 54, rows: 47))
        XCTAssertEqual(GridSize.fitting(width: 7.1, height: 15, cellWidth: 7.2, lineHeight: 15.84), GridSize(columns: 1, rows: 1))
        XCTAssertEqual(GridSize.fitting(width: 100, height: 100, cellWidth: 0, lineHeight: 10), GridSize(columns: 1, rows: 1))
    }
}
