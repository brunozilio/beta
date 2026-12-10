import Foundation

struct Span: Equatable, Sendable {
    var text: String
    var style = CellStyle()

    var width: Int { text.unicodeScalars.count }

    static func plain(_ text: String) -> Span { Span(text: text) }
    static func bold(_ text: String) -> Span { Span(text: text, style: CellStyle(bold: true)) }
    static func accent(_ text: String) -> Span { Span(text: text, style: .accent) }
    static func dim(_ text: String) -> Span { Span(text: text, style: .muted) }
    static func green(_ text: String) -> Span { Span(text: text, style: CellStyle(foreground: .indexed(2))) }
    static func yellow(_ text: String) -> Span { Span(text: text, style: CellStyle(foreground: .indexed(3))) }
    static func red(_ text: String) -> Span { Span(text: text, style: CellStyle(foreground: .indexed(1))) }
}

typealias StyledLine = [Span]

extension CellStyle {
    static let accent = CellStyle(foreground: .rgb(TerminalPalette.accent.red, TerminalPalette.accent.green, TerminalPalette.accent.blue))
    static let muted = CellStyle(foreground: .rgb(TerminalPalette.muted.red, TerminalPalette.muted.green, TerminalPalette.muted.blue))
}

enum TextFit {
    static func width(_ text: String) -> Int {
        text.unicodeScalars.count
    }

    static func fit(_ text: String, _ width: Int) -> String {
        let scalars = text.unicodeScalars
        guard scalars.count > width else { return text }
        guard width > 0 else { return "" }
        var shown = String.UnicodeScalarView(scalars.prefix(width - 1))
        shown.append("…")
        return String(shown)
    }

    static func clipFront(_ text: String, _ width: Int) -> String {
        let scalars = text.unicodeScalars
        guard scalars.count > width else { return text }
        guard width > 0 else { return "" }
        var shown = String.UnicodeScalarView(["…"])
        shown.append(contentsOf: scalars.suffix(width - 1))
        return String(shown)
    }

    static func wrap(_ text: String, _ width: Int) -> [String] {
        guard width > 0 else { return [text] }
        var lines: [String] = []
        var line = ""
        for word in text.split(separator: " ", omittingEmptySubsequences: false).map(String.init) {
            let joined = line.isEmpty ? word : "\(line) \(word)"
            if Self.width(joined) <= width {
                line = joined
                continue
            }
            if !line.isEmpty {
                lines.append(line)
            }
            var rest = word
            while Self.width(rest) > width {
                lines.append(String(String.UnicodeScalarView(rest.unicodeScalars.prefix(width))))
                rest = String(String.UnicodeScalarView(rest.unicodeScalars.dropFirst(width)))
            }
            line = rest
        }
        lines.append(line)
        return lines
    }
}

extension TerminalGrid {
    init(lines: [StyledLine], columns: Int, rows: Int) {
        self.init(columns: columns, rows: rows)
        for (row, line) in lines.prefix(rows).enumerated() {
            move(row: row, column: 0)
            for span in line {
                for scalar in span.text.unicodeScalars {
                    write(scalar, style: span.style, link: nil)
                }
            }
        }
        cursorVisible = false
    }
}
