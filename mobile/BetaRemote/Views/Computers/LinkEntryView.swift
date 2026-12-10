import SwiftUI
import UIKit

struct LinkEntryView: View {
    let onPair: (PairingLink) -> Void
    @Environment(\.dismiss) private var dismiss
    @State private var text = ""
    @State private var error: String?

    var body: some View {
        VStack(alignment: .leading, spacing: 10) {
            HStack {
                Button("Cancel") { dismiss() }
                    .foregroundStyle(Theme.link)
                Spacer()
                Text("Enter link")
                    .font(Theme.title)
                    .foregroundStyle(Theme.foreground)
                Spacer()
                Button("Connect", action: connect)
                    .foregroundStyle(Theme.link)
                    .disabled(text.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty)
            }
            .font(Theme.secondaryText)
            .frame(height: 44)
            Text("Paste the link /remote-control printed under the QR code.")
                .font(Theme.secondaryText)
                .foregroundStyle(Theme.secondary)
            TextField("beta://r?h=…&p=…&k=…", text: $text, axis: .vertical)
                .font(Theme.mono)
                .foregroundStyle(Theme.foreground)
                .textInputAutocapitalization(.never)
                .autocorrectionDisabled()
                .keyboardType(.URL)
                .lineLimit(3...6)
                .padding(8)
                .background(Theme.input, in: RoundedRectangle(cornerRadius: Theme.radiusSmall))
                .overlay(RoundedRectangle(cornerRadius: Theme.radiusSmall).strokeBorder(Theme.inputBorder, lineWidth: 1))
            if let error {
                Text(error)
                    .font(Theme.meta)
                    .foregroundStyle(Theme.error)
            }
            Button("Paste from clipboard") {
                text = UIPasteboard.general.string ?? ""
                error = nil
            }
            .font(Theme.secondaryText)
            .foregroundStyle(Theme.link)
            Spacer()
        }
        .padding(.horizontal, 14)
        .background(Theme.editor)
        .presentationDetents([.medium])
        .presentationBackground(Theme.editor)
    }

    private func connect() {
        switch PairingLink.parse(text) {
        case .success(let link): onPair(link)
        case .failure(let failure): error = failure.message
        }
    }
}
