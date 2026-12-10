import SwiftUI
import UIKit

enum Theme {
    static let page = Color(hex: 0x181818)
    static let editor = Color(hex: 0x1F1F1F)
    static let input = Color(hex: 0x313131)
    static let foreground = Color(hex: 0xCCCCCC)
    static let secondary = Color(hex: 0x9D9D9D)
    static let inputBorder = Color(hex: 0x3C3C3C)
    static let line = Color(hex: 0x2B2B2B)
    static let innerBorder = Color.white.opacity(0.1)
    static let listHover = Color(hex: 0x2A2D2E)
    static let activeBorder = Color(hex: 0x2488DB)
    static let codeBlock = Color(hex: 0x0A0A0A).opacity(0.4)
    static let inlineCode = Color(hex: 0x3C3C3C)
    static let inlineCodeText = Color(hex: 0xD0D0D0)
    static let link = Color(hex: 0x4DAAFC)
    static let focus = Color(hex: 0x0078D4)
    static let orange = Color(hex: 0xD97757)
    static let clay = Color(hex: 0xC6613F)
    static let ivory = Color(hex: 0xFAF9F5)
    static let dotSuccess = Color(hex: 0x74C991)
    static let dotFailure = Color(hex: 0xC74E39)
    static let statusBusy = Color(hex: 0x89D185)
    static let error = Color(hex: 0xF85149)
    static let warning = Color(hex: 0xE5A54B)
    static let added = Color(hex: 0x81B88B)
    static let removed = Color(hex: 0xC74E39)
    static let addedLine = Color(hex: 0x9BB955).opacity(0.2)
    static let removedLine = Color(hex: 0xFF0000).opacity(0.2)
    static let banner = Color(hex: 0x4A63AF)
    static let pill = Color(hex: 0xCCCCCC).opacity(0.1)
    static let stop = Color(hex: 0xE5534B)
    static let busyBorder = Color(hex: 0xE5534B).opacity(0.85)
    static let warningBackground = Color(hex: 0xE5A54B).opacity(0.14)
    static let outBlock = Color.white.opacity(0.045)
    static let popover = Color(hex: 0x252526)
    static let waiting = Color(hex: 0xE5A54B)

    static let radiusSmall: CGFloat = 4
    static let radiusMedium: CGFloat = 6
    static let radiusLarge: CGFloat = 8
    static let toolRadius: CGFloat = 5
    static let gutter: CGFloat = 30
    static let dotSize: CGFloat = 7
    static let dotCenter: CGFloat = 12.5
    static let lineSpacing: CGFloat = 4
    static let ioLines = 3

    static var bodySize: CGFloat { scaled(13) }
    static var body: Font { .system(size: bodySize) }
    static var bodyBold: Font { .system(size: bodySize, weight: .bold) }
    static var secondaryText: Font { .system(size: scaled(12)) }
    static var meta: Font { .system(size: scaled(11)) }
    static var mono: Font { .system(size: scaled(11), design: .monospaced) }
    static var code: Font { .system(size: scaled(11.7), design: .monospaced) }
    static var inlineCodeFont: Font { .system(size: scaled(11.7), design: .monospaced) }
    static var title: Font { .system(size: bodySize, weight: .bold) }
    static var monoLineHeight: CGFloat { UIFont.monospacedSystemFont(ofSize: scaled(11), weight: .regular).lineHeight }
    static var bodyLineHeight: CGFloat { UIFont.systemFont(ofSize: bodySize).lineHeight + lineSpacing }

    static func scaled(_ cssPixels: CGFloat) -> CGFloat {
        UIFontMetrics(forTextStyle: .body).scaledValue(for: cssPixels * 14 / 13)
    }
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
