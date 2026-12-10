import SwiftUI

struct Pill: View {
    let text: String
    var fill: Color?

    var body: some View {
        Text(text)
            .font(.caption.weight(.medium))
            .lineLimit(1)
            .fixedSize()
            .foregroundStyle(fill == nil ? Theme.dim : Color.white)
            .padding(.horizontal, 8)
            .padding(.vertical, 4)
            .background {
                if let fill {
                    RoundedRectangle(cornerRadius: 6).fill(fill)
                } else {
                    RoundedRectangle(cornerRadius: 6).strokeBorder(Theme.cardBorder, lineWidth: 1)
                }
            }
    }
}
