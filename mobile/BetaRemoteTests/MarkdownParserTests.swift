import XCTest
@testable import BetaRemote

final class MarkdownParserTests: XCTestCase {
    func testParagraphsHeadingsAndRules() {
        let blocks = MarkdownParser.parse("# Title\nline one\nline two\n\n---\nend")
        XCTAssertEqual(blocks, [.heading(level: 1, text: "Title"), .paragraph("line one\nline two"), .rule, .paragraph("end")])
    }

    func testFencedCodeKeepsItsText() {
        let blocks = MarkdownParser.parse("```rust\nlet a = 1;\n  b\n```\nafter")
        XCTAssertEqual(blocks, [.code(language: "rust", text: "let a = 1;\n  b"), .paragraph("after")])
    }

    func testUnclosedFenceRunsToTheEnd() {
        XCTAssertEqual(MarkdownParser.parse("```\npartial"), [.code(language: "", text: "partial")])
    }

    func testTablesAreSplitIntoCells() {
        let blocks = MarkdownParser.parse("| A | B |\n|---|:-:|\n| 1 | `x\\|y` |\n| 2 |")
        XCTAssertEqual(blocks, [.table(header: ["A", "B"], rows: [["1", "`x|y`"], ["2", ""]])])
    }

    func testNestedListsGetDepths() {
        let blocks = MarkdownParser.parse("- one\n  - inner\n- two\n\n1. first\n2. second")
        XCTAssertEqual(blocks, [
            .list([
                MarkdownListItem(marker: "•", text: "one", depth: 0),
                MarkdownListItem(marker: "•", text: "inner", depth: 1),
                MarkdownListItem(marker: "•", text: "two", depth: 0),
            ]),
            .list([
                MarkdownListItem(marker: "1.", text: "first", depth: 0),
                MarkdownListItem(marker: "2.", text: "second", depth: 0),
            ]),
        ])
    }

    func testBoldAtLineStartIsNotAList() {
        XCTAssertEqual(MarkdownParser.parse("**bold** text"), [.paragraph("**bold** text")])
    }
}
