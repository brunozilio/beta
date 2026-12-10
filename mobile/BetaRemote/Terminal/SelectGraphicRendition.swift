import Foundation

enum SelectGraphicRendition {
    static func apply(_ parameters: [Int], to style: CellStyle) -> CellStyle {
        var style = style
        let codes = parameters.isEmpty ? [0] : parameters
        var index = 0
        while index < codes.count {
            let code = codes[index]
            index += 1
            switch code {
            case 0: style = CellStyle()
            case 1: style.bold = true
            case 2: style.dim = true
            case 3: style.italic = true
            case 7: style.reverse = true
            case 22:
                style.bold = false
                style.dim = false
            case 23: style.italic = false
            case 27: style.reverse = false
            case 30...37: style.foreground = .indexed(UInt8(code - 30))
            case 39: style.foreground = .standard
            case 40...47: style.background = .indexed(UInt8(code - 40))
            case 49: style.background = .standard
            case 90...97: style.foreground = .indexed(UInt8(code - 90 + 8))
            case 100...107: style.background = .indexed(UInt8(code - 100 + 8))
            case 38, 48:
                let (color, used) = extended(codes, from: index)
                index += used
                if let color {
                    if code == 38 {
                        style.foreground = color
                    } else {
                        style.background = color
                    }
                }
            default:
                break
            }
        }
        return style
    }

    private static func extended(_ codes: [Int], from index: Int) -> (TerminalColor?, Int) {
        guard index < codes.count else { return (nil, 0) }
        switch codes[index] {
        case 5:
            guard index + 1 < codes.count else { return (nil, codes.count - index) }
            return (.indexed(channel(codes[index + 1])), 2)
        case 2:
            guard index + 3 < codes.count else { return (nil, codes.count - index) }
            return (.rgb(channel(codes[index + 1]), channel(codes[index + 2]), channel(codes[index + 3])), 4)
        default:
            return (nil, 1)
        }
    }

    private static func channel(_ value: Int) -> UInt8 {
        UInt8(min(max(value, 0), 255))
    }
}
