import XCTest
@testable import BetaRemote

final class ToolSummaryTests: XCTestCase {
    func testBashPrefersTheDescription() {
        let args = JSONValue.object(["command": .string("ls -la"), "description": .string("List files")])
        XCTAssertEqual(ToolSummary.detail(tool: "bash", args: args), "List files")
        XCTAssertEqual(ToolSummary.input(tool: "bash", args: args), "ls -la")
    }

    func testFileToolsShowTheFileName() {
        XCTAssertEqual(ToolSummary.detail(tool: "edit_file", args: .object(["path": .string("/a/b/main.rs")])), "main.rs")
    }

    func testApprovalTitles() {
        let args = JSONValue.object(["path": .string("src/new.rs")])
        XCTAssertEqual(ToolSummary.approvalTitle(tool: "bash", args: .object([:]), preview: nil), "Allow Bash?")
        XCTAssertEqual(ToolSummary.approvalTitle(tool: "write_file", args: args, preview: "--- /dev/null\n+++ b/src/new.rs\n+fn x() {}"), "Create new.rs?")
        XCTAssertEqual(ToolSummary.approvalTitle(tool: "edit_file", args: args, preview: "@@\n-a\n+b"), "Edit new.rs?")
    }

    func testModelNamesArePrettified() {
        XCTAssertEqual(ModelName.display("claude-opus-5-5"), "Opus 5.5")
        XCTAssertEqual(ModelName.display("claude-sonnet-4-5-20250929"), "Sonnet 4.5")
        XCTAssertEqual(ModelName.display("gpt-5"), "gpt-5")
    }

    func testCompactJSONSortsKeys() {
        let value = JSONValue.object(["b": .number(2), "a": .array([.bool(true), .null, .string("x\"y")])])
        XCTAssertEqual(value.compact, #"{"a":[true,null,"x\"y"],"b":2}"#)
    }
}
