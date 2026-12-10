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
            case .notALink: "This is not a beta pairing link. Scan the QR code /remote-control shows."
            case .badHost: "The link has no valid host address."
            case .badPort: "The link has an invalid port. It must be a number from 1 to 65535."
            case .badKey: "The link has an invalid key. It must be exactly 32 hexadecimal characters."
            }
        }
    }

    private struct Form {
        let host: String
        let port: String
        let key: String
        let name: String?
    }

    private static let forms = [
        Form(host: "h", port: "p", key: "k", name: nil),
        Form(host: "host", port: "port", key: "key", name: "name"),
    ]

    static func parse(_ text: String) -> Result<PairingLink, Failure> {
        let trimmed = text.trimmingCharacters(in: .whitespacesAndNewlines)
        guard
            let components = URLComponents(string: trimmed),
            components.scheme?.lowercased() == "beta",
            let kind = components.host?.lowercased()
        else {
            return .failure(.notALink)
        }
        let form: Form
        switch kind {
        case "r": form = forms[0]
        case "remote": form = forms[1]
        default: return .failure(.notALink)
        }
        var query: [String: String] = [:]
        for item in components.queryItems ?? [] where query[item.name] == nil {
            query[item.name] = item.value ?? ""
        }
        let host = query[form.host] ?? ""
        guard !host.isEmpty, host.allSatisfy(isHostCharacter) else { return .failure(.badHost) }
        guard let port = Int(query[form.port] ?? ""), (1...65535).contains(port) else { return .failure(.badPort) }
        let key = query[form.key] ?? ""
        guard key.count == 32, key.allSatisfy({ $0.isASCII && $0.isHexDigit }) else { return .failure(.badKey) }
        let name = form.name.flatMap { query[$0] }.flatMap { $0.isEmpty ? nil : $0 } ?? host
        return .success(PairingLink(host: host, port: port, key: key, name: name))
    }

    private static func isHostCharacter(_ character: Character) -> Bool {
        character.isASCII && (character.isLetter || character.isNumber || ".-:%".contains(character))
    }
}
