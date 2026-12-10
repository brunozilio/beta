import Foundation

enum ToolSummary {
    private static let shellTools: Set<String> = ["bash", "shell", "sh", "run"]
    private static let fileTools = ["read", "edit", "write", "create"]
    private static let pathKeys = ["file_path", "path", "file", "filename"]
    private static let preferredKeys = ["description", "pattern", "query", "url", "path", "file_path", "command", "prompt"]

    static func displayName(_ name: String) -> String {
        name.prefix(1).uppercased() + name.dropFirst()
    }

    static func detail(tool: String, args: JSONValue) -> String {
        let lower = tool.lowercased()
        if shellTools.contains(lower) {
            return args["description"]?.string ?? args["command"]?.string ?? ""
        }
        if fileTools.contains(where: lower.contains), let path = filePath(args) {
            return lastComponent(path)
        }
        return firstString(args) ?? ""
    }

    static func input(tool: String, args: JSONValue) -> String {
        if shellTools.contains(tool.lowercased()), let command = args["command"]?.string {
            return command
        }
        return args.compact
    }

    static func approvalTitle(tool: String, args: JSONValue, preview: String?) -> String {
        guard let preview else { return "Allow \(displayName(tool))?" }
        let file = filePath(args).map(lastComponent) ?? displayName(tool)
        return createsFile(tool: tool, diff: preview) ? "Create \(file)?" : "Edit \(file)?"
    }

    static func createsFile(tool: String, diff: String) -> Bool {
        if diff.contains("--- /dev/null") {
            return true
        }
        let lower = tool.lowercased()
        let removes = diff.split(separator: "\n").contains { $0.hasPrefix("-") && !$0.hasPrefix("---") }
        return (lower.contains("write") || lower.contains("create")) && !removes
    }

    private static func filePath(_ args: JSONValue) -> String? {
        pathKeys.lazy.compactMap { args[$0]?.string }.first
    }

    private static func firstString(_ args: JSONValue) -> String? {
        preferredKeys.lazy.compactMap { args[$0]?.string }.first ?? args.stringFields.first?.value
    }

    private static func lastComponent(_ path: String) -> String {
        path.split(separator: "/").last.map(String.init) ?? path
    }
}
