import Foundation

struct Notice: Equatable, Sendable {
    enum Tone: Sendable {
        case info
        case error
    }

    let text: String
    let tone: Tone

    static let offline = Notice(text: "Not connected. Nothing was sent; try again when the connection is back.", tone: .error)
    static let sessionEnded = Notice(text: "The session ended.", tone: .info)
}

enum Reaction: Equatable, Sendable {
    case send(ClientMessage)
    case copy(String)
}

struct RemoteState: Equatable, Sendable {
    private(set) var sessions: [SessionSummary] = []
    private(set) var workspaces: [String] = []
    private(set) var computerName: String?
    private(set) var openSession: String?
    private(set) var starting = false
    private(set) var size: GridSize
    private(set) var screen: TerminalScreen
    private(set) var display: TerminalGrid
    var notice: Notice?

    init(size: GridSize = GridSize(columns: 54, rows: 46)) {
        self.size = size
        screen = TerminalScreen(columns: size.columns, rows: size.rows)
        display = screen.grid
    }

    var openSummary: SessionSummary? {
        sessions.first { $0.id == openSession }
    }

    mutating func open(_ id: String) -> [Reaction] {
        openSession = id
        screen = TerminalScreen(columns: size.columns, rows: size.rows)
        display = screen.grid
        notice = nil
        return [.send(.open(session: id, size: size))]
    }

    mutating func reopen() -> [Reaction] {
        guard let openSession else { return [] }
        return [.send(.open(session: openSession, size: size))]
    }

    mutating func leave() -> [Reaction] {
        guard openSession != nil else { return [] }
        openSession = nil
        return [.send(.close)]
    }

    mutating func beginStart() {
        starting = true
        notice = nil
    }

    mutating func resize(_ size: GridSize) -> [Reaction] {
        guard size != self.size else { return [] }
        self.size = size
        screen.resize(columns: size.columns, rows: size.rows)
        display = screen.grid
        return openSession == nil ? [] : [.send(.size(size))]
    }

    mutating func apply(_ message: ServerMessage) -> [Reaction] {
        switch message {
        case .sessions(let list):
            sessions = list.sessions
            workspaces = list.workspaces
            computerName = list.computer ?? computerName
        case .started(let id):
            starting = false
            return open(id)
        case .closed(let id):
            guard id == openSession else { return [] }
            leave()
            notice = .sessionEnded
        case .error(let text):
            starting = false
            notice = Notice(text: text, tone: .error)
        case .screen(let id, let data):
            guard id == openSession else { return [] }
            let effects = screen.feed(data)
            if !screen.synchronizing {
                display = screen.grid
            }
            return effects.map { effect in
                switch effect {
                case .copy(let text): .copy(text)
                }
            }
        case .unknown:
            break
        }
        return []
    }
}
