import XCTest
@testable import BetaRemote

final class SlashCompletionTests: XCTestCase {
    private let menu = SlashMenu(
        commands: [
            MenuEntry(name: "compact", description: "Free context"),
            MenuEntry(name: "clear", description: "Start over"),
            MenuEntry(name: "model", description: "Choose the model"),
            MenuEntry(name: "recap", description: "Recap"),
        ],
        arguments: [
            MenuArguments(command: "model", entries: [
                MenuEntry(name: "claude-opus-5-5", description: "Opus"),
                MenuEntry(name: "claude-sonnet-4-5", description: "Sonnet"),
            ]),
        ]
    )

    private func names(_ text: String) -> [String] {
        SlashCompletion.suggestions(for: text, in: menu).map(\.entry.name)
    }

    func testASlashAloneListsEveryCommand() {
        XCTAssertEqual(names("/"), ["compact", "clear", "model", "recap"])
    }

    func testTypedPrefixFiltersCommandsWithPrefixMatchesFirst() {
        XCTAssertEqual(names("/c"), ["compact", "clear", "recap"])
        XCTAssertEqual(names("/CL"), ["clear"])
        XCTAssertEqual(names("/ap"), ["recap"])
    }

    func testTextNotStartingWithASlashHasNoSuggestions() {
        XCTAssertEqual(names("hello /c"), [])
        XCTAssertEqual(names(""), [])
        XCTAssertEqual(names("/c\nmore"), [])
    }

    func testACommandWithArgumentsListsItsEntriesAfterTheSpace() {
        XCTAssertEqual(names("/model "), ["claude-opus-5-5", "claude-sonnet-4-5"])
        XCTAssertEqual(names("/model son"), ["claude-sonnet-4-5"])
    }

    func testACommandWithoutArgumentsListsNothingAfterTheSpace() {
        XCTAssertEqual(names("/compact "), [])
    }

    func testCompletedTextFillsTheCommandOrTheWholeLine() {
        let command = SlashCompletion.suggestions(for: "/mo", in: menu)[0]
        XCTAssertEqual(command.completedText, "/model ")
        XCTAssertFalse(command.sendsAtOnce)
        let argument = SlashCompletion.suggestions(for: "/model op", in: menu)[0]
        XCTAssertEqual(argument.completedText, "/model claude-opus-5-5")
        XCTAssertTrue(argument.sendsAtOnce)
    }

    func testCommandNamesWithALeadingSlashAreNormalised() {
        let slashed = SlashMenu(commands: [MenuEntry(name: "/model", description: "")], arguments: [MenuArguments(command: "/model", entries: [MenuEntry(name: "a", description: "")])])
        XCTAssertEqual(SlashCompletion.suggestions(for: "/mo", in: slashed).map(\.completedText), ["/model "])
        XCTAssertEqual(slashed.entries(for: "model").map(\.name), ["a"])
    }
}
