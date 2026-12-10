import Foundation

struct Timeline: Equatable, Sendable {
    private(set) var info = SessionInfo()
    private(set) var items: [Item] = []
    private(set) var tasks: [TaskEntry] = []
    private(set) var prompts: [Prompt] = []
    private(set) var busy = false
    private(set) var menu = SlashMenu()
    private(set) var modes: [String] = []
    private(set) var queue: [String] = []
    private(set) var note: Panel?
    private(set) var revision = 0
    private var nextID = 0

    var runningAgents: Int {
        guard busy else { return 0 }
        return items.filter(\.isRunningAgent).count
    }

    var agents: Int {
        items.filter(\.isAgent).count
    }

    var changes: DiffCount {
        items.reduce(into: DiffCount()) { total, item in
            guard case .call(let call) = item.body, let diff = call.diff else { return }
            total.add(DiffCount(diff: diff))
        }
    }

    mutating func apply(_ message: SessionMessage, at date: Date) {
        revision += 1
        switch message {
        case .hello(let hello):
            info = hello.info
            menu = hello.menu
            modes = hello.modes
            queue = hello.queue
            items = []
            tasks = []
            prompts = []
            hello.pending.forEach { enqueue($0) }
            hello.items.forEach { apply($0, at: date) }
            setBusy(hello.busy, at: date)
        case .event(let event):
            apply(event, at: date)
        case .busy(let value):
            setBusy(value, at: date)
        case .status(let status):
            announce(from: info.mode, to: status.mode, at: date) { "Switched to \(ModeName.display($0))" }
            announce(from: info.model, to: status.model, at: date) { "Switched to \($0)" }
            info.title = status.title ?? info.title
            info.model = status.model ?? info.model
            info.effort = status.effort ?? info.effort
            info.mode = status.mode ?? info.mode
            info.context = status.context ?? info.context
        case .approve(let approval):
            enqueue(.approval(approval))
        case .ask(let question):
            enqueue(.question(question))
        case .settled(let id):
            settle(id)
        case .menu(let value):
            menu = value
        case .panel(let panel):
            if panel.isNote {
                note = panel
            } else {
                enqueue(.panel(panel))
            }
        case .queue(let items):
            queue = items
        }
    }

    mutating func settle(_ id: Int) {
        prompts.removeAll { $0.id == id }
        revision += 1
    }

    mutating func dismissNote() {
        note = nil
    }

    private mutating func announce(from old: String, to new: String?, at date: Date, _ text: (String) -> String) {
        guard let new, !new.isEmpty, !old.isEmpty, new != old else { return }
        append(.divider(text(new)), at: date)
    }

    private mutating func apply(_ event: Event, at date: Date) {
        switch event {
        case .user(let text, let files):
            append(.user(text, files: files), at: date)
        case .text(let piece):
            if case .text(let current) = items.last?.body {
                items[items.count - 1].body = .text(current + piece)
            } else {
                append(.text(piece), at: date)
            }
        case .thinking(let piece):
            if case .thinking(var thought) = items.last?.body {
                thought.text += piece
                items[items.count - 1].body = .thinking(thought)
            } else {
                append(.thinking(Thought(text: piece, started: date)), at: date)
            }
        case .call(let id, let name, let args, let preview):
            append(.call(ToolCall(id: id, name: name, args: args, preview: preview)), at: date)
        case .result(let id, let ok, let text, let preview):
            guard let index = items.lastIndex(where: { $0.callID == id }), case .call(var call) = items[index].body else { return }
            call.result = ToolResult(ok: ok, text: text, preview: preview)
            items[index].body = .call(call)
        case .note(let text):
            append(.note(text), at: date)
        case .tasks(let list):
            tasks = list
        case .agentStart(let id, let agent, let label, let prompt):
            append(.agent(AgentRun(id: id, agent: agent, label: label, prompt: prompt)), at: date)
        case .agentStep(let id, let step, let tokens):
            updateAgent(id) { run in
                run.step = step
                run.tokens += tokens
                run.record(.step(step))
            }
        case .agentText(let id, let text):
            updateAgent(id) { $0.record(.text(text)) }
        case .agentResult(let id, let ok, let text):
            updateAgent(id) { $0.record(.result(ok: ok, text: text)) }
        case .agentDone(let id, let ok, let text):
            updateAgent(id) { run in
                run.outcome = AgentOutcome(ok: ok, text: text)
            }
        case .error(let text):
            append(.error(text), at: date)
        case .unknown:
            break
        }
    }

    private mutating func append(_ body: ItemBody, at date: Date) {
        closeThought(at: date)
        items.append(Item(id: nextID, date: date, body: body))
        nextID += 1
    }

    private mutating func enqueue(_ prompt: Prompt) {
        guard !prompts.contains(where: { $0.id == prompt.id }) else { return }
        prompts.append(prompt)
    }

    private mutating func setBusy(_ value: Bool, at date: Date) {
        busy = value
        if !value {
            closeThought(at: date)
        }
    }

    private mutating func closeThought(at date: Date) {
        guard case .thinking(var thought) = items.last?.body, thought.ended == nil else { return }
        thought.ended = date
        items[items.count - 1].body = .thinking(thought)
    }

    private mutating func updateAgent(_ id: String, _ change: (inout AgentRun) -> Void) {
        guard let index = items.lastIndex(where: { $0.runningAgent(id) }), case .agent(var run) = items[index].body else { return }
        change(&run)
        items[index].body = .agent(run)
    }
}
