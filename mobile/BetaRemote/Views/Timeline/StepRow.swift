import SwiftUI

enum StepDot {
    case text
    case success
    case failure
    case progress

    var color: Color {
        switch self {
        case .text: Theme.secondary.opacity(0.6)
        case .success: Theme.dotSuccess
        case .failure: Theme.dotFailure
        case .progress: Theme.orange
        }
    }
}

struct StepRow<Content: View>: View {
    let dot: StepDot
    @ViewBuilder let content: Content

    private let paddingTop: CGFloat = 7

    var body: some View {
        content
            .frame(maxWidth: .infinity, alignment: .leading)
            .padding(.top, paddingTop)
            .padding(.bottom, 7)
            .padding(.leading, Theme.gutter)
            .overlay(alignment: .topLeading) {
                Dot(dot: dot)
                    .padding(.leading, Theme.dotCenter - Theme.dotSize / 2)
                    .padding(.top, paddingTop + Theme.bodyLineHeight / 2 - Theme.lineSpacing / 2 - Theme.dotSize / 2)
            }
    }
}

private struct Dot: View {
    let dot: StepDot

    var body: some View {
        let circle = Circle().fill(dot.color).frame(width: Theme.dotSize, height: Theme.dotSize)
        if dot == .progress {
            circle.phaseAnimator([1.0, 0.25]) { view, opacity in
                view.opacity(opacity)
            } animation: { _ in
                .linear(duration: 0.5)
            }
        } else {
            circle
        }
    }
}
