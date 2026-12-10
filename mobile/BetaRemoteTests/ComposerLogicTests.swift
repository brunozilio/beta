import XCTest
@testable import BetaRemote

final class ComposerLogicTests: XCTestCase {
    func testMentionsAreWordsStartingWithAt() {
        let text = "see @src/a.rs and mail me@host or @b"
        let found = Mentions.ranges(in: text).map { String(text[$0]) }
        XCTAssertEqual(found, ["@src/a.rs", "@b"])
    }

    func testInsertingAMentionAddsASpaceWhenNeeded() {
        XCTAssertEqual(Mentions.inserting(into: ""), "@")
        XCTAssertEqual(Mentions.inserting(into: "look"), "look @")
        XCTAssertEqual(Mentions.inserting(into: "look "), "look @")
    }

    func testDiffCountSkipsFileHeaders() {
        let count = DiffCount(diff: "--- a/x\n+++ b/x\n@@ -1 +1,2 @@\n-old\n+new\n+more\n same")
        XCTAssertEqual(count, DiffCount(added: 2, removed: 1))
    }

    func testTimelineSumsTheChangesOfEveryEdit() {
        var timeline = Timeline()
        let now = Date()
        timeline.apply(.event(.call(id: 1, name: "edit_file", args: .null, preview: "+a\n-b")), at: now)
        timeline.apply(.event(.call(id: 2, name: "edit_file", args: .null, preview: "+c")), at: now)
        timeline.apply(.event(.call(id: 3, name: "bash", args: .null, preview: nil)), at: now)
        XCTAssertEqual(timeline.changes, DiffCount(added: 2, removed: 1))
    }

    func testTurnsStartAtEachPersonMessage() {
        let now = Date()
        let items = [
            Item(id: 0, date: now, body: .note("before")),
            Item(id: 1, date: now, body: .user("one")),
            Item(id: 2, date: now, body: .text("a")),
            Item(id: 3, date: now, body: .user("two")),
        ]
        let turns = Turn.group(items)
        XCTAssertEqual(turns.map(\.id), [-1, 1, 3])
        XCTAssertEqual(turns.map { $0.items.map(\.id) }, [[0], [2], []])
    }

    func testHomeFoldersAreShortenedWithATilde() {
        XCTAssertEqual(SessionTitle.shortPath("/Users/bruno/Documents/app"), "~/Documents/app")
        XCTAssertEqual(SessionTitle.shortPath("/home/dev/src"), "~/src")
        XCTAssertEqual(SessionTitle.shortPath("/opt/work"), "/opt/work")
    }

    func testModeAndEffortNamesReadAsWords() {
        XCTAssertEqual(ModeName.symbol("plan"), "list.bullet.rectangle")
        XCTAssertEqual(ModeName.symbol("acceptEdits"), "chevron.left.forwardslash.chevron.right")
        XCTAssertEqual(EffortName.display("xhigh"), "Extra high")
        XCTAssertEqual(EffortName.display("max"), "Max")
    }

    func testThinkingTokensAreEstimated() {
        XCTAssertEqual(TokenCount.estimate(String(repeating: "a", count: 40)), "10")
        XCTAssertEqual(TokenCount.format(12840), "12.8k")
    }
}
