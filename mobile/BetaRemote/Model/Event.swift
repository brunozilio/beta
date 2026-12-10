import Foundation

enum TaskStatus: String, Decodable, Sendable {
    case pending
    case running
    case finished
}

struct TaskEntry: Decodable, Equatable, Sendable {
    let content: String
    let status: TaskStatus
}

enum Event: Equatable, Sendable {
    case user(String)
    case text(String)
    case thinking(String)
    case call(id: Int, name: String, args: JSONValue, preview: String?)
    case result(id: Int, ok: Bool, text: String, preview: String?)
    case note(String)
    case tasks([TaskEntry])
    case agentStart(agent: String, label: String, prompt: String)
    case agentStep(label: String, step: String, tokens: Int)
    case agentDone(label: String, ok: Bool, text: String)
    case error(String)
    case unknown
}

extension Event: Decodable {
    private enum Key: String, CodingKey {
        case kind, text, id, name, args, preview, ok, tasks, agent, label, prompt, step, tokens
    }

    init(from decoder: Decoder) throws {
        let container = try decoder.container(keyedBy: Key.self)
        func text(_ key: Key = .text) throws -> String { try container.decode(String.self, forKey: key) }
        func preview() throws -> String? { try container.decodeIfPresent(String.self, forKey: .preview) }
        switch try container.decode(String.self, forKey: .kind) {
        case "user":
            self = .user(try text())
        case "text":
            self = .text(try text())
        case "thinking":
            self = .thinking(try text())
        case "call":
            self = .call(
                id: try container.decode(Int.self, forKey: .id),
                name: try text(.name),
                args: try container.decodeIfPresent(JSONValue.self, forKey: .args) ?? .object([:]),
                preview: try preview()
            )
        case "result":
            self = .result(
                id: try container.decode(Int.self, forKey: .id),
                ok: try container.decode(Bool.self, forKey: .ok),
                text: try container.decodeIfPresent(String.self, forKey: .text) ?? "",
                preview: try preview()
            )
        case "note":
            self = .note(try text())
        case "tasks":
            self = .tasks(try container.decode([TaskEntry].self, forKey: .tasks))
        case "agent_start":
            self = .agentStart(agent: try text(.agent), label: try text(.label), prompt: try text(.prompt))
        case "agent_step":
            self = .agentStep(label: try text(.label), step: try text(.step), tokens: try container.decodeIfPresent(Int.self, forKey: .tokens) ?? 0)
        case "agent_done":
            self = .agentDone(label: try text(.label), ok: try container.decode(Bool.self, forKey: .ok), text: try container.decodeIfPresent(String.self, forKey: .text) ?? "")
        case "error":
            self = .error(try text())
        default:
            self = .unknown
        }
    }
}
