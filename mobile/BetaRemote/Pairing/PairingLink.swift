import Foundation

struct PairingLink: Equatable, Sendable {
    let host: String
    let port: Int
    let key: String
    let name: String

    enum Failure: Error, Equatable {
        case notALink
        case badHost
        case badPort
        case badKey

        var message: String {
            switch self {
            case .notALink: "This is not a beta pairing link. It should start with beta://remote?"
            case .badHost: "The link has no valid host address."
            case .badPort: "The link has an invalid port. It must be a number from 1 to 65535."
            case .badKey: "The link has an invalid key. It must be exactly 32 hexadecimal characters."
            }
        }
    }

    static func parse(_ text: String) -> Result<PairingLink, Failure> {
        let trimmed = text.trimmingCharacters(in: .whitespacesAndNewlines)
        guard
            let components = URLComponents(string: trimmed),
            components.scheme?.lowercased() == "beta",
            components.host?.lowercased() == "remote"
        else {
            return .failure(.notALink)
        }
        var query: [String: String] = [:]
        for item in components.queryItems ?? [] where query[item.name] == nil {
            query[item.name] = item.value ?? ""
        }
        let host = query["host"] ?? ""
        guard !host.isEmpty, host.allSatisfy(isHostCharacter) else { return .failure(.badHost) }
        guard let port = Int(query["port"] ?? ""), (1...65535).contains(port) else { return .failure(.badPort) }
        let key = query["key"] ?? ""
        guard key.count == 32, key.allSatisfy({ $0.isASCII && $0.isHexDigit }) else { return .failure(.badKey) }
        let name = query["name"].flatMap { $0.isEmpty ? nil : $0 } ?? host
        return .success(PairingLink(host: host, port: port, key: key, name: name))
    }

    private static func isHostCharacter(_ character: Character) -> Bool {
        character.isASCII && (character.isLetter || character.isNumber || ".-:%".contains(character))
    }
}
