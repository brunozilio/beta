import AVFoundation
import SwiftUI
import VisionKit

struct ScannerScreen: View {
    let fontSize: CGFloat
    let onScan: (String) -> Void
    let onCancel: () -> Void

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            Spacer(minLength: 0)
            VStack(alignment: .leading, spacing: 0) {
                line([.bold("Scan QR code")])
                line([.dim("Point the camera at the code /remote-control shows on your computer.")])
                line([])
                scanner
                    .aspectRatio(1, contentMode: .fit)
                    .frame(maxWidth: .infinity)
                    .clipped()
                    .overlay(Rectangle().stroke(TerminalPalette.muted.color, lineWidth: 1))
                line([])
                Button(action: onCancel) {
                    line([.accent("\(CLIDialog.pointer) 1. Back")])
                }
            }
            .padding(.horizontal, cell * 2)
            .padding(.vertical, lineHeight)
            .overlay(RoundedRectangle(cornerRadius: cell * 0.6).stroke(TerminalPalette.accent.color, lineWidth: 1))
            .padding(.horizontal, TerminalView.inset + cell * 2)
            line([.dim("    point at the QR code · tap Back to return")])
                .padding(.horizontal, TerminalView.inset)
        }
        .padding(.bottom, lineHeight)
    }

    private var cell: CGFloat {
        TerminalFont.sized(fontSize).cellWidth
    }

    private var lineHeight: CGFloat {
        TerminalFont.sized(fontSize).lineHeight
    }

    private func line(_ spans: [Span]) -> some View {
        spans.text(size: fontSize)
            .frame(maxWidth: .infinity, minHeight: lineHeight, alignment: .leading)
    }

    @ViewBuilder
    private var scanner: some View {
        switch AVCaptureDevice.authorizationStatus(for: .video) {
        case .denied, .restricted:
            unavailable("Camera access is off. Turn it on in Settings, or go back and use Enter link.")
        default:
            if DataScannerViewController.isSupported {
                DataScannerView(onScan: onScan)
            } else if AVCaptureDevice.default(for: .video) != nil {
                CameraScannerView(onScan: onScan)
            } else {
                unavailable("No camera on this device. Go back and use Enter link.")
            }
        }
    }

    private func unavailable(_ message: String) -> some View {
        ZStack {
            TerminalPalette.background.color
            [Span.dim(message)].text(size: fontSize)
                .multilineTextAlignment(.center)
                .padding(cell * 2)
        }
    }
}
