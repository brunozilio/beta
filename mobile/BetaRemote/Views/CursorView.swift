import UIKit

final class CursorView: UIView {
    private var cell = Cell.blank
    private var font = TerminalFont.sized(TerminalFont.defaultSize)

    override init(frame: CGRect) {
        super.init(frame: frame)
        isOpaque = false
        isUserInteractionEnabled = false
    }

    required init?(coder: NSCoder) {
        nil
    }

    func show(_ cell: Cell, font: TerminalFont, frame: CGRect) {
        let moved = frame != self.frame || isHidden
        self.cell = cell
        self.font = font
        self.frame = frame
        isHidden = false
        setNeedsDisplay()
        if moved {
            blink()
        }
    }

    func hide() {
        isHidden = true
        layer.removeAllAnimations()
    }

    override func draw(_ rect: CGRect) {
        guard let context = UIGraphicsGetCurrentContext() else { return }
        let colors = TerminalPalette.colors(of: cell.style)
        let painter = GridPainter(font: font, origin: .zero)
        painter.paint(cell, at: CellPosition(row: 0, column: 0), colors: (colors.background, colors.foreground), in: context)
    }

    private func blink() {
        layer.removeAllAnimations()
        let animation = CAKeyframeAnimation(keyPath: "opacity")
        animation.values = [1, 0]
        animation.keyTimes = [0, 0.5, 1]
        animation.calculationMode = .discrete
        animation.duration = 1.06
        animation.repeatCount = .infinity
        animation.beginTime = CACurrentMediaTime() + 0.53
        animation.fillMode = .backwards
        layer.add(animation, forKey: "blink")
    }
}
