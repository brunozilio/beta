import Foundation

struct Turn: Identifiable, Equatable, Sendable {
    let prompt: Item?
    var items: [Item]

    var id: Int { prompt?.id ?? -1 }

    static func group(_ items: [Item]) -> [Turn] {
        items.reduce(into: [Turn]()) { turns, item in
            if item.isUser {
                turns.append(Turn(prompt: item, items: []))
            } else if turns.isEmpty {
                turns.append(Turn(prompt: nil, items: [item]))
            } else {
                turns[turns.count - 1].items.append(item)
            }
        }
    }
}
