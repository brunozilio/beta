import Foundation

enum Screen: Equatable, Sendable {
    case computers
    case scan
    case link
    case sessions
    case newSession
}

enum Confirm: Equatable, Sendable {
    case forget(Computer)
    case end(SessionSummary)
}

enum MenuAction: Equatable, Sendable {
    case connect(Computer)
    case show(Screen)
    case connectLink
    case pasteLink
    case open(SessionSummary)
    case start(String)
    case startTyped
    case retry
    case ask(Confirm)
    case forget(Computer)
    case end(SessionSummary)
    case cancel
}

struct Menu: Equatable, Sendable {
    var dialog: CLIDialog
    var actions: [MenuAction]
    var holds: [MenuAction?]
    var back: MenuAction?
}

struct MenuContext: Equatable, Sendable {
    var screen = Screen.computers
    var computers: [Computer] = []
    var current: Computer?
    var phase: Connection.Phase?
    var computerName: String?
    var sessions: [SessionSummary] = []
    var workspaces: [String] = []
    var starting = false
    var notice: Notice?
    var field = ""
    var focused = false
    var selection = 0
    var confirm: Confirm?
    var error: String?
}

enum Menus {
    private struct Builder {
        var choices: [DialogChoice] = []
        var actions: [MenuAction] = []
        var holds: [MenuAction?] = []

        mutating func add(_ label: String, note: String? = nil, detail: Span? = nil, hint: String? = nil, _ action: MenuAction, hold: MenuAction? = nil) {
            choices.append(DialogChoice(label: label, note: note, detail: detail, hint: hint))
            actions.append(action)
            holds.append(hold)
        }
    }

    static func build(_ context: MenuContext) -> Menu {
        if let confirm = context.confirm {
            return confirmation(confirm, context)
        }
        switch context.screen {
        case .computers, .scan: return computers(context)
        case .link: return link(context)
        case .sessions: return sessions(context)
        case .newSession: return newSession(context)
        }
    }

    static func status(_ phase: Connection.Phase) -> Span {
        switch phase {
        case .online: .green("● online")
        case .connecting: .yellow("● connecting…")
        case .reconnecting: .yellow("● reconnecting…")
        case .offline: .red("● offline")
        case .rejected: .red("● key refused")
        }
    }

    static func state(_ state: SessionState) -> Span {
        switch state {
        case .working: .accent("✻ working")
        case .waiting: .yellow("needs you")
        case .idle: .dim("idle")
        }
    }

    private static func heading(_ context: MenuContext) -> [StyledLine] {
        let detail = context.current.map { "  \(context.computerName ?? $0.name) · \($0.address)" } ?? "  remote control for beta"
        return [[.accent("✻"), .plain(" "), .bold("beta remote")], [.dim(detail)]]
    }

    private static func finish(_ builder: Builder, _ context: MenuContext, title: String, body: [StyledLine], field: DialogField? = nil, footer: String, back: MenuAction?) -> Menu {
        let selected = min(max(context.selection, 0), max(builder.choices.count - 1, 0))
        let dialog = CLIDialog(heading: heading(context), title: title, body: body, field: field, choices: builder.choices, selected: selected, footer: footer)
        return Menu(dialog: dialog, actions: builder.actions, holds: builder.holds, back: back)
    }

    private static func errorLines(_ context: MenuContext) -> [StyledLine] {
        context.error.map { [[.red($0)]] } ?? []
    }

    private static func computers(_ context: MenuContext) -> Menu {
        var builder = Builder()
        for computer in context.computers {
            let detail = computer.id == context.current?.id ? context.phase.map(status) : nil
            builder.add(computer.name, note: computer.address, detail: detail, .connect(computer), hold: .ask(.forget(computer)))
        }
        builder.add("Scan QR code", note: "from /remote-control", .show(.scan))
        builder.add("Enter link", note: "paste a beta:// link", .show(.link))
        if context.current != nil {
            builder.add("Back to sessions", .show(.sessions))
        }
        var body: [StyledLine] = []
        if context.computers.isEmpty {
            body.append([.dim("Run /remote-control in beta on your computer, then scan the QR code it shows.")])
        }
        body += errorLines(context)
        let footer = context.computers.isEmpty ? "↑↓ to move · enter to open" : "↑↓ to move · enter to open · hold to forget"
        return finish(builder, context, title: "Computers", body: body, footer: footer, back: context.current == nil ? nil : .show(.sessions))
    }

    private static func link(_ context: MenuContext) -> Menu {
        var builder = Builder()
        builder.add("Connect", .connectLink)
        builder.add("Paste from clipboard", .pasteLink)
        builder.add("Back", .show(.computers))
        let field = DialogField(label: "Link:", text: context.field, placeholder: "beta://r?h=…&p=…&k=…", focused: context.focused)
        let body: [StyledLine] = [[.dim("Paste the link /remote-control prints, or type it.")]] + errorLines(context)
        return finish(builder, context, title: "Enter link", body: body, field: field, footer: "tap the link line to type · enter to connect · esc to go back", back: .show(.computers))
    }

    private static func sessions(_ context: MenuContext) -> Menu {
        var builder = Builder()
        let name = context.computerName ?? context.current?.name ?? "the computer"
        var body: [StyledLine] = []
        switch context.phase {
        case .connecting:
            body.append([.yellow("Connecting to \(name)…")])
        case .reconnecting:
            body.append([.yellow("Lost \(name). Reconnecting…")])
        case .offline:
            body.append([.red("Can't reach \(name). Check that it's awake and on the same network.")])
        case .rejected:
            body.append([.red("\(name) refused this phone's key. Scan its QR code again.")])
        case .online, nil:
            break
        }
        let reachable = context.phase != .offline && context.phase != .rejected
        if context.starting {
            body.append([.accent("✻ Starting a session…")])
        }
        if let notice = context.notice {
            body.append([notice.tone == .error ? .red(notice.text) : .dim(notice.text)])
        }
        if reachable {
            builder.add("New session", note: "start beta in a folder", .show(.newSession))
            for session in context.sessions {
                builder.add(
                    SessionTitle.of(session),
                    note: SessionTitle.shortPath(session.workspace),
                    detail: state(session.state),
                    .open(session),
                    hold: session.startedOnPhone ? .ask(.end(session)) : nil
                )
            }
            if context.phase == .online, context.sessions.isEmpty {
                body.append([.dim("No sessions yet. Start one, or run beta on \(name).")])
            }
        } else {
            builder.add("Retry", .retry)
            if context.phase == .rejected {
                builder.add("Scan QR code", .show(.scan))
            }
        }
        builder.add("Computers", note: "switch or pair", .show(.computers))
        let footer = context.sessions.contains(where: \.startedOnPhone) && reachable ? "↑↓ to move · enter to open · hold to end" : "↑↓ to move · enter to open"
        return finish(builder, context, title: "Sessions", body: body, footer: footer, back: nil)
    }

    private static func newSession(_ context: MenuContext) -> Menu {
        var builder = Builder()
        let typed = context.field.trimmingCharacters(in: .whitespaces)
        if !typed.isEmpty {
            builder.add("Start in \(SessionTitle.shortPath(typed))", .startTyped)
        }
        for workspace in context.workspaces {
            builder.add(SessionTitle.folderName(workspace), note: SessionTitle.shortPath(workspace), .start(workspace))
        }
        builder.add("Back", .show(.sessions))
        let name = context.computerName ?? context.current?.name ?? "the computer"
        let field = DialogField(label: "Folder:", text: context.field, placeholder: "tap here to type a path", focused: context.focused)
        var body: [StyledLine] = [[.dim("Start beta in a folder on \(name).")]]
        if let notice = context.notice, notice.tone == .error {
            body.append([.red(notice.text)])
        }
        return finish(builder, context, title: "New session", body: body, field: field, footer: "↑↓ to move · enter to start · esc to go back", back: .show(.sessions))
    }

    private static func confirmation(_ confirm: Confirm, _ context: MenuContext) -> Menu {
        var builder = Builder()
        switch confirm {
        case .forget(let computer):
            builder.add("Forget", .forget(computer))
            builder.add("Cancel", .cancel)
            let body: [StyledLine] = [[.dim("To connect again you'll need to scan its QR code.")]]
            return finish(builder, context, title: "Forget \(computer.name)?", body: body, footer: "enter to confirm · esc to cancel", back: .cancel)
        case .end(let session):
            builder.add("End session", .end(session))
            builder.add("Cancel", .cancel)
            let body: [StyledLine] = [[.plain(SessionTitle.of(session))], [.dim(SessionTitle.shortPath(session.workspace))]]
            return finish(builder, context, title: "End this session?", body: body, footer: "enter to confirm · esc to cancel", back: .cancel)
        }
    }
}
