import SwiftUI

extension View {
    func popoverStyle(width: CGFloat = 290) -> some View {
        frame(width: width)
            .padding(.vertical, 4)
            .presentationCompactAdaptation(.popover)
            .presentationBackground(Theme.popover)
    }
}

struct MenuHeading: View {
    let text: String
    var hint: String?

    var body: some View {
        HStack {
            Text(text)
            Spacer(minLength: 8)
            if let hint {
                Text(hint)
            }
        }
        .font(Theme.meta)
        .foregroundStyle(Theme.secondary)
        .padding(.horizontal, 12)
        .padding(.top, 6)
        .padding(.bottom, 4)
    }
}

struct MenuRow: View {
    var symbol: String?
    let title: String
    var detail = ""
    var checked = false
    let action: () -> Void

    var body: some View {
        Button(action: action) {
            HStack(alignment: .center, spacing: 10) {
                if let symbol {
                    Image(systemName: symbol)
                        .font(.system(size: 13))
                        .foregroundStyle(Theme.secondary)
                        .frame(width: 18)
                }
                VStack(alignment: .leading, spacing: 1) {
                    Text(title)
                        .font(Theme.body)
                        .foregroundStyle(Theme.foreground)
                        .lineLimit(1)
                    if !detail.isEmpty {
                        Text(detail)
                            .font(.system(size: Theme.scaled(10.5)))
                            .foregroundStyle(Theme.secondary)
                            .lineLimit(2)
                    }
                }
                Spacer(minLength: 8)
                if checked {
                    Image(systemName: "checkmark")
                        .font(.system(size: 11, weight: .semibold))
                        .foregroundStyle(Theme.foreground)
                }
            }
            .padding(.horizontal, 12)
            .padding(.vertical, 6)
            .frame(minHeight: 32)
            .contentShape(Rectangle())
        }
        .buttonStyle(PressedFill())
        .padding(.horizontal, 4)
        .accessibilityAddTraits(checked ? .isSelected : [])
    }
}

struct MenuSeparator: View {
    var body: some View {
        Rectangle()
            .fill(Theme.inputBorder)
            .frame(height: 0.5)
            .padding(.vertical, 4)
    }
}

struct EffortRow: View {
    let levels: [MenuEntry]
    let current: String
    let onPick: (String) -> Void

    var body: some View {
        HStack(spacing: 10) {
            Image(systemName: "gauge.with.dots.needle.50percent")
                .font(.system(size: 13))
                .foregroundStyle(Theme.secondary)
                .frame(width: 18)
            Text("\(Text("Effort").foregroundStyle(Theme.foreground)) \(Text(current.isEmpty ? "" : "(\(EffortName.display(current)))").foregroundStyle(Theme.secondary))")
                .font(Theme.body)
                .lineLimit(1)
            Spacer(minLength: 8)
            EffortSlider(levels: levels.map(\.name), current: current, onPick: onPick)
        }
        .padding(.horizontal, 16)
        .frame(minHeight: 34)
    }
}

struct EffortSlider: View {
    let levels: [String]
    let current: String
    let onPick: (String) -> Void

    private var index: Int? {
        levels.firstIndex(of: current)
    }

    var body: some View {
        HStack(spacing: 0) {
            ForEach(Array(levels.enumerated()), id: \.offset) { offset, level in
                Button { onPick(level) } label: {
                    ZStack {
                        if offset == index {
                            Circle().fill(Color.white).frame(width: 11, height: 11)
                        } else {
                            Circle()
                                .fill(Color.white.opacity(offset < (index ?? 0) ? 0.85 : 0.35))
                                .frame(width: 3.5, height: 3.5)
                        }
                    }
                    .frame(width: 15, height: 18)
                    .contentShape(Rectangle())
                }
                .buttonStyle(.plain)
                .accessibilityLabel(EffortName.display(level))
                .accessibilityAddTraits(offset == index ? .isSelected : [])
            }
        }
        .padding(.horizontal, 3)
        .background {
            Capsule()
                .fill(Theme.inputBorder)
                .overlay(alignment: .leading) {
                    GeometryReader { geometry in
                        Capsule()
                            .fill(Theme.focus)
                            .frame(width: filledWidth(geometry.size.width))
                    }
                }
                .clipShape(Capsule())
        }
    }

    private func filledWidth(_ total: CGFloat) -> CGFloat {
        guard let index, !levels.isEmpty else { return 0 }
        return 3 + 15 * CGFloat(index) + 13
    }
}
