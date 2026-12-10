import Foundation

struct SessionSummary: Decodable, Equatable, Identifiable, Sendable {
    let id: String
    let title: String
    let workspace: String
    let model: String
    let busy: Bool
    let origin: String

    var startedOnPhone: Bool { origin == "phone" }
}

struct SessionList: Equatable, Sendable {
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
        case type, session, sessions, workspaces, text
    }

    init(from decoder: Decoder) throws {
        let container = try decoder.container(keyedBy: Key.self)
        switch try container.decode(String.self, forKey: .type) {
        case "sessions":
            self = .sessions(SessionList(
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
