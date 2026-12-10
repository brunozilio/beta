import CoreText
import UIKit

struct PlacedGlyph {
    let font: CTFont
    let glyph: CGGlyph
    let offset: CGFloat
}

@MainActor
final class TerminalFont {
    nonisolated static let minimumSize: CGFloat = 9
    nonisolated static let maximumSize: CGFloat = 18
    nonisolated static let defaultSize: CGFloat = 12

    private static var made: [CGFloat: TerminalFont] = [:]

    let size: CGFloat
    let cellWidth: CGFloat
    let lineHeight: CGFloat
    let ascent: CGFloat
    private let faces: [CTFont]
    private var glyphs: [GlyphKey: PlacedGlyph] = [:]

    private struct GlyphKey: Hashable {
        let scalar: Unicode.Scalar
        let face: Int
    }

    static func sized(_ size: CGFloat) -> TerminalFont {
        let size = clamped(size)
        if let font = made[size] {
            return font
        }
        let font = TerminalFont(size: size)
        made[size] = font
        return font
    }

    nonisolated static func clamped(_ size: CGFloat) -> CGFloat {
        (min(max(size, minimumSize), maximumSize) * 2).rounded() / 2
    }

    nonisolated static func uiFont(_ size: CGFloat, bold: Bool = false) -> UIFont {
        UIFont(name: bold ? "JetBrainsMono-Bold" : "JetBrainsMono-Regular", size: clamped(size)) ?? .monospacedSystemFont(ofSize: size, weight: bold ? .bold : .regular)
    }

    private init(size: CGFloat) {
        self.size = size
        faces = ["JetBrainsMono-Regular", "JetBrainsMono-Bold", "JetBrainsMono-Italic", "JetBrainsMono-BoldItalic"].map {
            CTFontCreateWithName($0 as CFString, size, nil)
        }
        let regular = faces[0]
        ascent = CTFontGetAscent(regular)
        lineHeight = CTFontGetAscent(regular) + CTFontGetDescent(regular)
        var character: UniChar = 0x4D
        var glyph = CGGlyph()
        CTFontGetGlyphsForCharacters(regular, &character, &glyph, 1)
        var advance = CGSize.zero
        CTFontGetAdvancesForGlyphs(regular, .horizontal, &glyph, &advance, 1)
        cellWidth = advance.width > 0 ? advance.width : size * 0.6
    }

    func glyph(_ scalar: Unicode.Scalar, bold: Bool, italic: Bool) -> PlacedGlyph {
        let face = (bold ? 1 : 0) + (italic ? 2 : 0)
        let key = GlyphKey(scalar: scalar, face: face)
        if let placed = glyphs[key] {
            return placed
        }
        let placed = place(scalar, in: faces[face])
        glyphs[key] = placed
        return placed
    }

    private func place(_ scalar: Unicode.Scalar, in base: CTFont) -> PlacedGlyph {
        let units = Array(String(scalar).utf16)
        var found = [CGGlyph](repeating: 0, count: units.count)
        if CTFontGetGlyphsForCharacters(base, units, &found, units.count), found[0] != 0 {
            return PlacedGlyph(font: base, glyph: found[0], offset: 0)
        }
        guard var fallback = fallback(for: scalar, units: units, base: base), CTFontGetGlyphsForCharacters(fallback, units, &found, units.count) else {
            return PlacedGlyph(font: base, glyph: 0, offset: 0)
        }
        var advance = CGSize.zero
        CTFontGetAdvancesForGlyphs(fallback, .horizontal, &found, &advance, 1)
        if advance.width > cellWidth {
            let scale = cellWidth / advance.width
            fallback = CTFontCreateCopyWithAttributes(fallback, CTFontGetSize(fallback) * scale, nil, nil)
            advance.width = cellWidth
            CTFontGetGlyphsForCharacters(fallback, units, &found, units.count)
        }
        return PlacedGlyph(font: fallback, glyph: found[0], offset: (cellWidth - advance.width) / 2)
    }

    private func fallback(for scalar: Unicode.Scalar, units: [UniChar], base: CTFont) -> CTFont? {
        let chosen = CTFontCreateForString(base, String(scalar) as CFString, CFRange(location: 0, length: units.count))
        let emoji = (CTFontCopyPostScriptName(chosen) as String).contains("Emoji")
        guard emoji, !scalar.properties.isEmojiPresentation else { return chosen }
        let text = [CTFontCreateUIFontForLanguage(.system, size, nil)].compactMap { $0 } + ["Menlo-Regular", "STIXTwoMath-Regular", "AppleSymbols"].map {
            CTFontCreateWithName($0 as CFString, size, nil)
        }
        var found = [CGGlyph](repeating: 0, count: units.count)
        return text.first { CTFontGetGlyphsForCharacters($0, units, &found, units.count) && found[0] != 0 } ?? chosen
    }
}
