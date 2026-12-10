import Foundation
import Observation

@MainActor
@Observable
final class RemoteModel {
    let computer: Computer
    private(set) var state = RemoteState()
    private(set) var phase: Connection.Phase
    @ObservationIgnored private let connection: Connection?
    @ObservationIgnored private let onSeen: @MainActor (String?) -> Void

    init(computer: Computer, endpoint: URL, onSeen: @escaping @MainActor (String?) -> Void) {
        self.computer = computer
        self.onSeen = onSeen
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

    var timeline: Timeline { state.timeline }

    var computerName: String { state.computerName ?? computer.name }

    func activate() {
        connection?.resume()
    }

    func deactivate() {
        connection?.stop()
    }

    func open(_ session: SessionSummary) {
        state.open(session.id)
        _ = connection?.send(.open(session: session.id))
    }

    func leave() {
        state.leave()
    }

    func start(in workspace: String) -> Bool {
        guard deliver(.start(workspace: workspace)) else { return false }
        state.beginStart()
        return true
    }

    func end(_ session: SessionSummary) {
        _ = deliver(.end(session: session.id))
    }

    func send(_ text: String) -> Bool {
        let trimmed = text.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !trimmed.isEmpty else { return false }
        return deliver(.send(trimmed))
    }

    func answer(_ approval: Approval, with answer: ApprovalAnswer) {
        if deliver(.answer(id: approval.id, answer: answer)) {
            state.settle(approval.id)
        }
    }

    func reply(to question: Question, with choices: [String]?) {
        if deliver(.reply(id: question.id, choices: choices)) {
            state.settle(question.id)
        }
    }

    func reply(to panel: Panel, with choice: String?) {
        if deliver(.reply(id: panel.id, choices: choice.map { [$0] } ?? [])) {
            state.settle(panel.id)
        }
    }

    func choose(mode: String) {
        _ = deliver(.mode(mode))
    }

    func dismissNote() {
        state.dismissNote()
    }

    func interrupt() {
        _ = deliver(.interrupt)
    }

    func stopAgent(_ id: String) {
        _ = deliver(.stopAgent(id: id))
    }

    func dismissNotice() {
        state.notice = nil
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

    private func receive(_ message: ServerMessage) {
        if let followUp = state.apply(message, at: .now) {
            _ = connection?.send(followUp)
        }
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
        if let session = state.openSession {
            _ = connection?.send(.open(session: session))
        }
    }
}
