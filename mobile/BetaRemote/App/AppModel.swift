import Foundation
import Observation

@MainActor
@Observable
final class AppModel {
    let store = ComputerStore()
    private(set) var remote: RemoteModel?
    var showingComputers = false
    var pairingError: String?
    private(set) var demoScene = DemoScene.chat

    init(arguments: [String] = ProcessInfo.processInfo.arguments) {
        if let setup = DemoSetup.from(arguments) {
            remote = DemoData.remote(setup)
            demoScene = setup.scene
        } else if let computer = store.lastUsed {
            connect(to: computer)
        }
    }

    func connect(to computer: Computer) {
        guard let key = store.key(for: computer), let endpoint = computer.endpoint(key: key) else {
            pairingError = "The key for \(computer.name) is missing. Scan its QR code again."
            return
        }
        remote?.deactivate()
        store.markUsed(computer)
        let store = store
        let remote = RemoteModel(computer: computer, endpoint: endpoint) { name in store.markSeen(computer, named: name) }
        self.remote = remote
        showingComputers = false
        remote.activate()
    }

    func pair(_ link: PairingLink) {
        connect(to: store.save(link))
    }

    func open(_ url: URL) {
        switch PairingLink.parse(url.absoluteString) {
        case .success(let link): pair(link)
        case .failure(let failure): pairingError = failure.message
        }
    }

    func forget(_ computer: Computer) {
        if remote?.computer.id == computer.id {
            remote?.deactivate()
            remote = nil
        }
        store.forget(computer)
    }
}
