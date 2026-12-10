import UIKit

final class ShortcutBar: UIView {
    struct Shortcut {
        let label: String
        let input: () -> TerminalInput?
    }

    static let shortcuts: [Shortcut] = [
        Shortcut(label: "esc") { .key(.escape) },
        Shortcut(label: "mode") { .key(.backTab) },
        Shortcut(label: "tab") { .key(.tab) },
        Shortcut(label: "↑") { .key(.up) },
        Shortcut(label: "↓") { .key(.down) },
        Shortcut(label: "←") { .key(.left) },
        Shortcut(label: "→") { .key(.right) },
        Shortcut(label: "/") { .text("/") },
        Shortcut(label: "@") { .text("@") },
        Shortcut(label: "!") { .text("!") },
        Shortcut(label: "ctrl+c") { .key(.interrupt) },
        Shortcut(label: "ctrl+o") { .key(.expand) },
        Shortcut(label: "⏎ newline") { .key(.newline) },
        Shortcut(label: "pgup") { .key(.pageUp) },
        Shortcut(label: "pgdn") { .key(.pageDown) },
        Shortcut(label: "home") { .key(.home) },
        Shortcut(label: "end") { .key(.end) },
        Shortcut(label: "paste") { UIPasteboard.general.string.map { .paste($0) } },
    ]

    static let height: CGFloat = 46

    var onInput: (TerminalInput) -> Void = { _ in }
    var onHide: () -> Void = {}

    init() {
        super.init(frame: CGRect(x: 0, y: 0, width: 320, height: Self.height))
        autoresizingMask = .flexibleWidth
        backgroundColor = TerminalPalette.background.uiColor
        let scroll = UIScrollView()
        scroll.showsHorizontalScrollIndicator = false
        scroll.alwaysBounceHorizontal = true
        let row = UIStackView(arrangedSubviews: Self.shortcuts.map { shortcut in
            keycap(shortcut.label) { [weak self] in
                if let input = shortcut.input() {
                    self?.onInput(input)
                }
            }
        })
        row.axis = .horizontal
        row.spacing = 6
        row.alignment = .center
        let hide = keycap("hide") { [weak self] in self?.onHide() }
        let rule = UIView()
        rule.backgroundColor = TerminalPalette.muted.uiColor.withAlphaComponent(0.35)
        for view in [scroll, row, hide, rule] as [UIView] {
            view.translatesAutoresizingMaskIntoConstraints = false
        }
        scroll.addSubview(row)
        addSubview(scroll)
        addSubview(hide)
        addSubview(rule)
        NSLayoutConstraint.activate([
            rule.topAnchor.constraint(equalTo: topAnchor),
            rule.leadingAnchor.constraint(equalTo: leadingAnchor),
            rule.trailingAnchor.constraint(equalTo: trailingAnchor),
            rule.heightAnchor.constraint(equalToConstant: 1 / UIScreen.main.scale),
            scroll.leadingAnchor.constraint(equalTo: safeAreaLayoutGuide.leadingAnchor),
            scroll.topAnchor.constraint(equalTo: topAnchor),
            scroll.bottomAnchor.constraint(equalTo: bottomAnchor),
            scroll.trailingAnchor.constraint(equalTo: hide.leadingAnchor, constant: -6),
            hide.trailingAnchor.constraint(equalTo: safeAreaLayoutGuide.trailingAnchor, constant: -8),
            hide.centerYAnchor.constraint(equalTo: centerYAnchor),
            row.leadingAnchor.constraint(equalTo: scroll.contentLayoutGuide.leadingAnchor, constant: 8),
            row.trailingAnchor.constraint(equalTo: scroll.contentLayoutGuide.trailingAnchor, constant: -8),
            row.topAnchor.constraint(equalTo: scroll.contentLayoutGuide.topAnchor),
            row.bottomAnchor.constraint(equalTo: scroll.contentLayoutGuide.bottomAnchor),
            row.heightAnchor.constraint(equalTo: scroll.frameLayoutGuide.heightAnchor),
        ])
    }

    required init?(coder: NSCoder) {
        nil
    }

    override var intrinsicContentSize: CGSize {
        CGSize(width: UIView.noIntrinsicMetric, height: Self.height)
    }

    private func keycap(_ label: String, action: @escaping () -> Void) -> UIButton {
        var configuration = UIButton.Configuration.plain()
        configuration.contentInsets = NSDirectionalEdgeInsets(top: 6, leading: 10, bottom: 6, trailing: 10)
        configuration.background.cornerRadius = 4
        configuration.background.strokeWidth = 1
        configuration.titleLineBreakMode = .byClipping
        let button = UIButton(configuration: configuration, primaryAction: UIAction { _ in action() })
        button.accessibilityLabel = label
        button.configurationUpdateHandler = { button in
            guard var configuration = button.configuration else { return }
            let color = (button.isHighlighted ? TerminalPalette.accent : TerminalPalette.muted).uiColor
            var title = AttributedString(label)
            title.font = TerminalFont.uiFont(13)
            title.foregroundColor = color
            configuration.attributedTitle = title
            configuration.background.strokeColor = color.withAlphaComponent(button.isHighlighted ? 1 : 0.45)
            configuration.background.backgroundColor = .clear
            button.configuration = configuration
        }
        button.setContentCompressionResistancePriority(.required, for: .horizontal)
        return button
    }
}
