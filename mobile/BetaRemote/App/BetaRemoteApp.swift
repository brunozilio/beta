import SwiftUI

@main
struct BetaRemoteApp: App {
    @State private var app = AppModel()

    var body: some Scene {
        WindowGroup {
            RootView(app: app)
                .preferredColorScheme(.dark)
                .tint(TerminalPalette.accent.color)
        }
    }
}
