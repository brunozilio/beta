import SwiftUI

struct ComputersView: View {
    let app: AppModel
    let onClose: (() -> Void)?
    @State private var scanning = false
    @State private var enteringLink = false
    @State private var scanError: String?

    var body: some View {
        VStack(spacing: 0) {
            HStack {
                Text("Computers")
                    .font(Theme.title)
                    .foregroundStyle(Theme.foreground)
                Spacer()
                if let onClose {
                    Button("Done", action: onClose)
                        .font(Theme.secondaryText)
                        .foregroundStyle(Theme.link)
                }
            }
            .padding(.horizontal, 14)
            .frame(minHeight: 40)
            .overlay(alignment: .bottom) {
                Rectangle().fill(Theme.inputBorder).frame(height: 0.5)
            }
            if app.store.computers.isEmpty {
                emptyHint
            } else {
                list
            }
            actions
        }
        .background(Theme.page)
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
                .buttonStyle(PressedFill())
                .listRowInsets(EdgeInsets(top: 1, leading: 8, bottom: 1, trailing: 8))
                .listRowSeparator(.hidden)
                .listRowBackground(Theme.page)
                .swipeActions(edge: .trailing) {
                    Button("Forget", role: .destructive) { app.forget(computer) }
                }
            }
        }
        .listStyle(.plain)
        .scrollContentBackground(.hidden)
        .environment(\.defaultMinListRowHeight, 0)
        .padding(.top, 6)
    }

    private var emptyHint: some View {
        VStack(spacing: 8) {
            Image(systemName: "laptopcomputer.and.iphone")
                .font(.system(size: 30, weight: .light))
                .foregroundStyle(Theme.secondary)
            Text("No computers yet")
                .font(Theme.title)
                .foregroundStyle(Theme.foreground)
            Text("Run /remote-control in beta on your computer, then scan the QR code it shows. Your phone must be on the same Wi-Fi or VPN.")
                .font(Theme.secondaryText)
                .foregroundStyle(Theme.secondary)
                .multilineTextAlignment(.center)
        }
        .padding(32)
        .frame(maxWidth: .infinity, maxHeight: .infinity)
    }

    private var actions: some View {
        VStack(spacing: 6) {
            if let scanError {
                Text(scanError)
                    .font(Theme.meta)
                    .foregroundStyle(Theme.error)
                    .frame(maxWidth: .infinity, alignment: .leading)
            }
            Button {
                scanError = nil
                scanning = true
            } label: {
                Label("Scan QR code", systemImage: "qrcode.viewfinder")
                    .font(.system(size: Theme.bodySize, weight: .medium))
                    .foregroundStyle(Theme.ivory)
                    .frame(maxWidth: .infinity)
                    .frame(height: 34)
                    .background(Theme.clay, in: RoundedRectangle(cornerRadius: Theme.toolRadius))
            }
            .buttonStyle(.plain)
            Button {
                scanError = nil
                enteringLink = true
            } label: {
                Text("Enter link")
                    .font(.system(size: Theme.bodySize, weight: .medium))
                    .foregroundStyle(Theme.foreground)
                    .frame(maxWidth: .infinity)
                    .frame(height: 34)
                    .overlay(RoundedRectangle(cornerRadius: Theme.toolRadius).strokeBorder(Theme.innerBorder, lineWidth: 1))
            }
            .buttonStyle(.plain)
        }
        .padding(12)
    }

    private func handleScan(_ code: String) {
        scanning = false
        switch PairingLink.parse(code) {
        case .success(let link): app.pair(link)
        case .failure(let failure): scanError = failure.message
        }
    }
}
