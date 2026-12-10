import Foundation

enum ModelName {
    static func display(_ raw: String) -> String {
        let parts = raw.split(separator: "-").map(String.init)
        guard parts.count >= 2, parts[0].lowercased() == "claude" else { return raw }
        let family = parts[1].capitalized
        let version = parts.dropFirst(2).prefix { $0.count <= 2 && $0.allSatisfy(\.isNumber) }.joined(separator: ".")
        return version.isEmpty ? family : "\(family) \(version)"
    }
}
