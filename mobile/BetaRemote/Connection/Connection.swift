import Foundation

@MainActor
final class Connection {
    enum Phase: Equatable, Sendable {
        case connecting
        case online
        case reconnecting
        case offline
        case rejected
    }

    private enum Outcome {
        case dropped(wasOnline: Bool)
        case rejected
    }

    var onMessage: @MainActor (ServerMessage) -> Void = { _ in }
    var onPhase: @MainActor (Phase) -> Void = { _ in }

    private let endpoint: URL
    private let session: URLSession
    private var socket: URLSessionWebSocketTask?
    private var loop: Task<Void, Never>?
    private var online = false

    init(endpoint: URL) {
        self.endpoint = endpoint
        let configuration = URLSessionConfiguration.default
        configuration.timeoutIntervalForRequest = 30
        configuration.waitsForConnectivity = false
        session = URLSession(configuration: configuration)
    }

    func resume() {
        guard !online, socket == nil else { return }
        start()
    }

    func stop() {
        loop?.cancel()
        loop = nil
        closeSocket()
        onPhase(.offline)
    }

    func send(_ message: ClientMessage) -> Bool {
        guard online, let socket, let data = try? JSONEncoder().encode(message), let text = String(data: data, encoding: .utf8) else {
            return false
        }
        socket.send(.string(text)) { _ in }
        return true
    }

    private func start() {
        loop?.cancel()
        closeSocket()
        loop = Task { await run() }
    }

    private func closeSocket() {
        socket?.cancel(with: .goingAway, reason: nil)
        socket = nil
        online = false
    }

    private func run() async {
        var delay = 1.0
        var failures = 0
        onPhase(.connecting)
        while !Task.isCancelled {
            switch await connectOnce() {
            case .rejected:
                onPhase(.rejected)
                return
            case .dropped(let wasOnline):
                if wasOnline {
                    delay = 1
                    failures = 0
                }
                failures += 1
            }
            if Task.isCancelled { return }
            onPhase(failures > 3 ? .offline : .reconnecting)
            try? await Task.sleep(for: .seconds(delay))
            delay = min(delay * 2, 15)
        }
    }

    private func connectOnce() async -> Outcome {
        let socket = session.webSocketTask(with: endpoint)
        self.socket = socket
        socket.resume()
        let pinger = Task {
            while !Task.isCancelled {
                try? await Task.sleep(for: .seconds(20))
                socket.sendPing { _ in }
            }
        }
        defer {
            pinger.cancel()
            socket.cancel(with: .goingAway, reason: nil)
            if self.socket === socket {
                self.socket = nil
                online = false
            }
        }
        var wasOnline = false
        do {
            while true {
                let message = try await socket.receive()
                guard self.socket === socket else { return .dropped(wasOnline: wasOnline) }
                if !wasOnline {
                    wasOnline = true
                    online = true
                    onPhase(.online)
                }
                if let decoded = decode(message) {
                    onMessage(decoded)
                }
            }
        } catch {
            if (socket.response as? HTTPURLResponse)?.statusCode == 401 {
                return .rejected
            }
            return .dropped(wasOnline: wasOnline)
        }
    }

    private func decode(_ message: URLSessionWebSocketTask.Message) -> ServerMessage? {
        let data: Data
        switch message {
        case .string(let text): data = Data(text.utf8)
        case .data(let bytes): data = bytes
        @unknown default: return nil
        }
        return try? JSONDecoder().decode(ServerMessage.self, from: data)
    }
}
