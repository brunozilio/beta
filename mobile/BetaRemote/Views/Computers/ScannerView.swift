import AVFoundation
import SwiftUI
import VisionKit

struct ScannerView: View {
    let onScan: (String) -> Void
    let onCancel: () -> Void

    var body: some View {
        ZStack(alignment: .top) {
            Color.black.ignoresSafeArea()
            scanner.ignoresSafeArea()
            HStack {
                Text("Scan the QR code shown by /remote-control")
                    .font(Theme.secondaryText.weight(.medium))
                    .foregroundStyle(Color.white)
                Spacer(minLength: 8)
                Button(action: onCancel) {
                    Image(systemName: "xmark")
                        .font(.system(size: 15, weight: .bold))
                        .foregroundStyle(Color.white)
                        .frame(width: 34, height: 34)
                        .background(.black.opacity(0.5), in: Circle())
                }
                .accessibilityLabel("Close")
            }
            .padding(.horizontal, 16)
            .padding(.vertical, 10)
            .background(.black.opacity(0.45))
        }
    }

    @ViewBuilder
    private var scanner: some View {
        switch AVCaptureDevice.authorizationStatus(for: .video) {
        case .denied, .restricted:
            unavailable("Camera access is off. Turn it on in Settings, or use Enter link instead.")
        default:
            if DataScannerViewController.isSupported {
                DataScannerView(onScan: onScan)
            } else if AVCaptureDevice.default(for: .video) != nil {
                CameraScannerView(onScan: onScan)
            } else {
                unavailable("No camera is available on this device. Use Enter link instead.")
            }
        }
    }

    private func unavailable(_ message: String) -> some View {
        Text(message)
            .font(Theme.body)
            .foregroundStyle(Theme.foreground)
            .multilineTextAlignment(.center)
            .padding(32)
    }
}
