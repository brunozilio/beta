import Foundation

struct DemoSetup {
    var remote: RemoteModel
    var screen = Screen.sessions
    var field = ""
    var computers: [Computer]
    var keyboard = false
}

@MainActor
enum DemoData {
    static let computers = [
        Computer(host: "192.168.1.20", port: 7681, name: "MacBook Pro", lastSeen: .now),
        Computer(host: "192.168.1.31", port: 7681, name: "mac-mini", lastSeen: nil),
    ]

    static let sessions: [SessionSummary] = [
        summary("a1", "Stream the CLI screen to the phone", "/Users/dev/code/beta", .working, origin: "phone"),
        summary("b2", "Fix the flaky reconnect test", "/Users/dev/code/beta", .waiting),
        summary("c3", "Draft the release notes", "/Users/dev/code/site", .idle, origin: "phone"),
        summary("d4", "", "/Users/dev/code/infra", .idle),
    ]

    static let workspaces = ["/Users/dev/code/beta", "/Users/dev/code/site", "/Users/dev/code/infra", "/Users/dev/notes"]

    static func setup(_ arguments: [String]) -> DemoSetup? {
        let flags: [String: (screen: Screen, recording: String?)] = [
            "-demo": (.sessions, "session"),
            "-demo-keyboard": (.sessions, "keyboard"),
            "-demo-menu": (.sessions, "menu"),
            "-demo-dialog": (.sessions, "dialog"),
            "-demo-list": (.sessions, nil),
            "-demo-computers": (.computers, nil),
            "-demo-new": (.newSession, nil),
        ]
        guard let flag = arguments.first(where: { flags[$0] != nil }), let choice = flags[flag] else { return nil }
        var state = RemoteState()
        _ = state.apply(.sessions(SessionList(computer: computers[0].name, sessions: sessions, workspaces: workspaces)))
        if let name = choice.recording, let recording = recording(named: flag == "-demo" ? "screen" : name) ?? recording(named: name) {
            _ = state.resize(recording.size)
            _ = state.open(sessions[0].id)
            _ = state.apply(.screen(session: sessions[0].id, data: recording.data))
        }
        let remote = RemoteModel(demo: computers[0], state: state)
        return DemoSetup(remote: remote, screen: choice.screen, field: choice.screen == .newSession ? "~/code/beta-remote" : "", computers: computers, keyboard: flag == "-demo-keyboard")
    }

    private static func recording(named name: String) -> (size: GridSize, data: String)? {
        let urls = Bundle.main.urls(forResourcesWithExtension: "ans", subdirectory: nil) ?? []
        for url in urls {
            let base = url.deletingPathExtension().lastPathComponent
            let parts = base.split(separator: "-")
            guard parts.first.map(String.init) == name, let data = try? String(contentsOf: url, encoding: .utf8) else { continue }
            let numbers = parts.dropFirst().first?.split(separator: "x").compactMap { Int($0) } ?? []
            let size = numbers.count == 2 ? GridSize(columns: numbers[0], rows: numbers[1]) : GridSize(columns: 54, rows: 46)
            return (size, data)
        }
        return nil
    }

    private static func summary(_ id: String, _ title: String, _ workspace: String, _ state: SessionState, origin: String = "terminal") -> SessionSummary {
        SessionSummary(id: id, title: title, workspace: workspace, model: "opus", state: state, origin: origin)
    }
}
