import XCTest
@testable import BetaRemote

final class MenuTests: XCTestCase {
    private let now = Date(timeIntervalSince1970: 1_000)

    private func decode(_ json: String) throws -> ServerMessage {
        try JSONDecoder().decode(ServerMessage.self, from: Data(json.utf8))
    }

    func testHelloCarriesTheMenu() throws {
        let message = try decode(#"{"type":"hello","session":"s","busy":false,"items":[],"pending":[],"menu":{"commands":[{"name":"model","description":"Choose"}],"arguments":[{"command":"model","entries":[{"name":"opus","description":"Opus"}]}]}}"#)
        guard case .session("s", .hello(let hello)) = message else { return XCTFail("expected hello") }
        XCTAssertEqual(hello.menu.commands, [MenuEntry(name: "model", description: "Choose")])
        XCTAssertEqual(hello.menu.entries(for: "model"), [MenuEntry(name: "opus", description: "Opus")])
    }

    func testHelloWithANullMenuHasAnEmptyMenu() throws {
        let message = try decode(#"{"type":"hello","session":"s","menu":null}"#)
        guard case .session("s", .hello(let hello)) = message else { return XCTFail("expected hello") }
        XCTAssertEqual(hello.menu, SlashMenu())
    }

    func testMenuMessageReplacesTheStoredMenu() throws {
        var state = RemoteState()
        state.open("s")
        state.apply(try decode(#"{"type":"hello","session":"s","menu":{"commands":[{"name":"old","description":""}],"arguments":[]}}"#), at: now)
        state.apply(try decode(#"{"type":"menu","session":"s","commands":[{"name":"new","description":"d"}],"arguments":[{"command":"mode","entries":[{"name":"plan"}]}]}"#), at: now)
        XCTAssertEqual(state.timeline.menu.commands.map(\.name), ["new"])
        XCTAssertEqual(state.timeline.menu.entries(for: "mode"), [MenuEntry(name: "plan", description: "")])
    }

    func testMenuForAnotherSessionIsIgnored() throws {
        var state = RemoteState()
        state.open("s")
        state.apply(try decode(#"{"type":"menu","session":"other","commands":[{"name":"x","description":""}],"arguments":[]}"#), at: now)
        XCTAssertEqual(state.timeline.menu, SlashMenu())
    }

    func testSessionsMessageNamesTheComputer() throws {
        var state = RemoteState()
        state.apply(try decode(#"{"type":"sessions","computer":"Bruno's Mac","sessions":[],"workspaces":[]}"#), at: now)
        XCTAssertEqual(state.computerName, "Bruno's Mac")
        state.apply(try decode(#"{"type":"sessions","sessions":[],"workspaces":[]}"#), at: now)
        XCTAssertEqual(state.computerName, "Bruno's Mac")
    }

    func testUserEventCarriesAttachedFiles() throws {
        let message = try decode(#"{"type":"event","session":"s","event":{"kind":"user","text":"hi","files":["/a/settings.json"]}}"#)
        XCTAssertEqual(message, .session("s", .event(.user("hi", files: ["/a/settings.json"]))))
    }

    func testModeNamesAreReadable() {
        XCTAssertEqual(ModeName.display("acceptEdits"), "Accept edits")
        XCTAssertEqual(ModeName.display("auto"), "Auto")
        XCTAssertEqual(ModeName.display("bypass_permissions"), "Bypass permissions")
    }
}
