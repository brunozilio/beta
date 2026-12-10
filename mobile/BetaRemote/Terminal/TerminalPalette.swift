import Foundation

enum TerminalPalette {
    static let background = RGB(hex: 0x1E2327)
    static let foreground = RGB(hex: 0xD1D5DA)
    static let accent = RGB(215, 119, 87)
    static let muted = RGB(140, 140, 140)
    static let dimAmount = 0.6

    static let standard: [RGB] = [
        RGB(hex: 0x586069), RGB(hex: 0xEA4A5A), RGB(hex: 0x34D058), RGB(hex: 0xFFEA7F),
        RGB(hex: 0x2188FF), RGB(hex: 0xB392F0), RGB(hex: 0x39C5CF), RGB(hex: 0xD1D5DA),
        RGB(hex: 0x959DA5), RGB(hex: 0xF97583), RGB(hex: 0x85E89D), RGB(hex: 0xFFEA7F),
        RGB(hex: 0x79B8FF), RGB(hex: 0xB392F0), RGB(hex: 0x56D4DD), RGB(hex: 0xFAFBFC),
    ]

    private static let cubeLevels: [UInt8] = [0, 95, 135, 175, 215, 255]

    static func rgb(_ index: UInt8) -> RGB {
        switch index {
        case 0..<16:
            return standard[Int(index)]
        case 16..<232:
            let value = Int(index) - 16
            return RGB(cubeLevels[value / 36], cubeLevels[value / 6 % 6], cubeLevels[value % 6])
        default:
            let level = UInt8(8 + 10 * (Int(index) - 232))
            return RGB(level, level, level)
        }
    }

    static func isAccent(_ color: TerminalColor) -> Bool {
        color == .rgb(accent.red, accent.green, accent.blue) || color == .indexed(173)
    }

    static func resolve(_ color: TerminalColor, fallback: RGB) -> RGB {
        switch color {
        case .standard: fallback
        case .indexed(let index): rgb(index)
        case .rgb(let red, let green, let blue): RGB(red, green, blue)
        }
    }

    static func colors(of style: CellStyle) -> (foreground: RGB, background: RGB) {
        var foreground = resolve(style.foreground, fallback: Self.foreground)
        var background = resolve(style.background, fallback: Self.background)
        if style.dim {
            foreground = foreground.mixed(with: background, amount: dimAmount)
        }
        if style.reverse {
            swap(&foreground, &background)
        }
        return (foreground, background)
    }
}
