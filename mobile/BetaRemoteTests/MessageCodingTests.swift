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

    func testScreenDecodesWithItsSessionAndData() throws {
        let message = try decode(#"{"type":"screen","session":"s1","data":"\u001b[1;1H\u001b[2Khi"}"#)
        XCTAssertEqual(message, .screen(session: "s1", data: "\u{1b}[1;1H\u{1b}[2Khi"))
    }

    func testDaemonMessagesDecode() throws {
        let list = try decode(#"{"type":"sessions","computer":"Mac","sessions":[{"id":"a","title":"","workspace":"/w","model":"m","busy":true,"origin":"phone"}],"workspaces":["/w"]}"#)
        guard case .sessions(let sessions) = list else { return XCTFail("expected sessions") }
        XCTAssertEqual(sessions.computer, "Mac")
        XCTAssertEqual(sessions.sessions.first?.startedOnPhone, true)
        XCTAssertEqual(sessions.sessions.first?.state, .working)
        XCTAssertEqual(sessions.workspaces, ["/w"])
        XCTAssertEqual(try decode(#"{"type":"started","session":"a"}"#), .started("a"))
        XCTAssertEqual(try decode(#"{"type":"closed","session":"a"}"#), .closed("a"))
        XCTAssertEqual(try decode(#"{"type":"error","text":"nope"}"#), .error("nope"))
    }

    func testSessionStateWinsOverBusy() throws {
        let list = try decode(#"{"type":"sessions","sessions":[{"id":"a","busy":true,"state":"waiting"},{"id":"b","state":"odd"}]}"#)
        guard case .sessions(let sessions) = list else { return XCTFail("expected sessions") }
        XCTAssertEqual(sessions.sessions.map(\.state), [.waiting, .idle])
        XCTAssertNil(sessions.computer)
    }

    func testRetiredMessagesAreUnknown() throws {
        for type in ["hello", "event", "busy", "status", "approve", "ask", "settled", "menu", "queue", "panel"] {
            XCTAssertEqual(try decode(#"{"type":"\#(type)","session":"a"}"#), .unknown)
        }
    }

    func testOpenCarriesTheGrid() throws {
        let json = try encode(.open(session: "s1", size: GridSize(columns: 54, rows: 47)))
        XCTAssertEqual(json["type"] as? String, "open")
        XCTAssertEqual(json["session"] as? String, "s1")
        XCTAssertEqual(json["columns"] as? Int, 54)
        XCTAssertEqual(json["rows"] as? Int, 47)
        XCTAssertEqual(json.count, 4)
    }

    func testSizeKeysStartAndEndEncode() throws {
        let size = try encode(.size(GridSize(columns: 40, rows: 20)))
        XCTAssertEqual(size["type"] as? String, "size")
        XCTAssertEqual(size["columns"] as? Int, 40)
        XCTAssertEqual(size["rows"] as? Int, 20)
        let keys = try encode(.keys("\u{1b}[A"))
        XCTAssertEqual(keys["type"] as? String, "keys")
        XCTAssertEqual(keys["data"] as? String, "\u{1b}[A")
        let start = try encode(.start(workspace: "/w"))
        XCTAssertEqual(start["type"] as? String, "start")
        XCTAssertEqual(start["workspace"] as? String, "/w")
        let end = try encode(.end(session: "s1"))
        XCTAssertEqual(end["type"] as? String, "end")
        XCTAssertEqual(end["session"] as? String, "s1")
        XCTAssertEqual(try encode(.close)["type"] as? String, "close")
    }

    func testKeysCarryControlBytesIntact() throws {
        let bytes = "\u{03}\u{7f}\u{1b}[<0;1;1M\u{1b}[200~é\n\u{1b}[201~"
        XCTAssertEqual(try encode(.keys(bytes))["data"] as? String, bytes)
    }
}
