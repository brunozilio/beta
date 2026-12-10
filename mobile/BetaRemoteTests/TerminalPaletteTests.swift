import XCTest
@testable import BetaRemote

final class TerminalPaletteTests: XCTestCase {
    func testSixteenColorsComeFromTheTheme() {
        XCTAssertEqual(TerminalPalette.rgb(0), RGB(hex: 0x586069))
        XCTAssertEqual(TerminalPalette.rgb(1), RGB(hex: 0xEA4A5A))
        XCTAssertEqual(TerminalPalette.rgb(12), RGB(hex: 0x79B8FF))
        XCTAssertEqual(TerminalPalette.rgb(15), RGB(hex: 0xFAFBFC))
    }

    func testCubeAndGreys() {
        XCTAssertEqual(TerminalPalette.rgb(16), RGB(0, 0, 0))
        XCTAssertEqual(TerminalPalette.rgb(173), RGB(215, 135, 95))
        XCTAssertEqual(TerminalPalette.rgb(231), RGB(255, 255, 255))
        XCTAssertEqual(TerminalPalette.rgb(232), RGB(8, 8, 8))
        XCTAssertEqual(TerminalPalette.rgb(255), RGB(238, 238, 238))
    }

    func testDefaultsDimAndReverse() {
        XCTAssertEqual(TerminalPalette.colors(of: CellStyle()).foreground, RGB(hex: 0xD1D5DA))
        XCTAssertEqual(TerminalPalette.colors(of: CellStyle()).background, RGB(hex: 0x1E2327))
        let dim = TerminalPalette.colors(of: CellStyle(dim: true)).foreground
        XCTAssertEqual(dim, RGB(hex: 0xD1D5DA).mixed(with: RGB(hex: 0x1E2327), amount: 0.6))
        let reversed = TerminalPalette.colors(of: CellStyle(foreground: .rgb(1, 2, 3), reverse: true))
        XCTAssertEqual(reversed.foreground, RGB(hex: 0x1E2327))
        XCTAssertEqual(reversed.background, RGB(1, 2, 3))
    }

    func testAccentIsRecognizedInBothForms() {
        XCTAssertTrue(TerminalPalette.isAccent(.rgb(215, 119, 87)))
        XCTAssertTrue(TerminalPalette.isAccent(.indexed(173)))
        XCTAssertFalse(TerminalPalette.isAccent(.rgb(140, 140, 140)))
    }
}
