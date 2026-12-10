import Foundation

struct MarkdownParser {
    private struct ListLine {
        let indent: Int
        let marker: String
        let text: String

        var ordered: Bool { marker != "•" }
    }

    private let lines: [String]
    private var index = 0
    private var blocks: [MarkdownBlock] = []
    private var paragraph: [String] = []

    static func parse(_ source: String) -> [MarkdownBlock] {
        var parser = MarkdownParser(lines: source.replacingOccurrences(of: "\r\n", with: "\n").components(separatedBy: "\n"))
        parser.run()
        return parser.blocks
    }

    private init(lines: [String]) {
        self.lines = lines
    }

    private mutating func run() {
        while index < lines.count {
            let line = lines[index]
            let trimmed = line.trimmingCharacters(in: .whitespaces)
            if trimmed.isEmpty {
                flushParagraph()
                index += 1
            } else if let fence = Self.fence(trimmed) {
                flushParagraph()
                readCode(fence: fence, language: String(trimmed.dropFirst(fence.count)).trimmingCharacters(in: .whitespaces))
            } else if let heading = Self.heading(trimmed) {
                flushParagraph()
                blocks.append(heading)
                index += 1
            } else if Self.isRule(trimmed) {
                flushParagraph()
                blocks.append(.rule)
                index += 1
            } else if startsTable(at: index) {
                flushParagraph()
                readTable()
            } else if Self.listLine(line) != nil {
                flushParagraph()
                readList()
            } else if trimmed.hasPrefix(">") {
                flushParagraph()
                readQuote()
            } else {
                paragraph.append(trimmed)
                index += 1
            }
        }
        flushParagraph()
    }

    private mutating func flushParagraph() {
        guard !paragraph.isEmpty else { return }
        blocks.append(.paragraph(paragraph.joined(separator: "\n")))
        paragraph = []
    }

    private mutating func readCode(fence: String, language: String) {
        index += 1
        var body: [String] = []
        while index < lines.count, !lines[index].trimmingCharacters(in: .whitespaces).hasPrefix(fence) {
            body.append(lines[index])
            index += 1
        }
        index += 1
        blocks.append(.code(language: language, text: body.joined(separator: "\n")))
    }

    private mutating func readTable() {
        let header = Self.cells(lines[index])
        index += 2
        var rows: [[String]] = []
        while index < lines.count, lines[index].contains("|"), !lines[index].trimmingCharacters(in: .whitespaces).isEmpty {
            let cells = Self.cells(lines[index])
            rows.append((0..<header.count).map { $0 < cells.count ? cells[$0] : "" })
            index += 1
        }
        blocks.append(.table(header: header, rows: rows))
    }

    private mutating func readList() {
        var items: [MarkdownListItem] = []
        var indents: [Int] = []
        let first = Self.listLine(lines[index])
        func continues(_ item: ListLine) -> Bool {
            guard let first else { return false }
            return item.indent > first.indent || item.ordered == first.ordered
        }
        while index < lines.count {
            let line = lines[index]
            if let item = Self.listLine(line), continues(item) {
                while let last = indents.last, item.indent < last {
                    indents.removeLast()
                }
                if indents.last.map({ item.indent > $0 }) ?? true {
                    indents.append(item.indent)
                }
                items.append(MarkdownListItem(marker: item.marker, text: item.text, depth: indents.count - 1))
                index += 1
            } else if line.trimmingCharacters(in: .whitespaces).isEmpty {
                guard let next = lines[(index + 1)...].first(where: { !$0.trimmingCharacters(in: .whitespaces).isEmpty }), let item = Self.listLine(next), continues(item) else { break }
                index += 1
            } else if line.hasPrefix("  "), let last = items.popLast() {
                items.append(MarkdownListItem(marker: last.marker, text: last.text + "\n" + line.trimmingCharacters(in: .whitespaces), depth: last.depth))
                index += 1
            } else {
                break
            }
        }
        blocks.append(.list(items))
    }

    private mutating func readQuote() {
        var body: [String] = []
        while index < lines.count {
            let trimmed = lines[index].trimmingCharacters(in: .whitespaces)
            guard trimmed.hasPrefix(">") else { break }
            body.append(String(trimmed.dropFirst()).trimmingCharacters(in: .whitespaces))
            index += 1
        }
        blocks.append(.quote(body.joined(separator: "\n")))
    }

    private func startsTable(at position: Int) -> Bool {
        position + 1 < lines.count && lines[position].contains("|") && Self.isTableSeparator(lines[position + 1])
    }

    private static func fence(_ trimmed: String) -> String? {
        ["```", "~~~"].first { trimmed.hasPrefix($0) }
    }

    private static func heading(_ trimmed: String) -> MarkdownBlock? {
        let level = trimmed.prefix { $0 == "#" }.count
        guard (1...6).contains(level) else { return nil }
        let rest = trimmed.dropFirst(level)
        guard rest.isEmpty || rest.first == " " else { return nil }
        return .heading(level: level, text: rest.trimmingCharacters(in: .whitespaces))
    }

    private static func isRule(_ trimmed: String) -> Bool {
        let compact = trimmed.filter { $0 != " " }
        guard let first = compact.first, "-*_".contains(first), compact.count >= 3 else { return false }
        return compact.allSatisfy { $0 == first }
    }

    private static func isTableSeparator(_ line: String) -> Bool {
        let trimmed = line.trimmingCharacters(in: .whitespaces)
        return trimmed.contains("-") && trimmed.contains("|") && trimmed.allSatisfy { "|:- ".contains($0) }
    }

    private static func cells(_ line: String) -> [String] {
        var trimmed = line.trimmingCharacters(in: .whitespaces).replacingOccurrences(of: "\\|", with: "\u{E000}")
        if trimmed.hasPrefix("|") { trimmed.removeFirst() }
        if trimmed.hasSuffix("|") { trimmed.removeLast() }
        return trimmed.split(separator: "|", omittingEmptySubsequences: false).map {
            $0.trimmingCharacters(in: .whitespaces).replacingOccurrences(of: "\u{E000}", with: "|")
        }
    }

    private static func listLine(_ line: String) -> ListLine? {
        let indent = line.prefix { $0 == " " || $0 == "\t" }.reduce(0) { $0 + ($1 == "\t" ? 4 : 1) }
        let rest = line.drop { $0 == " " || $0 == "\t" }
        if let first = rest.first, "-*+".contains(first), rest.dropFirst().first == " " {
            return ListLine(indent: indent, marker: "•", text: rest.dropFirst(2).trimmingCharacters(in: .whitespaces))
        }
        let digits = rest.prefix { $0.isASCII && $0.isNumber }
        guard !digits.isEmpty, digits.count <= 9 else { return nil }
        let afterDigits = rest.dropFirst(digits.count)
        guard let delimiter = afterDigits.first, delimiter == "." || delimiter == ")", afterDigits.dropFirst().first == " " else { return nil }
        return ListLine(indent: indent, marker: digits + ".", text: afterDigits.dropFirst(2).trimmingCharacters(in: .whitespaces))
    }
}
