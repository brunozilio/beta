import XCTest
@testable import BetaRemote

final class MenusTests: XCTestCase {
    private let computer = Computer(host: "10.0.0.2", port: 7681, name: "Mac", lastSeen: nil)

    private func session(_ id: String, _ state: SessionState, origin: String = "terminal") -> SessionSummary {
        SessionSummary(id: id, title: "Task \(id)", workspace: "/Users/me/code/\(id)", model: "m", state: state, origin: origin)
    }

    private func context(_ phase: Connection.Phase, sessions: [SessionSummary] = []) -> MenuContext {
        MenuContext(screen: .sessions, computers: [computer], current: computer, phase: phase, sessions: sessions)
    }

    func testSessionRowsShowTheirFolderAndState() {
        let sessions = [session("a", .working), session("b", .waiting), session("c", .idle, origin: "phone")]
        let menu = Menus.build(context(.online, sessions: sessions))
        XCTAssertEqual(menu.dialog.choices.map(\.label), ["New session", "Task a", "Task b", "Task c", "Computers"])
        XCTAssertEqual(menu.dialog.choices[1].note, "~/code/a")
        XCTAssertEqual(menu.dialog.choices.compactMap(\.detail), [.accent("✻ working"), .yellow("needs you"), .dim("idle")])
        XCTAssertEqual(menu.actions[1], .open(sessions[0]))
        XCTAssertEqual(menu.holds[1], nil)
        XCTAssertEqual(menu.holds[3], .ask(.end(sessions[2])))
        XCTAssertEqual(menu.dialog.footer, "↑↓ to move · enter to open · hold to end")
    }

    func testOfflineOffersRetry() {
        let menu = Menus.build(context(.offline, sessions: [session("a", .idle)]))
        XCTAssertEqual(menu.actions, [.retry, .show(.computers)])
        XCTAssertEqual(menu.dialog.body.first?.first?.style.foreground, .indexed(1))
    }

    func testRejectedKeyOffersAScan() {
        let menu = Menus.build(context(.rejected))
        XCTAssertEqual(menu.actions, [.retry, .show(.scan), .show(.computers)])
    }

    func testComputersListPairingChoices() {
        var context = MenuContext(screen: .computers, computers: [computer], current: computer, phase: .online)
        let menu = Menus.build(context)
        XCTAssertEqual(menu.dialog.choices.map(\.label), ["Mac", "Scan QR code", "Enter link", "Back to sessions"])
        XCTAssertEqual(menu.dialog.choices[0].detail, .green("● online"))
        XCTAssertEqual(menu.holds[0], .ask(.forget(computer)))
        XCTAssertEqual(menu.back, .show(.sessions))
        context.current = nil
        context.computers = []
        XCTAssertEqual(Menus.build(context).actions, [.show(.scan), .show(.link)])
    }

    func testNewSessionOffersTheTypedFolderFirst() {
        var context = MenuContext(screen: .newSession, current: computer, phase: .online, workspaces: ["/Users/me/w"])
        XCTAssertEqual(Menus.build(context).actions, [.start("/Users/me/w"), .show(.sessions)])
        context.field = "~/new"
        let menu = Menus.build(context)
        XCTAssertEqual(menu.actions.first, .startTyped)
        XCTAssertEqual(menu.dialog.field?.text, "~/new")
    }

    func testConfirmationReplacesTheScreen() {
        var context = context(.online)
        context.confirm = .forget(computer)
        let menu = Menus.build(context)
        XCTAssertEqual(menu.dialog.title, "Forget Mac?")
        XCTAssertEqual(menu.actions, [.forget(computer), .cancel])
        XCTAssertEqual(menu.back, .cancel)
    }

    func testSelectionIsClamped() {
        var context = context(.online)
        context.selection = 40
        XCTAssertEqual(Menus.build(context).dialog.selected, 1)
    }
}
