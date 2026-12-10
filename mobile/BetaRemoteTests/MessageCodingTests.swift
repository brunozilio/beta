import XCTest
@testable import BetaRemote

final class MessageCodingTests: XCTestCase {
    private func decode(_ json: String) throws -> ServerMessage {
        try JSONDecoder().decode(ServerMessage.self, from: Data(json.utf8))
    }

    private func encode(_ message: ClientMessage) throws -> [String: Any] {
        let data = try JSONEncoder().encode(message)
        return try XCTUnwrap(JSONSerialization.jsonObject(with: data) as? [String: Any])
    }

    func testHelloWithHistoryAndPendingDecodes() throws {
        let message = try decode("""
        {"type":"hello","session":"s1","name":"Mac","workspace":"/w","title":"T","model":"m","mode":"default","context":12,"busy":false,
         "items":[{"kind":"user","text":"hi"},{"kind":"call","id":1,"name":"bash","args":{"command":"ls"},"preview":null},{"kind":"usage","input":1,"output":2}],
         "pending":[{"type":"ask","session":"s1","id":3,"text":"Pick","choices":[{"label":"A","hint":"first"}],"multi":false}]}
        """)
        guard case .session("s1", .hello(let hello)) = message else { return XCTFail("expected hello") }
        XCTAssertEqual(hello.info.context, 12)
        XCTAssertEqual(hello.items, [.user("hi"), .call(id: 1, name: "bash", args: .object(["command": .string("ls")]), preview: nil), .unknown])
        XCTAssertEqual(hello.pending.map(\.id), [3])
    }

    func testDaemonMessagesDecode() throws {
        let list = try decode(#"{"type":"sessions","sessions":[{"id":"a","title":"","workspace":"/w","model":"m","busy":true,"origin":"phone"}],"workspaces":["/w"]}"#)
        guard case .sessions(let sessions) = list else { return XCTFail("expected sessions") }
        XCTAssertEqual(sessions.sessions.first?.startedOnPhone, true)
        XCTAssertEqual(try decode(#"{"type":"started","session":"a"}"#), .started("a"))
        XCTAssertEqual(try decode(#"{"type":"closed","session":"a"}"#), .closed("a"))
        XCTAssertEqual(try decode(#"{"type":"error","text":"nope"}"#), .error("nope"))
        XCTAssertEqual(try decode(#"{"type":"busy","session":"a","busy":true}"#), .session("a", .busy(true)))
    }

    func testSessionMessageWithoutSessionIsUnknown() throws {
        XCTAssertEqual(try decode(#"{"type":"busy","busy":true}"#), .unknown)
    }

    func testReplyWithoutChoicesSendsNull() throws {
        let object = try encode(.reply(id: 4, choices: nil))
        XCTAssertEqual(object["type"] as? String, "reply")
        XCTAssertTrue(object["choices"] is NSNull)
    }

    func testClientMessagesEncode() throws {
        XCTAssertEqual(try encode(.answer(id: 2, answer: .always))["answer"] as? String, "always")
        XCTAssertEqual(try encode(.open(session: "a"))["session"] as? String, "a")
        XCTAssertEqual(try encode(.start(workspace: "/w"))["workspace"] as? String, "/w")
        XCTAssertEqual(try encode(.interrupt)["type"] as? String, "interrupt")
        let stop = try encode(.stopAgent(id: "explore-1"))
        XCTAssertEqual(stop["type"] as? String, "stop_agent")
        XCTAssertEqual(stop["id"] as? String, "explore-1")
    }

    func testAgentEventsDecodeWithTheirIDAndFallBackToTheLabel() throws {
        let decode = { (json: String) in try JSONDecoder().decode(Event.self, from: Data(json.utf8)) }
        XCTAssertEqual(try decode(#"{"kind":"agent_text","id":"explore-1","text":"hi"}"#), .agentText(id: "explore-1", text: "hi"))
        XCTAssertEqual(try decode(#"{"kind":"agent_result","id":"explore-1","ok":false,"text":"x"}"#), .agentResult(id: "explore-1", ok: false, text: "x"))
        XCTAssertEqual(try decode(#"{"kind":"agent_done","label":"map","ok":true}"#), .agentDone(id: "map", ok: true, text: ""))
    }
}
