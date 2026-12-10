import SwiftUI

struct TerminalSurface: UIViewRepresentable {
    let grid: TerminalGrid
    let fontSize: CGFloat
    var pressMode = TerminalView.PressMode.mouse
    var showsShortcuts = true
    var focused = false
    var keyboardRows: (TerminalGrid) -> ClosedRange<Int>? = { _ in nil }
    var onInput: (TerminalInput) -> Void = { _ in }
    var onTap: (CellPosition) -> Void = { _ in }
    var onHold: (CellPosition) -> Void = { _ in }
    var onResize: (GridSize) -> Void = { _ in }
    var onFontSize: (CGFloat) -> Void = { _ in }
    var onFocus: (Bool) -> Void = { _ in }

    func makeUIView(context: Context) -> TerminalView {
        let view = TerminalView()
        view.wantsFocus = focused
        updateUIView(view, context: context)
        return view
    }

    func updateUIView(_ view: TerminalView, context: Context) {
        view.pressMode = pressMode
        view.showsShortcuts = showsShortcuts
        view.keyboardRows = keyboardRows
        view.onInput = onInput
        view.onTap = onTap
        view.onHold = onHold
        view.onResize = onResize
        view.onFontSize = onFontSize
        view.onFocus = onFocus
        view.fontSize = fontSize
        view.grid = grid
    }
}

extension Array where Element == Span {
    func text(size: CGFloat) -> Text {
        var string = AttributedString()
        for span in self {
            var part = AttributedString(span.text)
            part.font = Font(TerminalFont.uiFont(size, bold: span.style.bold))
            part.foregroundColor = TerminalPalette.colors(of: span.style).foreground.color
            string += part
        }
        return Text(string)
    }
}

extension RGB {
    var color: Color {
        Color(uiColor)
    }
}
