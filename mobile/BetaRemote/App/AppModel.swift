import Foundation
import Observation

@MainActor
@Observable
final class AppModel {
    let store = ComputerStore()
    private(set) var remote: RemoteModel?
    var showingComputers = false
    var pairingError: String?

    init(arguments: [String] = ProcessInfo.processInfo.arguments) {
        if arguments.contains("-demo-list") {
            remote = DemoData.remote(openSession: false)
        } else if arguments.contains("-demo") {
            remote = DemoData.remote(openSession: true)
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
        let remote = RemoteModel(computer: computer, endpoint: endpoint) { store.markSeen(computer) }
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
