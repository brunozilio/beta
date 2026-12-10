import Foundation

struct DialogChoice: Equatable, Sendable {
    var label: String
    var note: String?
    var detail: Span?
    var hint: String?
}

struct DialogField: Equatable, Sendable {
    var label: String
    var text: String
    var placeholder: String
    var focused: Bool
}

struct CLIDialog: Equatable, Sendable {
    static let gutter = 2
    static let pointer = "❯"
    static let caret = "▏"

    var heading: [StyledLine] = []
    var title: String
    var body: [StyledLine] = []
    var field: DialogField?
    var choices: [DialogChoice] = []
    var selected = 0
    var footer: String

    func layout(columns: Int, rows: Int) -> DialogLayout {
        let width = max(columns - Self.gutter, 1)
        let inner = max(width - 5, 1)
        var top: [StyledLine] = TextFit.wrap(title, inner).map { [.bold($0)] }
        top += body.flatMap { fold($0, inner) }
        let fieldIndex = field.map { _ in top.count }
        if let field {
            top.append(line(for: field, inner: inner))
        }
        top.append([])
        let headingRows = heading.isEmpty ? 0 : heading.count + 2
        let room = rows - headingRows - top.count - 3
        let entries = window(room: room)
        var framed: [StyledLine] = []
        var owners: [Int?] = Array(repeating: nil, count: top.count)
        for index in entries {
            let choice = choices[index]
            framed.append(row(for: choice, index: index, inner: inner))
            owners.append(index)
            if let hint = choice.hint, !hint.isEmpty {
                framed.append([.dim("     " + TextFit.fit(hint, max(inner - 5, 1)))])
                owners.append(index)
            }
        }
        let content = top + framed
        var dialog = frame(content, inner: inner)
        dialog.append([.dim("  " + TextFit.fit(footer, max(width - 4, 1)))])
        let start = max(rows - dialog.count, 0)
        var lines: [StyledLine] = Array(repeating: [], count: rows)
        for (offset, line) in heading.enumerated() where offset + 1 < start {
            lines[offset + 1] = line
        }
        var choiceRows: [Int: Int] = [:]
        for (offset, line) in dialog.enumerated() where start + offset < rows {
            lines[start + offset] = line
            if offset >= 1, offset - 1 < owners.count, let owner = owners[offset - 1] {
                choiceRows[start + offset] = owner
            }
        }
        let gutter = Span.plain(String(repeating: " ", count: Self.gutter))
        let grid = TerminalGrid(lines: lines.map { [gutter] + $0 }, columns: columns, rows: rows)
        return DialogLayout(grid: grid, choiceRows: choiceRows, fieldRow: fieldIndex.map { start + 1 + $0 })
    }

    private func window(room: Int) -> [Int] {
        guard !choices.isEmpty else { return [] }
        let tall = choices.contains { !($0.hint ?? "").isEmpty }
        let size = max(1, min(choices.count, room / (tall ? 2 : 1)))
        let wanted = selected - size / 2
        let start = max(min(wanted, choices.count - size), 0)
        return Array(start..<min(start + size, choices.count))
    }

    private func line(for field: DialogField, inner: Int) -> StyledLine {
        let label = field.label + " "
        let room = max(inner - TextFit.width(label) - 1, 1)
        if field.text.isEmpty {
            let caret: StyledLine = field.focused ? [.plain(Self.caret)] : []
            return [.dim(label)] + caret + [.dim(TextFit.fit(field.placeholder, room))]
        }
        let text = TextFit.clipFront(field.text, room)
        return [.dim(label), .plain(text)] + (field.focused ? [.plain(Self.caret)] : [])
    }

    private func row(for choice: DialogChoice, index: Int, inner: Int) -> StyledLine {
        let selected = index == selected
        let room = max(inner - 2, 1)
        let detailWidth = choice.detail.map { $0.width + 1 } ?? 0
        let labelRoom = max(room - detailWidth, 1)
        let numbered = "\(index + 1). \(choice.label)"
        let label = TextFit.fit(numbered, labelRoom)
        var used = TextFit.width(label)
        let lead = selected ? "\(Self.pointer) " : "  "
        var line: StyledLine = [selected ? .accent(lead + label) : .plain(lead + label)]
        if let note = choice.note, !note.isEmpty, labelRoom - used - 1 >= 4 {
            let shown = TextFit.fit(note, labelRoom - used - 1)
            line.append(.dim(" " + shown))
            used += 1 + TextFit.width(shown)
        }
        if let detail = choice.detail {
            line.append(.plain(String(repeating: " ", count: max(room - used - detail.width, 1))))
            line.append(detail)
        }
        return line
    }

    private func fold(_ line: StyledLine, _ width: Int) -> [StyledLine] {
        guard line.count == 1, let span = line.first else { return [clip(line, width)] }
        return TextFit.wrap(span.text, width).map { [Span(text: $0, style: span.style)] }
    }

    private func clip(_ line: StyledLine, _ width: Int) -> StyledLine {
        var left = width
        var clipped: StyledLine = []
        for span in line where left > 0 {
            let text = TextFit.fit(span.text, left)
            left -= TextFit.width(text)
            clipped.append(Span(text: text, style: span.style))
        }
        return clipped
    }

    private func frame(_ lines: [StyledLine], inner: Int) -> [StyledLine] {
        let rule = String(repeating: "─", count: inner + 2)
        var framed: [StyledLine] = [[.accent("╭\(rule)╮")]]
        for line in lines {
            let used = line.reduce(0) { $0 + $1.width }
            let fill = Span.plain(String(repeating: " ", count: max(inner - used, 0)))
            framed.append([.accent("│"), .plain(" ")] + line + [fill, .plain(" "), .accent("│")])
        }
        framed.append([.accent("╰\(rule)╯")])
        return framed
    }
}

struct DialogLayout: Equatable, Sendable {
    let grid: TerminalGrid
    let choiceRows: [Int: Int]
    let fieldRow: Int?
}
