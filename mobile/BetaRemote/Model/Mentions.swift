import Foundation

enum Mentions {
    static func ranges(in text: String) -> [Range<String.Index>] {
        var found: [Range<String.Index>] = []
        var index = text.startIndex
        while index < text.endIndex {
            let startsWord = index == text.startIndex || text[text.index(before: index)].isWhitespace
            guard text[index] == "@", startsWord else {
                index = text.index(after: index)
                continue
            }
            let end = text[index...].firstIndex(where: \.isWhitespace) ?? text.endIndex
            found.append(index..<end)
            index = end
        }
        return found
    }

    static func inserting(into text: String) -> String {
        guard let last = text.last, !last.isWhitespace else { return text + "@" }
        return text + " @"
    }
}
