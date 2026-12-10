import XCTest
@testable import BetaRemote

final class DialogLayoutTests: XCTestCase {
    private func dialog(selected: Int = 0, field: DialogField? = nil) -> CLIDialog {
        CLIDialog(
            heading: [[.accent("✻"), .plain(" "), .bold("beta remote")]],
            title: "Sessions",
            body: [[.dim("two")]],
            field: field,
            choices: [
                DialogChoice(label: "New session"),
                DialogChoice(label: "Fix it", note: "~/code", detail: .accent("✻ working")),
                DialogChoice(label: "Notes", hint: "~/notes"),
            ],
            selected: selected,
            footer: "↑↓ to move · enter to open"
        )
    }

    private func framed(_ content: String) -> String {
        "  │ " + content + String(repeating: " ", count: 23 - content.unicodeScalars.count) + " │ "
    }

    func testTheDialogSitsAtTheBottomInAnAccentFrame() {
        let layout = dialog().layout(columns: 30, rows: 16)
        let rows = (0..<16).map { layout.grid.text(ofRow: $0) }
        XCTAssertEqual(rows[1], "  ✻ beta remote               ")
        XCTAssertEqual(rows[6], "  ╭" + String(repeating: "─", count: 25) + "╮ ")
        XCTAssertEqual(rows[7], framed("Sessions"))
        XCTAssertEqual(rows[8], framed("two"))
        XCTAssertEqual(rows[9], framed(""))
        XCTAssertEqual(rows[10], framed("❯ 1. New session"))
        XCTAssertEqual(rows[11], framed("  2. Fix it   ✻ working"))
        XCTAssertEqual(rows[12], framed("  3. Notes"))
        XCTAssertEqual(rows[13], framed("     ~/notes"))
        XCTAssertEqual(rows[14], "  ╰" + String(repeating: "─", count: 25) + "╯ ")
        XCTAssertEqual(rows[15], "    ↑↓ to move · enter to o…  ")
        XCTAssertTrue(TerminalPalette.isAccent(layout.grid[6, 2].style.foreground))
        XCTAssertTrue(layout.grid[7, 4].style.bold)
        XCTAssertTrue(TerminalPalette.isAccent(layout.grid[10, 4].style.foreground))
        XCTAssertTrue(TerminalPalette.isAccent(layout.grid[11, 18].style.foreground))
        XCTAssertFalse(layout.grid.cursorVisible)
    }

    func testANoteFollowsTheLabelWhenThereIsRoom() {
        var dialog = dialog()
        dialog.choices = [DialogChoice(label: "Fix", note: "~/code/app", detail: .dim("idle"))]
        let layout = dialog.layout(columns: 30, rows: 16)
        XCTAssertEqual(layout.grid.text(ofRow: 13), framed("❯ 1. Fix ~/code/a… idle"))
        XCTAssertEqual(layout.grid[13, 13].style, CellStyle.muted)
    }

    func testChoiceRowsMapTapsToChoicesIncludingHints() {
        let layout = dialog().layout(columns: 30, rows: 16)
        XCTAssertEqual(layout.choiceRows, [10: 0, 11: 1, 12: 2, 13: 2])
        XCTAssertNil(layout.fieldRow)
    }

    func testTheFieldShowsItsTextAndCaret() {
        let field = DialogField(label: "Folder:", text: "~/x", placeholder: "type", focused: true)
        let layout = dialog(field: field).layout(columns: 30, rows: 16)
        XCTAssertEqual(layout.fieldRow, 8)
        XCTAssertEqual(layout.grid.text(ofRow: 8), framed("Folder: ~/x▏"))
        let empty = DialogField(label: "Link:", text: "", placeholder: "beta://", focused: false)
        XCTAssertEqual(dialog(field: empty).layout(columns: 30, rows: 16).grid.text(ofRow: 8), framed("Link: beta://"))
    }

    func testLongListsScrollAroundTheSelection() {
        var dialog = dialog(selected: 0)
        dialog.choices = (1...30).map { DialogChoice(label: "item \($0)") }
        dialog.selected = 20
        let layout = dialog.layout(columns: 30, rows: 16)
        let shown = Set(layout.choiceRows.values)
        XCTAssertTrue(shown.contains(20))
        XCTAssertFalse(shown.contains(0))
        XCTAssertLessThanOrEqual(shown.count, 8)
    }

    func testTextFitting() {
        XCTAssertEqual(TextFit.fit("abcdef", 4), "abc…")
        XCTAssertEqual(TextFit.fit("abc", 4), "abc")
        XCTAssertEqual(TextFit.clipFront("abcdef", 4), "…def")
        XCTAssertEqual(TextFit.wrap("one two three", 7), ["one two", "three"])
        XCTAssertEqual(TextFit.width("✻ 😀"), 3)
    }
}
