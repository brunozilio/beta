import Foundation

enum ApprovalAnswer: String, Encodable, Sendable {
    case yes
    case always
    case no
}

enum ClientMessage: Equatable, Sendable {
    case open(session: String)
    case start(workspace: String)
    case end(session: String)
    case send(String)
    case answer(id: Int, answer: ApprovalAnswer)
    case reply(id: Int, choices: [String]?)
    case mode(String)
    case interrupt
    case stopAgent(id: String)
}

extension ClientMessage: Encodable {
    private enum Key: String, CodingKey {
        case type, session, workspace, text, id, answer, choices, mode
    }

    func encode(to encoder: Encoder) throws {
        var container = encoder.container(keyedBy: Key.self)
        switch self {
        case .open(let session):
            try container.encode("open", forKey: .type)
            try container.encode(session, forKey: .session)
        case .start(let workspace):
            try container.encode("start", forKey: .type)
            try container.encode(workspace, forKey: .workspace)
        case .end(let session):
            try container.encode("end", forKey: .type)
            try container.encode(session, forKey: .session)
        case .send(let text):
            try container.encode("send", forKey: .type)
            try container.encode(text, forKey: .text)
        case .answer(let id, let answer):
            try container.encode("answer", forKey: .type)
            try container.encode(id, forKey: .id)
            try container.encode(answer, forKey: .answer)
        case .reply(let id, let choices):
            try container.encode("reply", forKey: .type)
            try container.encode(id, forKey: .id)
            if let choices {
                try container.encode(choices, forKey: .choices)
            } else {
                try container.encodeNil(forKey: .choices)
            }
        case .mode(let name):
            try container.encode("mode", forKey: .type)
            try container.encode(name, forKey: .mode)
        case .interrupt:
            try container.encode("interrupt", forKey: .type)
        case .stopAgent(let id):
            try container.encode("stop_agent", forKey: .type)
            try container.encode(id, forKey: .id)
        }
    }
}
