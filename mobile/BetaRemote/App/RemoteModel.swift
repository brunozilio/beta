import Observation
import UIKit

@MainActor
@Observable
final class RemoteModel {
    let computer: Computer
    private(set) var state: RemoteState
    private(set) var phase: Connection.Phase
    @ObservationIgnored private let connection: Connection?
    @ObservationIgnored private let onSeen: @MainActor (String?) -> Void

    init(computer: Computer, endpoint: URL, size: GridSize, onSeen: @escaping @MainActor (String?) -> Void) {
        self.computer = computer
        self.onSeen = onSeen
        state = RemoteState(size: size)
        phase = .connecting
        let connection = Connection(endpoint: endpoint)
        self.connection = connection
        connection.onMessage = { [weak self] message in self?.receive(message) }
        connection.onPhase = { [weak self] phase in self?.change(to: phase) }
    }

    init(demo computer: Computer, state: RemoteState) {
        self.computer = computer
        self.state = state
        phase = .online
        connection = nil
        onSeen = { _ in }
    }

    func activate() {
        connection?.resume()
    }

    func deactivate() {
        connection?.stop()
    }

    func retry() {
        connection?.stop()
        connection?.resume()
    }

    func open(_ session: SessionSummary) {
        perform(state.open(session.id))
    }

    func leave() {
        perform(state.leave())
    }

    func start(in workspace: String) {
        guard deliver(.start(workspace: workspace)) else { return }
        state.beginStart()
    }

    func end(_ session: SessionSummary) {
        _ = deliver(.end(session: session.id))
    }

    func send(_ input: TerminalInput) {
        _ = connection?.send(.keys(input.bytes))
    }

    func resize(_ size: GridSize) {
        perform(state.resize(size))
    }

    private func deliver(_ message: ClientMessage) -> Bool {
        guard connection?.send(message) == true else {
            state.notice = .offline
            return false
        }
        if state.notice == .offline {
            state.notice = nil
        }
        return true
    }

    private func perform(_ reactions: [Reaction]) {
        for reaction in reactions {
            switch reaction {
            case .send(let message): _ = connection?.send(message)
            case .copy(let text): UIPasteboard.general.string = text
            }
        }
    }

    private func receive(_ message: ServerMessage) {
        perform(state.apply(message))
        if case .sessions(let list) = message, let name = list.computer {
            onSeen(name)
        }
    }

    private func change(to phase: Connection.Phase) {
        self.phase = phase
        guard phase == .online else { return }
        onSeen(state.computerName)
        if state.notice == .offline {
            state.notice = nil
        }
        perform(state.reopen())
    }
}
