import Foundation

struct ToolResult: Equatable, Sendable {
    let ok: Bool
    let text: String
    let preview: String?
}

struct ToolCall: Equatable, Sendable {
    let id: Int
    let name: String
    let args: JSONValue
    let preview: String?
    var result: ToolResult?

    var diff: String? { preview ?? result?.preview }
}

struct AgentOutcome: Equatable, Sendable {
    let ok: Bool
    let text: String
}

enum AgentEntry: Equatable, Sendable {
    case step(String)
    case text(String)
    case result(ok: Bool, text: String)
}

struct AgentRun: Equatable, Sendable {
    static let keptEntries = 400

    let id: String
    let agent: String
    let label: String
    let prompt: String
    var step: String?
    var tokens = 0
    var entries: [AgentEntry] = []
    var outcome: AgentOutcome?

    mutating func record(_ entry: AgentEntry) {
        if case .text(let piece) = entry, case .text(let current) = entries.last {
            entries[entries.count - 1] = .text(current + piece)
        } else {
            entries.append(entry)
        }
        if entries.count > Self.keptEntries {
            entries.removeFirst(entries.count - Self.keptEntries)
        }
    }
}

struct Thought: Equatable, Sendable {
    var text: String
    let started: Date
    var ended: Date?
}

enum ItemBody: Equatable, Sendable {
    case user(String, files: [String] = [])
    case text(String)
    case thinking(Thought)
    case call(ToolCall)
    case agent(AgentRun)
    case note(String)
    case error(String)
    case divider(String)
}

struct Item: Identifiable, Equatable, Sendable {
    let id: Int
    let date: Date
    var body: ItemBody

    var isStep: Bool {
        switch body {
        case .user, .note, .error, .divider: false
        default: true
        }
    }

    var isNote: Bool {
        switch body {
        case .note, .error, .divider: true
        default: false
        }
    }

    var isUser: Bool {
        if case .user = body { return true }
        return false
    }

    var isAgent: Bool {
        if case .agent = body { return true }
        return false
    }

    var callID: Int? {
        guard case .call(let call) = body else { return nil }
        return call.id
    }

    var isRunningAgent: Bool {
        guard case .agent(let run) = body else { return false }
        return run.outcome == nil
    }

    func runningAgent(_ id: String) -> Bool {
        guard case .agent(let run) = body else { return false }
        return run.id == id && run.outcome == nil
    }
}
