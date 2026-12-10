import SwiftUI

struct ComputersView: View {
    let app: AppModel
    let onClose: (() -> Void)?
    @State private var scanning = false
    @State private var enteringLink = false
    @State private var scanError: String?

    var body: some View {
        NavigationStack {
            VStack(spacing: 0) {
                if app.store.computers.isEmpty {
                    emptyHint
                } else {
                    list
                }
                actions
            }
            .background(Theme.background)
            .navigationTitle("Computers")
            .toolbar {
                if let onClose {
                    ToolbarItem(placement: .confirmationAction) {
                        Button("Done", action: onClose)
                    }
                }
            }
        }
        .fullScreenCover(isPresented: $scanning) {
            ScannerView(onScan: handleScan) { scanning = false }
        }
        .sheet(isPresented: $enteringLink) {
            LinkEntryView { link in
                enteringLink = false
                app.pair(link)
            }
        }
    }

    private var list: some View {
        List {
            ForEach(app.store.computers) { computer in
                Button {
                    app.connect(to: computer)
                } label: {
                    ComputerRow(computer: computer, current: app.remote?.computer.id == computer.id)
                }
                .buttonStyle(.plain)
                .listRowBackground(Theme.background)
                .listRowSeparatorTint(Theme.border)
                .swipeActions(edge: .trailing) {
                    Button("Forget", role: .destructive) { app.forget(computer) }
                }
            }
        }
        .listStyle(.plain)
        .scrollContentBackground(.hidden)
    }

    private var emptyHint: some View {
        VStack(spacing: 12) {
            Image(systemName: "laptopcomputer.and.iphone")
                .font(.system(size: 44, weight: .light))
                .foregroundStyle(Theme.accent)
            Text("No computers yet")
                .font(.title3.weight(.semibold))
                .foregroundStyle(Color.white)
            Text("Run /remote-control in beta on your computer, then scan the QR code it shows. Your phone must be on the same Wi-Fi or VPN.")
                .font(Theme.body)
                .foregroundStyle(Theme.dim)
                .multilineTextAlignment(.center)
        }
        .padding(32)
        .frame(maxWidth: .infinity, maxHeight: .infinity)
    }

    private var actions: some View {
        VStack(spacing: 10) {
            if let scanError {
                Text(scanError)
                    .font(Theme.small)
                    .foregroundStyle(Theme.failure)
                    .frame(maxWidth: .infinity, alignment: .leading)
            }
            Button {
                scanError = nil
                scanning = true
            } label: {
                Label("Scan QR code", systemImage: "qrcode.viewfinder")
                    .font(Theme.body.weight(.semibold))
                    .foregroundStyle(Color.white)
                    .frame(maxWidth: .infinity)
                    .padding(.vertical, 13)
                    .background(Theme.accent, in: RoundedRectangle(cornerRadius: 12))
            }
            Button {
                scanError = nil
                enteringLink = true
            } label: {
                Text("Enter link")
                    .font(Theme.body.weight(.medium))
                    .foregroundStyle(Theme.text)
                    .frame(maxWidth: .infinity)
                    .padding(.vertical, 12)
                    .overlay(RoundedRectangle(cornerRadius: 12).strokeBorder(Theme.cardBorder, lineWidth: 1))
            }
        }
        .padding(16)
    }

    private func handleScan(_ code: String) {
        scanning = false
        switch PairingLink.parse(code) {
        case .success(let link): app.pair(link)
        case .failure(let failure): scanError = failure.message
        }
    }
}
