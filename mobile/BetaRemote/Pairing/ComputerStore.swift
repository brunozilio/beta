import Foundation
import Observation

@MainActor
@Observable
final class ComputerStore {
    private static let listKey = "computers"
    private static let lastUsedKey = "lastUsedComputer"

    private(set) var computers: [Computer] = []
    @ObservationIgnored private let defaults: UserDefaults
    @ObservationIgnored private let keychain = Keychain(service: "ai.sofik.beta.remote")

    init(defaults: UserDefaults = .standard) {
        self.defaults = defaults
        if let data = defaults.data(forKey: Self.listKey), let saved = try? JSONDecoder().decode([Computer].self, from: data) {
            computers = saved
        }
    }

    var lastUsed: Computer? {
        let id = defaults.string(forKey: Self.lastUsedKey)
        return computers.first { $0.id == id }
    }

    func save(_ link: PairingLink) -> Computer {
        let known = computers.first { $0.address == Computer(host: link.host, port: link.port, name: "").address }
        let computer = Computer(host: link.host, port: link.port, name: link.name != link.host ? link.name : known?.name ?? link.host)
        keychain.set(link.key, for: computer.id)
        computers.removeAll { $0.id == computer.id }
        computers.insert(computer, at: 0)
        persist()
        return computer
    }

    func key(for computer: Computer) -> String? {
        keychain.get(computer.id)
    }

    func forget(_ computer: Computer) {
        keychain.delete(computer.id)
        computers.removeAll { $0.id == computer.id }
        if defaults.string(forKey: Self.lastUsedKey) == computer.id {
            defaults.removeObject(forKey: Self.lastUsedKey)
        }
        persist()
    }

    func markUsed(_ computer: Computer) {
        defaults.set(computer.id, forKey: Self.lastUsedKey)
    }

    func markSeen(_ computer: Computer, named name: String?) {
        guard let index = computers.firstIndex(where: { $0.id == computer.id }) else { return }
        computers[index].lastSeen = .now
        if let name {
            computers[index].name = name
        }
        persist()
    }

    private func persist() {
        if let data = try? JSONEncoder().encode(computers) {
            defaults.set(data, forKey: Self.listKey)
        }
    }
}
