import CoreGraphics

struct GridSize: Equatable, Hashable, Sendable {
    let columns: Int
    let rows: Int

    init(columns: Int, rows: Int) {
        self.columns = max(columns, 1)
        self.rows = max(rows, 1)
    }

    static func fitting(width: CGFloat, height: CGFloat, cellWidth: CGFloat, lineHeight: CGFloat) -> GridSize {
        guard cellWidth > 0, lineHeight > 0 else { return GridSize(columns: 1, rows: 1) }
        return GridSize(columns: Int((width / cellWidth).rounded(.down)), rows: Int((height / lineHeight).rounded(.down)))
    }
}
