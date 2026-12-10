import SwiftUI

struct NewSessionSheet: View {
    let remote: RemoteModel
    @Environment(\.dismiss) private var dismiss
    @State private var path = ""
    @State private var error: String?

    private var trimmedPath: String {
        path.trimmingCharacters(in: .whitespacesAndNewlines)
    }

    var body: some View {
        NavigationStack {
            List {
                Section {
                    TextField("/Users/you/project", text: $path)
                        .font(.system(.callout, design: .monospaced))
                        .textInputAutocapitalization(.never)
                        .autocorrectionDisabled()
                        .submitLabel(.go)
                        .onSubmit(start)
                } header: {
                    Text("Folder")
                } footer: {
                    if let message = error ?? remote.state.notice.map(\.text) {
                        Text(message).foregroundStyle(Theme.failure)
                    }
                }
                if !remote.state.workspaces.isEmpty {
                    Section("Recent workspaces") {
                        ForEach(remote.state.workspaces, id: \.self) { workspace in
                            Button {
                                path = workspace
                                error = nil
                            } label: {
                                WorkspaceRow(path: workspace, selected: trimmedPath == workspace)
                            }
                            .buttonStyle(.plain)
                        }
                    }
                }
            }
            .scrollContentBackground(.hidden)
            .background(Theme.background)
            .navigationTitle("New session")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) {
                    Button("Cancel") { dismiss() }
                }
            }
            .safeAreaInset(edge: .bottom) { startButton }
        }
        .onChange(of: remote.state.openSession) { _, session in
            if session != nil {
                dismiss()
            }
        }
    }

    private var startButton: some View {
        Button(action: start) {
            HStack(spacing: 8) {
                if remote.state.starting {
                    ProgressView().tint(.white)
                }
                Text(remote.state.starting ? "Starting…" : "Start")
            }
            .font(Theme.body.weight(.semibold))
            .foregroundStyle(Color.white)
            .frame(maxWidth: .infinity)
            .padding(.vertical, 13)
            .background(Theme.accent.opacity(trimmedPath.isEmpty ? 0.4 : 1), in: RoundedRectangle(cornerRadius: 12))
        }
        .disabled(trimmedPath.isEmpty || remote.state.starting)
        .padding(.horizontal, 16)
        .padding(.vertical, 10)
        .background(Theme.background)
    }

    private func start() {
        guard trimmedPath.hasPrefix("/") else {
            error = "Enter an absolute path that starts with /."
            return
        }
        error = nil
        _ = remote.start(in: trimmedPath)
    }
}

private struct WorkspaceRow: View {
    let path: String
    let selected: Bool

    var body: some View {
        HStack(spacing: 12) {
            Image(systemName: "folder")
                .foregroundStyle(selected ? Theme.accent : Theme.dim)
            VStack(alignment: .leading, spacing: 2) {
                Text(path.split(separator: "/").last.map(String.init) ?? path)
                    .font(Theme.body.weight(.semibold))
                    .foregroundStyle(Color.white)
                Text(path)
                    .font(.caption)
                    .foregroundStyle(Theme.dim)
                    .lineLimit(1)
                    .truncationMode(.middle)
            }
            Spacer(minLength: 0)
            if selected {
                Image(systemName: "checkmark")
                    .font(.caption.weight(.bold))
                    .foregroundStyle(Theme.accent)
            }
        }
        .contentShape(Rectangle())
    }
}
