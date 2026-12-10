import Foundation

struct ControlSequence: Equatable, Sendable {
    let marker: Character?
    let parameters: [Int]
    let final: Character

    func number(_ index: Int, default fallback: Int) -> Int {
        guard index < parameters.count, parameters[index] > 0 else { return fallback }
        return parameters[index]
    }
}

struct EscapeSequence: Equatable, Sendable {
    enum Kind: Equatable, Sendable {
        case control(ControlSequence)
        case command(String)
        case ignored
    }

    let kind: Kind
    let end: Int

    static func read(_ scalars: [Unicode.Scalar], from start: Int) -> EscapeSequence? {
        let next = start + 1
        guard next < scalars.count else { return nil }
        switch scalars[next] {
        case "[":
            return control(scalars, from: next + 1)
        case "]":
            return string(scalars, from: next + 1) { .command($0) }
        case "P", "X", "^", "_":
            return string(scalars, from: next + 1) { _ in .ignored }
        case "(", ")", "*", "+", "#", "%":
            return next + 1 < scalars.count ? EscapeSequence(kind: .ignored, end: next + 2) : nil
        default:
            return EscapeSequence(kind: .ignored, end: next + 1)
        }
    }

    private static func control(_ scalars: [Unicode.Scalar], from start: Int) -> EscapeSequence? {
        var index = start
        var body = ""
        while index < scalars.count {
            let scalar = scalars[index]
            switch scalar.value {
            case 0x40...0x7E:
                return EscapeSequence(kind: .control(parse(body, final: Character(scalar))), end: index + 1)
            case 0x20...0x3F:
                body.unicodeScalars.append(scalar)
                index += 1
            default:
                return EscapeSequence(kind: .ignored, end: index)
            }
        }
        return nil
    }

    private static func parse(_ body: String, final: Character) -> ControlSequence {
        var text = Substring(body)
        var marker: Character?
        if let first = text.first, "?<>=".contains(first) {
            marker = first
            text = text.dropFirst()
        }
        let numbers = text.split(separator: ";", omittingEmptySubsequences: false).flatMap { field in
            field.split(separator: ":", omittingEmptySubsequences: false).map { Int($0) ?? 0 }
        }
        return ControlSequence(marker: marker, parameters: text.isEmpty ? [] : numbers, final: final)
    }

    private static func string(_ scalars: [Unicode.Scalar], from start: Int, kind: (String) -> Kind) -> EscapeSequence? {
        var index = start
        var body = String.UnicodeScalarView()
        while index < scalars.count {
            let scalar = scalars[index]
            if scalar == "\u{07}" {
                return EscapeSequence(kind: kind(String(body)), end: index + 1)
            }
            if scalar == "\u{1b}" {
                guard index + 1 < scalars.count else { return nil }
                let end = scalars[index + 1] == "\\" ? index + 2 : index + 1
                return EscapeSequence(kind: kind(String(body)), end: end)
            }
            body.append(scalar)
            index += 1
        }
        return nil
    }
}
