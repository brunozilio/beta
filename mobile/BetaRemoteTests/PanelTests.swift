import XCTest
@testable import BetaRemote

final class PanelTests: XCTestCase {
    private let now = Date(timeIntervalSince1970: 1_000)

    private func decode(_ json: String) throws -> ServerMessage {
        try JSONDecoder().decode(ServerMessage.self, from: Data(json.utf8))
    }

    private func opened(_ messages: [String]) throws -> RemoteState {
        var state = RemoteState()
        state.open("s")
        for message in messages {
            state.apply(try decode(message), at: now)
        }
        return state
    }

    func testPanelWithChoicesWaitsForAReply() throws {
        let state = try opened([#"{"type":"panel","session":"s","id":4,"title":"Model","lines":["now: opus"],"choices":["opus","Back"],"input":null}"#])
        XCTAssertEqual(state.timeline.prompts, [.panel(Panel(id: 4, title: "Model", lines: ["now: opus"], choices: ["opus", "Back"]))])
        XCTAssertNil(state.timeline.note)
    }

    func testPanelAskingForTextIsMarked() throws {
        let state = try opened([#"{"type":"panel","session":"s","id":5,"title":"Rename","lines":[],"choices":[],"input":"text"}"#])
        guard case .panel(let panel) = state.timeline.prompts.first else { return XCTFail("expected a panel") }
        XCTAssertTrue(panel.asksText)
    }

    func testPanelWithIdZeroIsANoteNotAPrompt() throws {
        var state = try opened([#"{"type":"panel","session":"s","id":0,"title":"Effort set to high","lines":[],"choices":[],"input":null}"#])
        XCTAssertTrue(state.timeline.prompts.isEmpty)
        XCTAssertEqual(state.timeline.note?.title, "Effort set to high")
        state.dismissNote()
        XCTAssertNil(state.timeline.note)
    }

    func testSettledClosesAPanel() throws {
        let state = try opened([
            #"{"type":"panel","session":"s","id":4,"title":"Model","choices":["a"]}"#,
            #"{"type":"settled","session":"s","id":4}"#,
        ])
        XCTAssertTrue(state.timeline.prompts.isEmpty)
    }

    func testHelloPendingKeepsAPanel() throws {
        let state = try opened([#"{"type":"hello","session":"s","pending":[{"type":"panel","id":2,"title":"Status","lines":["a"],"choices":["Back"],"input":null}]}"#])
        XCTAssertEqual(state.timeline.prompts.map(\.id), [2])
    }

    func testHelloCarriesModesQueueAndEffort() throws {
        let state = try opened([#"{"type":"hello","session":"s","mode":"default","effort":"high","modes":["default","plan","auto"],"queue":["next"]}"#])
        XCTAssertEqual(state.timeline.modes, ["default", "plan", "auto"])
        XCTAssertEqual(state.timeline.queue, ["next"])
        XCTAssertEqual(state.timeline.info.effort, "high")
    }

    func testQueueMessageReplacesTheQueue() throws {
        let state = try opened([
            #"{"type":"hello","session":"s","queue":["a","b"]}"#,
            #"{"type":"queue","session":"s","items":["b"]}"#,
        ])
        XCTAssertEqual(state.timeline.queue, ["b"])
    }

    func testStatusChangingTheModeAddsASwitchDivider() throws {
        let state = try opened([
            #"{"type":"hello","session":"s","mode":"default","model":"claude-opus-5-5"}"#,
            #"{"type":"status","session":"s","mode":"acceptEdits","effort":"max"}"#,
            #"{"type":"status","session":"s","mode":"acceptEdits"}"#,
            #"{"type":"status","session":"s","model":"claude-fable-5-2"}"#,
        ])
        XCTAssertEqual(state.timeline.items.map(\.body), [.divider("Switched to Accept edits"), .divider("Switched to claude-fable-5-2")])
        XCTAssertEqual(state.timeline.info.effort, "max")
    }

    func testFirstStatusAfterAnEmptyHelloAddsNoDivider() throws {
        let state = try opened([#"{"type":"status","session":"s","mode":"plan"}"#])
        XCTAssertTrue(state.timeline.items.isEmpty)
        XCTAssertEqual(state.timeline.info.mode, "plan")
    }

    func testModeMessageIsEncoded() throws {
        let data = try JSONEncoder().encode(ClientMessage.mode("plan"))
        let object = try JSONSerialization.jsonObject(with: data) as? [String: String]
        XCTAssertEqual(object, ["type": "mode", "mode": "plan"])
    }

    func testClosingAPanelSendsNoChoices() throws {
        let data = try JSONEncoder().encode(ClientMessage.reply(id: 3, choices: []))
        let object = try JSONSerialization.jsonObject(with: data) as? [String: Any]
        XCTAssertEqual(object?["choices"] as? [String], [])
    }

    func testSessionStateIsReadOrDerivedFromBusy() throws {
        let message = try decode(#"{"type":"sessions","sessions":[{"id":"a","state":"waiting","busy":false},{"id":"b","busy":true},{"id":"c"}]}"#)
        guard case .sessions(let list) = message else { return XCTFail("expected sessions") }
        XCTAssertEqual(list.sessions.map(\.state), [.waiting, .working, .idle])
    }
}
