import CoreText
import XCTest
@testable import BetaRemote

@MainActor
final class TerminalFontTests: XCTestCase {
    private let font = TerminalFont.sized(12)

    func testTheBundledFontGivesTheCellMetrics() {
        XCTAssertEqual(font.cellWidth, 7.2, accuracy: 0.01)
        XCTAssertEqual(font.lineHeight, 15.84, accuracy: 0.01)
        XCTAssertEqual(CTFontCopyPostScriptName(font.glyph("a", bold: false, italic: false).font) as String, "JetBrainsMono-Regular")
        XCTAssertEqual(CTFontCopyPostScriptName(font.glyph("a", bold: true, italic: true).font) as String, "JetBrainsMono-BoldItalic")
    }

    func testCLISymbolsDrawAsTextInsideOneCell() {
        for scalar in "⏺⎿✻✢✳✶✽∴◉❯─│╭╮╰╯▏●☒☐◐".unicodeScalars {
            let placed = font.glyph(scalar, bold: false, italic: false)
            let name = CTFontCopyPostScriptName(placed.font) as String
            XCTAssertNotEqual(placed.glyph, 0, "\(scalar) has no glyph")
            XCTAssertFalse(name.contains("Emoji"), "\(scalar) falls back to \(name)")
            var glyph = placed.glyph
            var advance = CGSize.zero
            CTFontGetAdvancesForGlyphs(placed.font, .horizontal, &glyph, &advance, 1)
            XCTAssertLessThanOrEqual(advance.width, font.cellWidth + 0.01, "\(scalar) in \(name)")
        }
    }

    func testEmojiShrinksToOneCell() {
        let placed = font.glyph("😀", bold: false, italic: false)
        var glyph = placed.glyph
        var advance = CGSize.zero
        CTFontGetAdvancesForGlyphs(placed.font, .horizontal, &glyph, &advance, 1)
        XCTAssertNotEqual(placed.glyph, 0)
        XCTAssertLessThanOrEqual(advance.width, font.cellWidth + 0.01)
    }
}
