import Foundation

struct SessionInfo: Equatable, Sendable {
    var name = ""
    var workspace = ""
    var title = ""
    var model = ""
    var effort = ""
    var mode = ""
    var context = 0
}

struct Hello: Equatable, Sendable {
    var info: SessionInfo
    var busy: Bool
    var items: [Event]
    var pending: [Prompt]
    var menu = SlashMenu()
    var modes: [String] = []
    var queue: [String] = []
}

struct Status: Decodable, Equatable, Sendable {
    var title: String?
    var model: String?
    var effort: String?
    var mode: String?
    var context: Int?
}

struct Approval: Decodable, Equatable, Identifiable, Sendable {
    let id: Int
    let tool: String
    let args: JSONValue
    let preview: String?
}

struct Choice: Decodable, Equatable, Sendable {
    let label: String
    let hint: String?
}

struct Question: Decodable, Equatable, Identifiable, Sendable {
    let id: Int
    let text: String
    let choices: [Choice]
    let multi: Bool
}

enum Prompt: Equatable, Identifiable, Sendable {
    case approval(Approval)
    case question(Question)
    case panel(Panel)

    var id: Int {
        switch self {
        case .approval(let approval): approval.id
        case .question(let question): question.id
        case .panel(let panel): panel.id
        }
    }
}

enum SessionMessage: Equatable, Sendable {
    case hello(Hello)
    case event(Event)
    case busy(Bool)
    case status(Status)
    case approve(Approval)
    case ask(Question)
    case settled(Int)
    case menu(SlashMenu)
    case panel(Panel)
    case queue([String])
}

extension SessionMessage {
    private enum Key: String, CodingKey {
        case type, event, busy, id, items
    }

    static func decode(from decoder: Decoder) throws -> SessionMessage? {
        let container = try decoder.container(keyedBy: Key.self)
        switch try container.decode(String.self, forKey: .type) {
        case "hello": return .hello(try Hello(from: decoder))
        case "event": return .event(try container.decode(Event.self, forKey: .event))
        case "busy": return .busy(try container.decode(Bool.self, forKey: .busy))
        case "status": return .status(try Status(from: decoder))
        case "approve": return .approve(try Approval(from: decoder))
        case "ask": return .ask(try Question(from: decoder))
        case "settled": return .settled(try container.decode(Int.self, forKey: .id))
        case "menu": return .menu(try SlashMenu(from: decoder))
        case "panel": return .panel(try Panel(from: decoder))
        case "queue": return .queue(try container.decodeIfPresent([String].self, forKey: .items) ?? [])
        default: return nil
        }
    }
}

extension Prompt: Decodable {
    init(from decoder: Decoder) throws {
        switch try SessionMessage.decode(from: decoder) {
        case .approve(let approval):
            self = .approval(approval)
        case .ask(let question):
            self = .question(question)
        case .panel(let panel):
            self = .panel(panel)
        default:
            throw DecodingError.dataCorrupted(.init(codingPath: decoder.codingPath, debugDescription: "Not an approval, a question or a panel"))
        }
    }
}

extension Hello: Decodable {
    private enum Key: String, CodingKey {
        case name, workspace, title, model, effort, mode, context, busy, items, pending, menu, modes, queue
    }

    init(from decoder: Decoder) throws {
        let container = try decoder.container(keyedBy: Key.self)
        func text(_ key: Key) throws -> String { try container.decodeIfPresent(String.self, forKey: key) ?? "" }
        info = SessionInfo(
            name: try text(.name),
            workspace: try text(.workspace),
            title: try text(.title),
            model: try text(.model),
            effort: try text(.effort),
            mode: try text(.mode),
            context: try container.decodeIfPresent(Int.self, forKey: .context) ?? 0
        )
        busy = try container.decodeIfPresent(Bool.self, forKey: .busy) ?? false
        items = try container.decodeIfPresent([Event].self, forKey: .items) ?? []
        pending = try container.decodeIfPresent([Prompt].self, forKey: .pending) ?? []
        menu = try container.decodeIfPresent(SlashMenu.self, forKey: .menu) ?? SlashMenu()
        modes = try container.decodeIfPresent([String].self, forKey: .modes) ?? []
        queue = try container.decodeIfPresent([String].self, forKey: .queue) ?? []
    }
}
