import XCTest
@testable import BetaRemote

final class RemoteStateTests: XCTestCase {
    private let now = Date(timeIntervalSince1970: 1_000)

    func testSessionsMessageReplacesTheListAndWorkspaces() {
        var state = RemoteState()
        state.apply(.sessions(SessionList(sessions: [summary("a")], workspaces: ["/w"])), at: now)
        XCTAssertEqual(state.sessions.map(\.id), ["a"])
        XCTAssertEqual(state.workspaces, ["/w"])
    }

    func testMessagesForAnotherSessionAreIgnored() {
        var state = RemoteState()
        state.open("a")
        state.apply(.session("b", .event(.text("other"))), at: now)
        state.apply(.session("a", .event(.text("mine"))), at: now)
        XCTAssertEqual(state.timeline.items.map(\.body), [.text("mine")])
    }

    func testSessionMessagesAreIgnoredWhenNoneIsOpen() {
        var state = RemoteState()
        state.apply(.session("a", .event(.text("x"))), at: now)
        XCTAssertTrue(state.timeline.items.isEmpty)
    }

    func testStartedOpensTheSessionAndAsksToJoinIt() {
        var state = RemoteState()
        state.beginStart()
        let followUp = state.apply(.started("new"), at: now)
        XCTAssertEqual(followUp, .open(session: "new"))
        XCTAssertEqual(state.openSession, "new")
        XCTAssertFalse(state.starting)
    }

    func testClosedReturnsToTheListWithANote() {
        var state = RemoteState()
        state.open("a")
        state.apply(.session("a", .event(.text("x"))), at: now)
        state.apply(.closed("a"), at: now)
        XCTAssertNil(state.openSession)
        XCTAssertTrue(state.timeline.items.isEmpty)
        XCTAssertEqual(state.notice, .sessionEnded)
    }

    func testClosedForAnotherSessionKeepsTheOpenOne() {
        var state = RemoteState()
        state.open("a")
        state.apply(.closed("b"), at: now)
        XCTAssertEqual(state.openSession, "a")
    }

    func testOpeningAnotherSessionStartsAFreshTimeline() {
        var state = RemoteState()
        state.open("a")
        state.apply(.session("a", .event(.text("x"))), at: now)
        state.open("b")
        XCTAssertTrue(state.timeline.items.isEmpty)
    }

    func testDaemonErrorStopsStartingAndShowsANotice() {
        var state = RemoteState()
        state.beginStart()
        state.apply(.error("No such folder"), at: now)
        XCTAssertFalse(state.starting)
        XCTAssertEqual(state.notice, Notice(text: "No such folder", tone: .error))
    }

    private func summary(_ id: String) -> SessionSummary {
        SessionSummary(id: id, title: "", workspace: "/w", model: "m", state: .idle, origin: "phone")
    }
}
