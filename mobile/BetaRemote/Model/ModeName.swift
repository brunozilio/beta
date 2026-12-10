import Foundation

enum ModeName {
    static func display(_ raw: String) -> String {
        let spaced = raw.reduce(into: "") { result, character in
            if character.isUppercase, !result.isEmpty {
                result.append(" ")
            }
            result.append(character == "_" || character == "-" ? " " : character)
        }
        return spaced.prefix(1).uppercased() + spaced.dropFirst().lowercased()
    }

    static func symbol(_ raw: String) -> String {
        let name = raw.lowercased()
        if name.contains("plan") { return "list.bullet.rectangle" }
        if name.contains("accept") || name.contains("edit") { return "chevron.left.forwardslash.chevron.right" }
        if name.contains("auto") { return "bolt" }
        if name.contains("bypass") || name.contains("yolo") { return "exclamationmark.shield" }
        return "hand.raised"
    }
}

enum EffortName {
    static func display(_ raw: String) -> String {
        raw.lowercased() == "xhigh" ? "Extra high" : ModeName.display(raw)
    }
}
