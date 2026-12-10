import SwiftUI

struct SwitchDivider: View {
    let text: String

    var body: some View {
        HStack(spacing: 8) {
            WavyLine().stroke(Theme.inputBorder, lineWidth: 1).frame(height: 6)
            Text(text)
                .font(Theme.meta)
                .foregroundStyle(Theme.secondary.opacity(0.8))
                .lineLimit(1)
                .layoutPriority(1)
            WavyLine().stroke(Theme.inputBorder, lineWidth: 1).frame(height: 6)
        }
        .padding(.vertical, 12)
        .accessibilityElement(children: .ignore)
        .accessibilityLabel(text)
    }
}

struct WavyLine: Shape {
    var wavelength: CGFloat = 7

    func path(in rect: CGRect) -> Path {
        var path = Path()
        let middle = rect.midY
        let amplitude = rect.height / 2
        path.move(to: CGPoint(x: rect.minX, y: middle))
        var x = rect.minX
        while x < rect.maxX {
            x += 1
            let y = middle + amplitude * sin((x - rect.minX) / wavelength * 2 * .pi)
            path.addLine(to: CGPoint(x: x, y: y))
        }
        return path
    }
}
