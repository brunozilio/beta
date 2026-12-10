import Observation
import UIKit

@MainActor
@Observable
final class AppModel {
    private static let fontSizeKey = "terminalFontSize"

    let store = ComputerStore()
    private(set) var remote: RemoteModel?
    private(set) var screen = Screen.computers
    private(set) var selection = 0
    private(set) var field = ""
    private(set) var focused = false
    private(set) var confirm: Confirm?
    private(set) var error: String?
    private(set) var gridSize = GridSize(columns: 54, rows: 46)
    private(set) var fontSize: CGFloat
    private(set) var focusOnOpen = false
    @ObservationIgnored private var demoComputers: [Computer]?

    init(arguments: [String] = ProcessInfo.processInfo.arguments) {
        let saved = UserDefaults.standard.double(forKey: Self.fontSizeKey)
        fontSize = saved > 0 ? TerminalFont.clamped(saved) : TerminalFont.defaultSize
        if let demo = DemoData.setup(arguments) {
            remote = demo.remote
            screen = demo.screen
            field = demo.field
            demoComputers = demo.computers
            focusOnOpen = demo.keyboard
        } else if let computer = store.lastUsed {
            connect(to: computer)
        }
    }

    var computers: [Computer] {
        demoComputers ?? store.computers
    }

    var inSession: Bool {
        screen == .sessions && remote?.state.openSession != nil
    }

    var menu: Menu {
        Menus.build(MenuContext(
            screen: screen,
            computers: computers,
            current: remote?.computer,
            phase: remote?.phase,
            computerName: remote?.state.computerName,
            sessions: remote?.state.sessions ?? [],
            workspaces: remote?.state.workspaces ?? [],
            starting: remote?.state.starting ?? false,
            notice: remote?.state.notice,
            field: field,
            focused: focused,
            selection: selection,
            confirm: confirm,
            error: error
        ))
    }

    func connect(to computer: Computer) {
        guard let key = store.key(for: computer), let endpoint = computer.endpoint(key: key) else {
            error = "The key for \(computer.name) is missing. Scan its QR code again."
            show(.computers)
            return
        }
        remote?.deactivate()
        store.markUsed(computer)
        let store = store
        let remote = RemoteModel(computer: computer, endpoint: endpoint, size: gridSize) { name in store.markSeen(computer, named: name) }
        self.remote = remote
        error = nil
        show(.sessions)
        remote.activate()
    }

    func open(_ url: URL) {
        pair(url.absoluteString)
    }

    func pair(_ text: String) {
        switch PairingLink.parse(text) {
        case .success(let link):
            connect(to: store.save(link))
        case .failure(let failure):
            error = failure.message
            if screen == .scan {
                show(.computers)
            }
        }
    }

    func show(_ screen: Screen) {
        self.screen = screen
        selection = 0
        field = ""
        confirm = nil
        if screen != .computers, screen != .link {
            error = nil
        }
    }

    func leaveSession() {
        remote?.leave()
        selection = 0
    }

    func choose(_ index: Int) {
        let menu = menu
        guard menu.actions.indices.contains(index) else { return }
        selection = index
        perform(menu.actions[index])
    }

    func hold(_ index: Int) {
        let menu = menu
        guard menu.holds.indices.contains(index), let action = menu.holds[index] else { return }
        selection = index
        perform(action)
    }

    func type(_ input: TerminalInput) {
        let menu = menu
        let typing = menu.dialog.field != nil
        switch input {
        case .text(let text) where typing:
            field += text.filter { !$0.isNewline }
            selection = 0
        case .paste(let text) where typing:
            field += text.trimmingCharacters(in: .whitespacesAndNewlines)
            selection = 0
        case .key(.backspace) where typing:
            if !field.isEmpty {
                field.removeLast()
            }
            selection = 0
        case .text(let text) where !typing:
            if let number = Int(text), (1...menu.actions.count).contains(number) {
                choose(number - 1)
            }
        case .key(.enter):
            choose(menu.dialog.selected)
        case .key(.up), .wheel(up: true, _):
            selection = max(menu.dialog.selected - 1, 0)
        case .key(.down), .key(.tab), .wheel(up: false, _):
            selection = min(menu.dialog.selected + 1, max(menu.actions.count - 1, 0))
        case .key(.escape):
            if let back = menu.back {
                perform(back)
            }
        default:
            break
        }
    }

    func focus(_ focused: Bool) {
        self.focused = focused
    }

    func resize(_ size: GridSize) {
        gridSize = size
        remote?.resize(size)
    }

    func setFontSize(_ size: CGFloat) {
        fontSize = TerminalFont.clamped(size)
        UserDefaults.standard.set(Double(fontSize), forKey: Self.fontSizeKey)
    }

    private func perform(_ action: MenuAction) {
        switch action {
        case .connect(let computer):
            if computer.id == remote?.computer.id {
                show(.sessions)
            } else {
                connect(to: computer)
            }
        case .show(let screen):
            show(screen)
        case .connectLink:
            pair(field)
        case .pasteLink:
            if let text = UIPasteboard.general.string {
                field = text.trimmingCharacters(in: .whitespacesAndNewlines)
            }
        case .open(let session):
            remote?.open(session)
        case .start(let workspace):
            remote?.start(in: workspace)
            show(.sessions)
        case .startTyped:
            let typed = field.trimmingCharacters(in: .whitespaces)
            guard !typed.isEmpty else { return }
            remote?.start(in: typed)
            show(.sessions)
        case .retry:
            remote?.retry()
        case .ask(let confirm):
            self.confirm = confirm
            selection = 0
        case .forget(let computer):
            forget(computer)
        case .end(let session):
            remote?.end(session)
            confirm = nil
            selection = 0
        case .cancel:
            confirm = nil
            selection = 0
        }
    }

    private func forget(_ computer: Computer) {
        if remote?.computer.id == computer.id {
            remote?.deactivate()
            remote = nil
        }
        store.forget(computer)
        demoComputers?.removeAll { $0.id == computer.id }
        show(.computers)
    }
}
