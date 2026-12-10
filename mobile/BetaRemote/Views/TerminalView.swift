import UIKit

final class TerminalView: UIView, UIKeyInput, UIGestureRecognizerDelegate {
    enum PressMode {
        case mouse
        case hold
    }

    static let inset: CGFloat = 4

    var grid = TerminalGrid(columns: 1, rows: 1) {
        didSet {
            guard grid != oldValue else { return }
            setNeedsDisplay()
            placeCursor()
        }
    }

    var fontSize = TerminalFont.defaultSize {
        didSet {
            guard fontSize != oldValue else { return }
            font = TerminalFont.sized(fontSize)
            wheel = WheelAccumulator(lineHeight: font.lineHeight)
            setNeedsLayout()
            setNeedsDisplay()
        }
    }

    var pressMode = PressMode.mouse
    var showsShortcuts = true
    var wantsFocus = false
    var keyboardRows: (TerminalGrid) -> ClosedRange<Int>? = { _ in nil }
    var onInput: (TerminalInput) -> Void = { _ in }
    var onTap: (CellPosition) -> Void = { _ in }
    var onHold: (CellPosition) -> Void = { _ in }
    var onResize: (GridSize) -> Void = { _ in }
    var onFontSize: (CGFloat) -> Void = { _ in }
    var onFocus: (Bool) -> Void = { _ in }

    var autocorrectionType = UITextAutocorrectionType.no
    var autocapitalizationType = UITextAutocapitalizationType.none
    var spellCheckingType = UITextSpellCheckingType.no
    var smartQuotesType = UITextSmartQuotesType.no
    var smartDashesType = UITextSmartDashesType.no
    var smartInsertDeleteType = UITextSmartInsertDeleteType.no
    var inlinePredictionType = UITextInlinePredictionType.no
    var keyboardAppearance = UIKeyboardAppearance.dark
    var keyboardType = UIKeyboardType.asciiCapable
    var returnKeyType = UIReturnKeyType.default
    var textContentType: UITextContentType! = nil

    private var font = TerminalFont.sized(TerminalFont.defaultSize)
    private let cursorView = CursorView()
    private lazy var shortcutBar: ShortcutBar = {
        let bar = ShortcutBar()
        bar.onInput = { [weak self] input in self?.onInput(input) }
        bar.onHide = { [weak self] in _ = self?.resignFirstResponder() }
        return bar
    }()
    private var reported: GridSize?
    private var wheel = WheelAccumulator(lineHeight: TerminalFont.sized(TerminalFont.defaultSize).lineHeight)
    private var wheelCell = CellPosition(row: 0, column: 0)
    private var momentum: CADisplayLink?
    private var velocity: CGFloat = 0
    private var dragged: CellPosition?
    private var pinchStart = TerminalFont.defaultSize
    private let holdGesture = UILongPressGestureRecognizer()
    private let panGesture = UIPanGestureRecognizer()

    override init(frame: CGRect) {
        super.init(frame: frame)
        backgroundColor = TerminalPalette.background.uiColor
        isOpaque = true
        contentMode = .redraw
        addSubview(cursorView)
        cursorView.hide()
        let tap = UITapGestureRecognizer(target: self, action: #selector(tapped(_:)))
        holdGesture.addTarget(self, action: #selector(held(_:)))
        holdGesture.minimumPressDuration = 0.35
        holdGesture.allowableMovement = 10
        panGesture.addTarget(self, action: #selector(panned(_:)))
        panGesture.maximumNumberOfTouches = 1
        panGesture.delegate = self
        let pinch = UIPinchGestureRecognizer(target: self, action: #selector(pinched(_:)))
        for gesture in [tap, holdGesture, panGesture, pinch] {
            addGestureRecognizer(gesture)
        }
    }

    required init?(coder: NSCoder) {
        nil
    }

    private var origin: CGPoint {
        let columns = CGFloat(reported?.columns ?? grid.columns)
        return CGPoint(x: max(((bounds.width - columns * font.cellWidth) / 2).rounded(.down), 0), y: 0)
    }

    private var painter: GridPainter {
        GridPainter(font: font, origin: origin)
    }

    override func layoutSubviews() {
        super.layoutSubviews()
        let size = GridSize.fitting(width: bounds.width - Self.inset * 2, height: bounds.height, cellWidth: font.cellWidth, lineHeight: font.lineHeight)
        if size != reported, bounds.width > 0, bounds.height > 0 {
            reported = size
            Task { @MainActor [weak self] in self?.onResize(size) }
            setNeedsDisplay()
        }
        placeCursor()
    }

    override func didMoveToWindow() {
        super.didMoveToWindow()
        if window != nil, wantsFocus {
            wantsFocus = false
            Task { @MainActor [weak self] in _ = self?.becomeFirstResponder() }
        }
        if window == nil {
            stopMomentum()
        }
    }

    override func draw(_ rect: CGRect) {
        guard let context = UIGraphicsGetCurrentContext() else { return }
        context.setFillColor(TerminalPalette.background.cgColor)
        context.fill(rect)
        let origin = origin
        let first = max(Int(((rect.minY - origin.y) / font.lineHeight).rounded(.down)), 0)
        let last = min(Int(((rect.maxY - origin.y) / font.lineHeight).rounded(.up)), grid.rows)
        guard first < last else { return }
        painter.paint(grid, rows: first..<last, in: context)
    }

    private func placeCursor() {
        let cursor = grid.cursor
        guard grid.cursorVisible, (0..<grid.rows).contains(cursor.row) else {
            cursorView.hide()
            return
        }
        let column = min(cursor.column, grid.columns - 1)
        cursorView.show(grid[cursor.row, column], font: font, frame: painter.cellRect(row: cursor.row, column: column))
    }

    private func cell(at point: CGPoint) -> CellPosition {
        let origin = origin
        let row = Int(((point.y - origin.y) / font.lineHeight).rounded(.down))
        let column = Int(((point.x - origin.x) / font.cellWidth).rounded(.down))
        return CellPosition(row: min(max(row, 0), grid.rows - 1), column: min(max(column, 0), grid.columns - 1))
    }

    @objc private func tapped(_ gesture: UITapGestureRecognizer) {
        stopMomentum()
        let cell = cell(at: gesture.location(in: self))
        if let link = grid[cell.row, cell.column].link, let url = URL(string: link) {
            UIApplication.shared.open(url)
            return
        }
        let typing = keyboardRows(grid)?.contains(cell.row) ?? false
        if typing, !isFirstResponder {
            _ = becomeFirstResponder()
            return
        }
        if !typing, pressMode == .hold, isFirstResponder {
            _ = resignFirstResponder()
        }
        onTap(cell)
    }

    @objc private func held(_ gesture: UILongPressGestureRecognizer) {
        let cell = cell(at: gesture.location(in: self))
        switch (pressMode, gesture.state) {
        case (.hold, .began):
            UIImpactFeedbackGenerator(style: .medium).impactOccurred()
            onHold(cell)
        case (.mouse, .began):
            stopMomentum()
            dragged = cell
            UISelectionFeedbackGenerator().selectionChanged()
            onInput(.mouse(.press, cell))
        case (.mouse, .changed):
            guard cell != dragged else { return }
            dragged = cell
            onInput(.mouse(.drag, cell))
        case (.mouse, .ended), (.mouse, .cancelled):
            dragged = nil
            onInput(.mouse(.release, cell))
        default:
            break
        }
    }

    @objc private func panned(_ gesture: UIPanGestureRecognizer) {
        switch gesture.state {
        case .began:
            stopMomentum()
            wheel.reset()
            wheelCell = cell(at: gesture.location(in: self))
        case .changed:
            let distance = -gesture.translation(in: self).y
            gesture.setTranslation(.zero, in: self)
            roll(distance)
        case .ended:
            velocity = -gesture.velocity(in: self).y
            startMomentum()
        default:
            break
        }
    }

    private func roll(_ distance: CGFloat) {
        for down in wheel.scroll(by: distance) {
            onInput(.wheel(up: !down, at: wheelCell))
        }
    }

    private func startMomentum() {
        guard abs(velocity) > 200 else { return }
        let link = CADisplayLink(target: self, selector: #selector(coast(_:)))
        link.add(to: .main, forMode: .common)
        momentum = link
    }

    private func stopMomentum() {
        momentum?.invalidate()
        momentum = nil
    }

    @objc private func coast(_ link: CADisplayLink) {
        let elapsed = max(link.targetTimestamp - link.timestamp, 1.0 / 120)
        roll(velocity * elapsed)
        velocity *= pow(0.998, elapsed * 1000)
        if abs(velocity) < 40 {
            stopMomentum()
        }
    }

    @objc private func pinched(_ gesture: UIPinchGestureRecognizer) {
        switch gesture.state {
        case .began:
            stopMomentum()
            pinchStart = fontSize
        case .changed:
            let size = TerminalFont.clamped(pinchStart * gesture.scale)
            guard size != fontSize else { return }
            fontSize = size
            onFontSize(size)
        default:
            break
        }
    }

    override func gestureRecognizerShouldBegin(_ gesture: UIGestureRecognizer) -> Bool {
        guard gesture === panGesture else { return super.gestureRecognizerShouldBegin(gesture) }
        let speed = panGesture.velocity(in: self)
        return abs(speed.y) >= abs(speed.x)
    }

    override var canBecomeFirstResponder: Bool { true }

    override func becomeFirstResponder() -> Bool {
        let became = super.becomeFirstResponder()
        if became {
            onFocus(true)
        }
        return became
    }

    override func resignFirstResponder() -> Bool {
        let resigned = super.resignFirstResponder()
        if resigned {
            onFocus(false)
        }
        return resigned
    }

    override var inputAccessoryView: UIView? {
        showsShortcuts ? shortcutBar : nil
    }

    var hasText: Bool { true }

    func insertText(_ text: String) {
        onInput(.typed(text))
    }

    func deleteBackward() {
        onInput(.key(.backspace))
    }

    override func canPerformAction(_ action: Selector, withSender sender: Any?) -> Bool {
        action == #selector(paste(_:)) ? UIPasteboard.general.hasStrings : false
    }

    override func paste(_ sender: Any?) {
        if let text = UIPasteboard.general.string {
            onInput(.paste(text))
        }
    }

    private static let hardwareKeys: [(input: String, modifiers: UIKeyModifierFlags, key: TerminalKey)] = [
        (UIKeyCommand.inputUpArrow, [], .up),
        (UIKeyCommand.inputDownArrow, [], .down),
        (UIKeyCommand.inputLeftArrow, [], .left),
        (UIKeyCommand.inputRightArrow, [], .right),
        (UIKeyCommand.inputEscape, [], .escape),
        (UIKeyCommand.inputPageUp, [], .pageUp),
        (UIKeyCommand.inputPageDown, [], .pageDown),
        (UIKeyCommand.inputHome, [], .home),
        (UIKeyCommand.inputEnd, [], .end),
        ("\t", .shift, .backTab),
        ("\r", .alternate, .newline),
        ("c", .control, .interrupt),
        ("o", .control, .expand),
    ]

    override var keyCommands: [UIKeyCommand]? {
        Self.hardwareKeys.map { entry in
            let command = UIKeyCommand(input: entry.input, modifierFlags: entry.modifiers, action: #selector(pressed(_:)))
            command.wantsPriorityOverSystemBehavior = true
            return command
        }
    }

    @objc private func pressed(_ command: UIKeyCommand) {
        let entry = Self.hardwareKeys.first { $0.input == command.input && $0.modifiers == command.modifierFlags }
        if let entry {
            onInput(.key(entry.key))
        }
    }
}
