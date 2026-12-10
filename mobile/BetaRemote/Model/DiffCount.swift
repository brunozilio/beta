import Foundation

struct DiffCount: Equatable, Sendable {
    var added = 0
    var removed = 0

    init(added: Int = 0, removed: Int = 0) {
        self.added = added
        self.removed = removed
    }

    init(diff: String) {
        for line in diff.split(separator: "\n", omittingEmptySubsequences: false) {
            if line.hasPrefix("+++") || line.hasPrefix("---") {
                continue
            }
            if line.hasPrefix("+") {
                added += 1
            } else if line.hasPrefix("-") {
                removed += 1
            }
        }
    }

    var isEmpty: Bool { added == 0 && removed == 0 }

    mutating func add(_ other: DiffCount) {
        added += other.added
        removed += other.removed
    }
}
