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
                    LazyVStack(alignment: .leading, spacing: 0) {
                        ForEach(Array(timeline.items.enumerated()), id: \.element.id) { index, item in
                            TimelineRow(
                                item: item,
                                previous: index > 0 ? timeline.items[index - 1] : nil,
                                next: index + 1 < timeline.items.count ? timeline.items[index + 1] : nil,
                                live: timeline.busy
                            )
                        }
                        if timeline.busy {
                            WorkingIndicator()
                        }
                    }
                    Color.clear.frame(height: 1).id(bottomID)
                }
                .padding(.horizontal, 14)
                .padding(.top, 10)
                .padding(.bottom, 12)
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
            .overlay(alignment: .bottomTrailing) {
                if !following {
                    Button {
                        following = true
                        withAnimation(.easeOut(duration: 0.25)) {
                            proxy.scrollTo(bottomID, anchor: .bottom)
                        }
                    } label: {
                        Image(systemName: "arrow.down")
                            .font(.system(size: 14, weight: .semibold))
                            .foregroundStyle(Theme.text)
                            .frame(width: 36, height: 36)
                            .background(Theme.surface, in: Circle())
                            .overlay(Circle().strokeBorder(Theme.cardBorder, lineWidth: 1))
                    }
                    .accessibilityLabel("Scroll to the latest")
                    .padding(14)
                    .transition(.opacity)
                }
            }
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
