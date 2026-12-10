import SwiftUI

struct TimelineView: View {
    let timeline: Timeline
    @State private var following = true
    @State private var lastOffset: CGFloat = 0
    @State private var viewportHeight: CGFloat = 0

    private let bottomID = "timeline-bottom"
    private let space = "timeline"

    var body: some View {
        ScrollViewReader { proxy in
            ScrollView {
                VStack(spacing: 0) {
                    LazyVStack(alignment: .leading, spacing: 0, pinnedViews: [.sectionHeaders]) {
                        ForEach(Turn.group(timeline.items)) { turn in
                            if let prompt = turn.prompt {
                                Section {
                                    rows(of: turn)
                                } header: {
                                    PromptHeader(item: prompt)
                                }
                            } else {
                                rows(of: turn)
                            }
                        }
                        if timeline.busy {
                            WorkingIndicator()
                        }
                    }
                    Color.clear.frame(height: 1).id(bottomID)
                }
                .padding(.horizontal, 12)
                .padding(.bottom, 16)
                .onGeometryChange(for: CGRect.self) { $0.frame(in: .named(space)) } action: { track($0) }
            }
            .coordinateSpace(.named(space))
            .defaultScrollAnchor(.bottom)
            .scrollDismissesKeyboard(.interactively)
            .onGeometryChange(for: CGFloat.self) { $0.size.height } action: { height in
                viewportHeight = height
                if following {
                    proxy.scrollTo(bottomID, anchor: .bottom)
                }
            }
            .onChange(of: timeline.revision) {
                guard following else { return }
                withAnimation(.easeOut(duration: 0.2)) {
                    proxy.scrollTo(bottomID, anchor: .bottom)
                }
            }
            .overlay(alignment: .bottom) {
                if !following {
                    Button {
                        following = true
                        withAnimation(.easeOut(duration: 0.25)) {
                            proxy.scrollTo(bottomID, anchor: .bottom)
                        }
                    } label: {
                        Image(systemName: "arrow.down")
                            .font(.system(size: 12, weight: .semibold))
                            .foregroundStyle(Theme.foreground)
                            .frame(width: 28, height: 28)
                            .background(Theme.input, in: Circle())
                            .overlay(Circle().strokeBorder(Theme.inputBorder, lineWidth: 1))
                    }
                    .buttonStyle(.plain)
                    .accessibilityLabel("Scroll to the latest")
                    .padding(10)
                    .transition(.opacity)
                }
            }
        }
    }

    private func rows(of turn: Turn) -> some View {
        ForEach(Array(turn.items.enumerated()), id: \.element.id) { index, item in
            TimelineRow(item: item, stamped: index == 0 && Stamp.differs(item.date, from: turn.prompt?.date), live: timeline.busy)
        }
    }

    private func track(_ frame: CGRect) {
        let offset = -frame.minY
        if offset < lastOffset - 2 {
            following = false
        }
        if frame.maxY - viewportHeight < 48 {
            following = true
        }
        lastOffset = offset
    }
}

private struct PromptHeader: View {
    let item: Item

    var body: some View {
        if case .user(let text, let files) = item.body {
            VStack(alignment: .leading, spacing: 2) {
                Stamp(date: item.date)
                UserMessageView(text: text, files: files)
            }
            .padding(.top, 6)
            .padding(.bottom, 6)
            .background(Theme.page)
        }
    }
}

struct Stamp: View {
    let date: Date

    static func differs(_ date: Date, from other: Date?) -> Bool {
        guard let other else { return true }
        return !Calendar.current.isDate(date, equalTo: other, toGranularity: .minute)
    }

    var body: some View {
        Text(date.formatted(date: .omitted, time: .shortened))
            .font(.system(size: Theme.scaled(10)))
            .foregroundStyle(Theme.secondary.opacity(0.7))
            .frame(maxWidth: .infinity, alignment: .trailing)
    }
}
