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
                HStack(spacing: 8) {
                    Image(systemName: "plus")
                        .font(.system(size: 14, weight: .semibold))
                    Text("New session")
                        .font(.system(size: Theme.scaled(14), weight: .semibold))
                    Spacer(minLength: 0)
                }
                .foregroundStyle(Theme.ivory)
                .padding(.horizontal, 14)
                .frame(height: 44)
                .background(RoundedRectangle(cornerRadius: Theme.radiusLarge).fill(Theme.clay))
                .contentShape(Rectangle())
            }
            .buttonStyle(.plain)
            .sessionRowStyle()
            .padding(.top, 10)
            .padding(.bottom, 6)
            if remote.state.sessions.isEmpty {
                Text("No sessions")
                    .font(Theme.secondaryText)
                    .foregroundStyle(Theme.secondary)
                    .frame(maxWidth: .infinity, alignment: .leading)
                    .padding(.horizontal, 10)
                    .padding(.top, 10)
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
