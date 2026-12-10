import Foundation

enum TokenCount {
    static func estimate(_ text: String) -> String {
        format((text.utf8.count + 3) / 4)
    }

    static func format(_ tokens: Int) -> String {
        tokens >= 1000 ? String(format: "%.1fk", Double(tokens) / 1000) : "\(tokens)"
    }
}
