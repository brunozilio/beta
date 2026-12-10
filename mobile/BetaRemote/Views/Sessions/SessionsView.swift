import SwiftUI

struct SessionsView: View {
    let remote: RemoteModel
    let onShowComputers: () -> Void
    @State private var creating = false

    var body: some View {
        VStack(spacing: 0) {
            TopBar(title: remote.computer.name, phase: remote.phase, onShowComputers: onShowComputers)
            ConnectionBanner(phase: remote.phase, onRetry: remote.activate)
            if let notice = remote.state.notice, !creating {
                NoticeView(notice: notice, onDismiss: remote.dismissNotice)
                    .padding(.horizontal, 12)
                    .padding(.top, 10)
            }
            list
            Button {
                creating = true
            } label: {
                Label("New session", systemImage: "plus")
                    .font(Theme.body.weight(.semibold))
                    .foregroundStyle(Color.white)
                    .frame(maxWidth: .infinity)
                    .padding(.vertical, 13)
                    .background(Theme.accent, in: RoundedRectangle(cornerRadius: 12))
            }
            .padding(.horizontal, 14)
            .padding(.vertical, 10)
        }
        .background(Theme.background)
        .sheet(isPresented: $creating) {
            NewSessionSheet(remote: remote)
        }
    }

    private var list: some View {
        List {
            if remote.state.sessions.isEmpty {
                Text("No sessions yet. Run /remote-control in a terminal session, or start one here.")
                    .font(Theme.body)
                    .foregroundStyle(Theme.dim)
                    .multilineTextAlignment(.center)
                    .frame(maxWidth: .infinity)
                    .padding(.vertical, 60)
                    .listRowBackground(Color.clear)
                    .listRowSeparator(.hidden)
            }
            ForEach(remote.state.sessions) { session in
                Button {
                    remote.open(session)
                } label: {
                    SessionRow(session: session)
                }
                .buttonStyle(.plain)
                .listRowBackground(Theme.background)
                .listRowSeparatorTint(Theme.border)
                .listRowInsets(EdgeInsets(top: 10, leading: 16, bottom: 10, trailing: 14))
                .swipeActions(edge: .trailing) {
                    if session.startedOnPhone {
                        Button("End", role: .destructive) { remote.end(session) }
                    }
                }
            }
        }
        .listStyle(.plain)
        .scrollContentBackground(.hidden)
        .refreshable { remote.activate() }
    }
}
