import SwiftUI

enum DemoScene: String, Sendable {
    case chat
    case palette
    case models
    case modes
    case agents
    case plus
    case mention
}

extension EnvironmentValues {
    @Entry var demoScene: DemoScene = .chat
}
