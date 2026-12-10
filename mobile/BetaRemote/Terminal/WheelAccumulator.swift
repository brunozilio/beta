import CoreGraphics

struct WheelAccumulator: Equatable, Sendable {
    static let linesPerWheel: CGFloat = 3

    let step: CGFloat
    private var pending: CGFloat = 0

    init(lineHeight: CGFloat) {
        step = max(lineHeight * Self.linesPerWheel, 1)
    }

    mutating func scroll(by distance: CGFloat) -> [Bool] {
        pending += distance
        var wheels: [Bool] = []
        while abs(pending) >= step {
            let down = pending > 0
            wheels.append(down)
            pending -= down ? step : -step
        }
        return wheels
    }

    mutating func reset() {
        pending = 0
    }
}
