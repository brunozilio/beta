import SwiftUI

struct SessionsView: View {
    let remote: RemoteModel
    let onShowComputers: () -> Void
    @State private var creating = false

    var body: some View {
        VStack(spacing: 0) {
            Header(title: remote.computerName, phase: remote.phase) {
                HeaderButton(symbol: "laptopcomputer", label: "Computers", action: onShowComputers)
                HeaderButton(symbol: "square.and.pencil", label: "New session") { creating = true }
            }
            ConnectionBanner(phase: remote.phase, onRetry: remote.activate)
            if let notice = remote.state.notice, !creating {
                NoticeView(notice: notice, onDismiss: remote.dismissNotice)
                    .padding(.horizontal, 8)
                    .padding(.top, 8)
            }
            list
        }
        .background(Theme.page)
        .sheet(isPresented: $creating) {
            NewSessionSheet(remote: remote)
        }
    }

    private var list: some View {
        List {
            Button {
                creating = true
            } label: {
                HStack(spacing: 6) {
                    Image(systemName: "plus")
                        .font(.system(size: 12, weight: .medium))
                    Text("New session")
                        .font(.system(size: Theme.bodySize, weight: .medium))
                    Spacer(minLength: 0)
                }
                .foregroundStyle(Theme.foreground)
                .padding(.horizontal, 10)
                .frame(height: 36)
                .contentShape(Rectangle())
            }
            .buttonStyle(PressedFill())
            .sessionRowStyle()
            if remote.state.sessions.isEmpty {
                Text("No sessions yet. Run /remote-control in a terminal session, or start one here.")
                    .font(Theme.secondaryText)
                    .foregroundStyle(Theme.secondary)
                    .multilineTextAlignment(.center)
                    .frame(maxWidth: .infinity)
                    .padding(24)
                    .sessionRowStyle()
            } else {
                Text("Sessions")
                    .font(Theme.meta)
                    .foregroundStyle(Theme.secondary)
                    .padding(.horizontal, 10)
                    .padding(.top, 10)
                    .padding(.bottom, 2)
                    .sessionRowStyle()
            }
            ForEach(remote.state.sessions) { session in
                Button {
                    remote.open(session)
                } label: {
                    SessionRow(session: session)
                }
                .buttonStyle(PressedFill())
                .sessionRowStyle()
                .swipeActions(edge: .trailing) {
                    if session.startedOnPhone {
                        Button("End", role: .destructive) { remote.end(session) }
                    }
                }
            }
        }
        .listStyle(.plain)
        .scrollContentBackground(.hidden)
        .environment(\.defaultMinListRowHeight, 0)
        .padding(.horizontal, 4)
        .refreshable { remote.activate() }
    }
}

private extension View {
    func sessionRowStyle() -> some View {
        listRowInsets(EdgeInsets(top: 1, leading: 4, bottom: 1, trailing: 4))
            .listRowSeparator(.hidden)
            .listRowBackground(Theme.page)
    }
}
