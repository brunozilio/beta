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

struct RemoteState: Equatable, Sendable {
    private(set) var sessions: [SessionSummary] = []
    private(set) var workspaces: [String] = []
    private(set) var computerName: String?
    private(set) var openSession: String?
    private(set) var timeline = Timeline()
    private(set) var starting = false
    var notice: Notice?

    var openSummary: SessionSummary? {
        sessions.first { $0.id == openSession }
    }

    mutating func open(_ id: String) {
        openSession = id
        timeline = Timeline()
        notice = nil
    }

    mutating func leave() {
        openSession = nil
        timeline = Timeline()
    }

    mutating func beginStart() {
        starting = true
        notice = nil
    }

    mutating func settle(_ id: Int) {
        timeline.settle(id)
    }

    mutating func dismissNote() {
        timeline.dismissNote()
    }

    @discardableResult
    mutating func apply(_ message: ServerMessage, at date: Date) -> ClientMessage? {
        switch message {
        case .sessions(let list):
            sessions = list.sessions
            workspaces = list.workspaces
            computerName = list.computer ?? computerName
        case .started(let id):
            starting = false
            open(id)
            return .open(session: id)
        case .closed(let id):
            guard id == openSession else { return nil }
            leave()
            notice = .sessionEnded
        case .error(let text):
            starting = false
            notice = Notice(text: text, tone: .error)
        case .session(let id, let sessionMessage):
            guard id == openSession else { return nil }
            timeline.apply(sessionMessage, at: date)
        case .unknown:
            break
        }
        return nil
    }
}
