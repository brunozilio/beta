import SwiftUI

struct RootView: View {
    let app: AppModel
    @Environment(\.scenePhase) private var scenePhase

    var body: some View {
        VStack(spacing: 0) {
            TopBar(app: app)
            content
                .frame(maxWidth: .infinity, maxHeight: .infinity)
        }
        .background(TerminalPalette.background.color.ignoresSafeArea())
        .onChange(of: scenePhase) { _, phase in
            switch phase {
            case .active: app.remote?.activate()
            case .background: app.remote?.deactivate()
            default: break
            }
        }
        .onOpenURL { app.open($0) }
    }

    @ViewBuilder
    private var content: some View {
        if app.screen == .scan {
            ScannerScreen(fontSize: app.fontSize, onScan: app.pair) { app.show(.computers) }
        } else if let remote = app.remote, app.inSession {
            TerminalSurface(
                grid: remote.state.display,
                fontSize: app.fontSize,
                focused: app.focusOnOpen,
                keyboardRows: InputBox.tapToType(in:),
                onInput: remote.send,
                onTap: { cell in
                    remote.send(.mouse(.press, cell))
                    remote.send(.mouse(.release, cell))
                },
                onResize: app.resize,
                onFontSize: app.setFontSize
            )
            .id(remote.state.openSession)
        } else {
            dialog
        }
    }

    private var dialog: some View {
        let layout = app.menu.dialog.layout(columns: app.gridSize.columns, rows: app.gridSize.rows)
        return TerminalSurface(
            grid: layout.grid,
            fontSize: app.fontSize,
            pressMode: .hold,
            showsShortcuts: false,
            keyboardRows: { _ in layout.fieldRow.map { $0...$0 } },
            onInput: app.type,
            onTap: { cell in
                if let index = layout.choiceRows[cell.row] {
                    app.choose(index)
                }
            },
            onHold: { cell in
                if let index = layout.choiceRows[cell.row] {
                    app.hold(index)
                }
            },
            onResize: app.resize,
            onFontSize: app.setFontSize,
            onFocus: app.focus
        )
    }
}
