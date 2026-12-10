import Foundation

enum SessionState: String, Equatable, Sendable {
    case working
    case waiting
    case idle
}

struct SessionSummary: Equatable, Identifiable, Sendable {
    let id: String
    let title: String
    let workspace: String
    let model: String
    let state: SessionState
    let origin: String

    var busy: Bool { state == .working }
    var startedOnPhone: Bool { origin == "phone" }
}

extension SessionSummary: Decodable {
    private enum Key: String, CodingKey {
        case id, title, workspace, model, busy, state, origin
    }

    init(from decoder: Decoder) throws {
        let container = try decoder.container(keyedBy: Key.self)
        id = try container.decode(String.self, forKey: .id)
        title = try container.decodeIfPresent(String.self, forKey: .title) ?? ""
        workspace = try container.decodeIfPresent(String.self, forKey: .workspace) ?? ""
        model = try container.decodeIfPresent(String.self, forKey: .model) ?? ""
        origin = try container.decodeIfPresent(String.self, forKey: .origin) ?? ""
        let busy = try container.decodeIfPresent(Bool.self, forKey: .busy) ?? false
        let named = try container.decodeIfPresent(String.self, forKey: .state).flatMap(SessionState.init(rawValue:))
        state = named ?? (busy ? .working : .idle)
    }
}

struct SessionList: Equatable, Sendable {
    var computer: String?
    var sessions: [SessionSummary]
    var workspaces: [String]
}

enum ServerMessage: Equatable, Sendable {
    case sessions(SessionList)
    case started(String)
    case closed(String)
    case error(String)
    case session(String, SessionMessage)
    case unknown
}

extension ServerMessage: Decodable {
    private enum Key: String, CodingKey {
        case type, session, sessions, workspaces, text, computer
    }

    init(from decoder: Decoder) throws {
        let container = try decoder.container(keyedBy: Key.self)
        switch try container.decode(String.self, forKey: .type) {
        case "sessions":
            self = .sessions(SessionList(
                computer: try container.decodeIfPresent(String.self, forKey: .computer).flatMap { $0.isEmpty ? nil : $0 },
                sessions: try container.decodeIfPresent([SessionSummary].self, forKey: .sessions) ?? [],
                workspaces: try container.decodeIfPresent([String].self, forKey: .workspaces) ?? []
            ))
        case "started":
            self = .started(try container.decode(String.self, forKey: .session))
        case "closed":
            self = .closed(try container.decode(String.self, forKey: .session))
        case "error":
            self = .error(try container.decode(String.self, forKey: .text))
        default:
            guard
                let session = try container.decodeIfPresent(String.self, forKey: .session),
                let message = try SessionMessage.decode(from: decoder)
            else {
                self = .unknown
                return
            }
            self = .session(session, message)
        }
    }
}
