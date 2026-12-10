import SwiftUI

struct TopBar: View {
    let app: AppModel

    var body: some View {
        HStack(spacing: 0) {
            if app.inSession {
                Button(action: app.leaveSession) {
                    leading.text(size: app.fontSize)
                        .lineLimit(1)
                }
                .accessibilityLabel("Back to sessions")
            }
            Spacer(minLength: 12)
            if let remote = app.remote, remote.phase != .online {
                [Menus.status(remote.phase)].text(size: app.fontSize)
                    .lineLimit(1)
                    .fixedSize()
            }
        }
        .padding(.horizontal, TerminalView.inset + TerminalFont.sized(app.fontSize).cellWidth * 2)
        .frame(height: max(44, (TerminalFont.sized(app.fontSize).lineHeight * 1.75).rounded()))
    }

    private var leading: [Span] {
        var spans: [Span] = [.accent("‹ sessions")]
        if let summary = app.remote?.state.openSummary {
            spans.append(.dim(" · \(SessionTitle.of(summary))"))
        }
        return spans
    }
}
