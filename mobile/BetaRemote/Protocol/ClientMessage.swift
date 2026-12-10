import Foundation

enum ClientMessage: Equatable, Sendable {
    case open(session: String, size: GridSize)
    case size(GridSize)
    case keys(String)
    case start(workspace: String)
    case end(session: String)
    case close
}

extension ClientMessage: Encodable {
    private enum Key: String, CodingKey {
        case type, session, columns, rows, data, workspace
    }

    func encode(to encoder: Encoder) throws {
        var container = encoder.container(keyedBy: Key.self)
        switch self {
        case .open(let session, let size):
            try container.encode("open", forKey: .type)
            try container.encode(session, forKey: .session)
            try container.encode(size.columns, forKey: .columns)
            try container.encode(size.rows, forKey: .rows)
        case .size(let size):
            try container.encode("size", forKey: .type)
            try container.encode(size.columns, forKey: .columns)
            try container.encode(size.rows, forKey: .rows)
        case .keys(let data):
            try container.encode("keys", forKey: .type)
            try container.encode(data, forKey: .data)
        case .start(let workspace):
            try container.encode("start", forKey: .type)
            try container.encode(workspace, forKey: .workspace)
        case .end(let session):
            try container.encode("end", forKey: .type)
            try container.encode(session, forKey: .session)
        case .close:
            try container.encode("close", forKey: .type)
        }
    }
}
