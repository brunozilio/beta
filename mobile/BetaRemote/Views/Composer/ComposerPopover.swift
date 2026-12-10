import Foundation

enum ComposerPopover: Equatable {
    case plus
    case agents
    case model
    case mode
}

struct ComposerContext {
    let title: String
    let busy: Bool
    let model: String
    let effort: String
    let mode: String
    let modes: [String]
    let context: Int
    let agents: Int
    let runningAgents: Int
    let menu: SlashMenu

    var models: [MenuEntry] { menu.entries(for: "model") }
    var efforts: [MenuEntry] { menu.entries(for: "effort") }

    func modeDescription(_ name: String) -> String {
        menu.entries(for: "mode").first { $0.name == name }?.description ?? ""
    }
}
