import Foundation

struct Computer: Codable, Identifiable, Hashable, Sendable {
    let host: String
    let port: Int
    var name: String
    var lastSeen: Date?

    var id: String { address }

    var address: String {
        host.contains(":") ? "[\(host)]:\(port)" : "\(host):\(port)"
    }

    func endpoint(key: String) -> URL? {
        URL(string: "ws://\(address)/remote?key=\(key)")
    }
}
