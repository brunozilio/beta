import SwiftUI

struct RootView: View {
    @Bindable var app: AppModel
    @Environment(\.scenePhase) private var scenePhase

    var body: some View {
        content
            .sheet(isPresented: $app.showingComputers) {
                ComputersView(app: app) { app.showingComputers = false }
            }
            .alert("Can’t pair", isPresented: showingError) {
                Button("OK", role: .cancel) {}
            } message: {
                Text(app.pairingError ?? "")
            }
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
        if let remote = app.remote {
            Group {
                if remote.state.openSession != nil {
                    SessionView(remote: remote)
                } else {
                    SessionsView(remote: remote) { app.showingComputers = true }
                }
            }
            .id(ObjectIdentifier(remote))
            .environment(\.demoScene, app.demoScene)
        } else {
            ComputersView(app: app, onClose: nil)
        }
    }

    private var showingError: Binding<Bool> {
        Binding(get: { app.pairingError != nil }, set: { if !$0 { app.pairingError = nil } })
    }
}
