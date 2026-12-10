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
}
