import XCTest
@testable import BetaRemote

final class RemoteStateTests: XCTestCase {
    private let size = GridSize(columns: 10, rows: 4)

    private func summary(_ id: String) -> SessionSummary {
        SessionSummary(id: id, title: "T", workspace: "/w", model: "m", state: .idle, origin: "phone")
    }

    func testSessionsReplaceTheListAndKeepTheComputerName() {
        var state = RemoteState(size: size)
        _ = state.apply(.sessions(SessionList(computer: "Mac", sessions: [summary("a")], workspaces: ["/w"])))
        _ = state.apply(.sessions(SessionList(computer: nil, sessions: [], workspaces: [])))
        XCTAssertEqual(state.computerName, "Mac")
        XCTAssertTrue(state.sessions.isEmpty)
    }

    func testOpeningSendsOpenWithTheGrid() {
        var state = RemoteState(size: size)
        XCTAssertEqual(state.open("a"), [.send(.open(session: "a", size: size))])
        XCTAssertEqual(state.openSession, "a")
        XCTAssertEqual(state.display.columns, 10)
        XCTAssertEqual(state.reopen(), [.send(.open(session: "a", size: size))])
    }

    func testLeavingClosesTheOpenSessionOnce() {
        var state = RemoteState(size: size)
        _ = state.open("a")
        XCTAssertEqual(state.leave(), [.send(.close)])
        XCTAssertNil(state.openSession)
        XCTAssertEqual(state.leave(), [])
    }

    func testReopenWithoutASessionSendsNothing() {
        var state = RemoteState(size: size)
        XCTAssertEqual(state.reopen(), [])
    }

    func testStartedOpensTheNewSession() {
        var state = RemoteState(size: size)
        state.beginStart()
        XCTAssertTrue(state.starting)
        XCTAssertEqual(state.apply(.started("n")), [.send(.open(session: "n", size: size))])
        XCTAssertFalse(state.starting)
        XCTAssertEqual(state.openSession, "n")
    }

    func testResizeSendsSizeOnlyWhileASessionIsOpenAndOnlyOnChange() {
        var state = RemoteState(size: size)
        let bigger = GridSize(columns: 20, rows: 8)
        XCTAssertEqual(state.resize(bigger), [])
        XCTAssertEqual(state.size, bigger)
        _ = state.open("a")
        XCTAssertEqual(state.resize(bigger), [])
        XCTAssertEqual(state.resize(size), [.send(.size(size))])
        XCTAssertEqual(state.display.rows, 4)
    }

    func testResizeKeepsTheCellsThatStillFit() {
        var state = RemoteState(size: size)
        _ = state.open("a")
        _ = state.apply(.screen(session: "a", data: "\u{1b}[1;1Hhello"))
        _ = state.resize(GridSize(columns: 3, rows: 2))
        XCTAssertEqual(state.display.text(ofRow: 0), "hel")
    }

    func testScreenForTheOpenSessionDraws() {
        var state = RemoteState(size: size)
        _ = state.open("a")
        XCTAssertEqual(state.apply(.screen(session: "a", data: "\u{1b}[2;1H\u{1b}[2Kok")), [])
        XCTAssertEqual(state.display.text(ofRow: 1), "ok        ")
    }

    func testScreenForAnotherSessionIsIgnored() {
        var state = RemoteState(size: size)
        _ = state.open("a")
        _ = state.apply(.screen(session: "b", data: "\u{1b}[1;1Hx"))
        XCTAssertEqual(state.display.text(ofRow: 0), "          ")
    }

    func testSynchronizedUpdateShowsOnlyWhenComplete() {
        var state = RemoteState(size: size)
        _ = state.open("a")
        _ = state.apply(.screen(session: "a", data: "\u{1b}[?2026h\u{1b}[1;1Hone"))
        XCTAssertEqual(state.display.text(ofRow: 0), "          ")
        _ = state.apply(.screen(session: "a", data: "\u{1b}[2;1Htwo\u{1b}[?2026l"))
        XCTAssertEqual(state.display.text(ofRow: 0), "one       ")
        XCTAssertEqual(state.display.text(ofRow: 1), "two       ")
    }

    func testCopyBecomesAReaction() {
        var state = RemoteState(size: size)
        _ = state.open("a")
        XCTAssertEqual(state.apply(.screen(session: "a", data: "\u{1b}]52;c;aGVsbG8=\u{07}")), [.copy("hello")])
    }

    func testClosingTheOpenSessionLeavesWithANotice() {
        var state = RemoteState(size: size)
        _ = state.open("a")
        _ = state.apply(.closed("b"))
        XCTAssertEqual(state.openSession, "a")
        _ = state.apply(.closed("a"))
        XCTAssertNil(state.openSession)
        XCTAssertEqual(state.notice, .sessionEnded)
    }

    func testErrorStopsStartingAndShowsANotice() {
        var state = RemoteState(size: size)
        state.beginStart()
        _ = state.apply(.error("no folder"))
        XCTAssertFalse(state.starting)
        XCTAssertEqual(state.notice, Notice(text: "no folder", tone: .error))
    }
}
