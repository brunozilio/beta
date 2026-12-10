import SwiftUI
import UIKit

struct LinkEntryView: View {
    let onPair: (PairingLink) -> Void
    @Environment(\.dismiss) private var dismiss
    @State private var text = ""
    @State private var error: String?

    var body: some View {
        NavigationStack {
            VStack(alignment: .leading, spacing: 12) {
                Text("Paste the link /remote-control printed under the QR code.")
                    .font(Theme.body)
                    .foregroundStyle(Theme.dim)
                TextField("beta://remote?host=…&port=…&key=…", text: $text, axis: .vertical)
                    .font(.system(.footnote, design: .monospaced))
                    .textInputAutocapitalization(.never)
                    .autocorrectionDisabled()
                    .keyboardType(.URL)
                    .lineLimit(3...6)
                    .padding(12)
                    .background(Theme.surface, in: RoundedRectangle(cornerRadius: 10))
                    .overlay(RoundedRectangle(cornerRadius: 10).strokeBorder(Theme.cardBorder, lineWidth: 1))
                if let error {
                    Text(error)
                        .font(Theme.small)
                        .foregroundStyle(Theme.failure)
                }
                Button("Paste from clipboard") {
                    text = UIPasteboard.general.string ?? ""
                    error = nil
                }
                .font(Theme.body.weight(.medium))
                Spacer()
            }
            .padding(16)
            .background(Theme.background)
            .navigationTitle("Enter link")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) {
                    Button("Cancel") { dismiss() }
                }
                ToolbarItem(placement: .confirmationAction) {
                    Button("Connect", action: connect)
                        .disabled(text.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty)
                }
            }
        }
    }

    private func connect() {
        switch PairingLink.parse(text) {
        case .success(let link): onPair(link)
        case .failure(let failure): error = failure.message
        }
    }
}
