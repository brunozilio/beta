import SwiftUI

struct NewSessionSheet: View {
    let remote: RemoteModel
    @Environment(\.dismiss) private var dismiss
    @State private var path = ""
    @State private var error: String?
    @FocusState private var typing: Bool

    private var trimmedPath: String {
        path.trimmingCharacters(in: .whitespacesAndNewlines)
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            HStack {
                Text("New session")
                    .font(Theme.title)
                    .foregroundStyle(Theme.foreground)
                Spacer()
                Button("Cancel") { dismiss() }
                    .font(Theme.secondaryText)
                    .foregroundStyle(Theme.link)
            }
            .padding(.horizontal, 14)
            .frame(height: 44)
            .overlay(alignment: .bottom) {
                Rectangle().fill(Theme.inputBorder).frame(height: 0.5)
            }
            ScrollView {
                VStack(alignment: .leading, spacing: 6) {
                    TextField("/absolute/path/to/folder", text: $path)
                        .font(Theme.mono)
                        .foregroundStyle(Theme.foreground)
                        .textInputAutocapitalization(.never)
                        .autocorrectionDisabled()
                        .submitLabel(.go)
                        .focused($typing)
                        .onSubmit(start)
                        .padding(.horizontal, 10)
                        .frame(height: 32)
                        .background(Theme.input, in: RoundedRectangle(cornerRadius: Theme.radiusSmall))
                        .overlay(RoundedRectangle(cornerRadius: Theme.radiusSmall).strokeBorder(typing ? Theme.focus : Theme.inputBorder, lineWidth: 1))
                    if let message = error ?? remote.state.notice.map(\.text) {
                        Text(message)
                            .font(Theme.meta)
                            .foregroundStyle(Theme.error)
                    }
                    if !remote.state.workspaces.isEmpty {
                        Text("Recent")
                            .font(Theme.meta)
                            .foregroundStyle(Theme.secondary)
                            .padding(.top, 10)
                            .padding(.horizontal, 2)
                        VStack(spacing: 2) {
                            ForEach(remote.state.workspaces, id: \.self) { workspace in
                                Button {
                                    path = workspace
                                    error = nil
                                } label: {
                                    WorkspaceRow(path: workspace, selected: trimmedPath == workspace)
                                }
                                .buttonStyle(PressedFill())
                            }
                        }
                    }
                }
                .padding(14)
            }
            startButton
        }
        .background(Theme.editor)
        .presentationDetents([.medium, .large])
        .presentationDragIndicator(.visible)
        .presentationBackground(Theme.editor)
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
                    ProgressView().controlSize(.small).tint(Theme.ivory)
                }
                Text(remote.state.starting ? "Starting…" : "Start")
            }
            .font(.system(size: Theme.bodySize, weight: .medium))
            .foregroundStyle(Theme.ivory)
            .frame(maxWidth: .infinity)
            .frame(height: 34)
            .background(Theme.clay.opacity(trimmedPath.isEmpty ? 0.4 : 1), in: RoundedRectangle(cornerRadius: Theme.toolRadius))
        }
        .buttonStyle(.plain)
        .disabled(trimmedPath.isEmpty || remote.state.starting)
        .padding(.horizontal, 14)
        .padding(.vertical, 10)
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
        HStack(spacing: 8) {
            Image(systemName: "folder")
                .font(.system(size: 12))
                .foregroundStyle(selected ? Theme.orange : Theme.secondary)
                .frame(width: 16)
            Text(SessionTitle.folderName(path))
                .font(.system(size: Theme.bodySize, weight: .semibold))
                .foregroundStyle(Theme.foreground)
                .lineLimit(1)
            Text(path)
                .font(Theme.secondaryText)
                .foregroundStyle(Theme.secondary)
                .lineLimit(1)
                .truncationMode(.middle)
            Spacer(minLength: 0)
            if selected {
                Image(systemName: "checkmark")
                    .font(.system(size: 10, weight: .bold))
                    .foregroundStyle(Theme.foreground)
            }
        }
        .padding(.horizontal, 8)
        .frame(height: 32)
        .background(selected ? Theme.listHover : Color.clear, in: RoundedRectangle(cornerRadius: Theme.radiusSmall))
        .contentShape(Rectangle())
    }
}
