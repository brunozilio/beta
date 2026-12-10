import Foundation

enum SessionTitle {
    static func of(_ session: SessionSummary) -> String {
        if !session.title.isEmpty {
            return session.title
        }
        let folder = folderName(session.workspace)
        return folder.isEmpty ? "New session" : folder
    }

    static func folderName(_ path: String) -> String {
        path.split(separator: "/").last.map(String.init) ?? ""
    }

    static func shortPath(_ path: String) -> String {
        let parts = path.split(separator: "/", omittingEmptySubsequences: false)
        guard parts.count >= 3, parts[0].isEmpty, ["Users", "home"].contains(parts[1]), !parts[2].isEmpty else { return path }
        return (["~"] + parts.dropFirst(3)).joined(separator: "/")
    }
}
