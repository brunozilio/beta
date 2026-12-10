import SwiftUI

enum Theme {
    static let background = Color(hex: 0x1F2023)
    static let surface = Color(hex: 0x2B2D31)
    static let raised = Color(hex: 0x26272B)
    static let well = Color(hex: 0x232428)
    static let codeBackground = Color(hex: 0x2F3136)
    static let text = Color(hex: 0xD4D4D4)
    static let dim = Color(hex: 0x8B8B8B)
    static let border = Color(hex: 0x3A3B3F)
    static let cardBorder = Color(hex: 0x4A4B50)
    static let accent = Color(hex: 0xD97757)
    static let success = Color(hex: 0x4EBA65)
    static let failure = Color(hex: 0xE5534B)
    static let warning = Color(hex: 0xE0B050)
    static let indigo = Color(hex: 0x5865C8)
    static let link = Color(hex: 0x6CB6FF)

    static var body: Font { .callout }
    static var small: Font { .footnote }
    static var code: Font { .system(.footnote, design: .monospaced) }
}

extension Color {
    init(hex: UInt32) {
        self.init(
            red: Double((hex >> 16) & 0xFF) / 255,
            green: Double((hex >> 8) & 0xFF) / 255,
            blue: Double(hex & 0xFF) / 255
        )
    }
}
