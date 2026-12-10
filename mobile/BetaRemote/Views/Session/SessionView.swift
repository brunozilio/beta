import SwiftUI

struct SessionView: View {
    let remote: RemoteModel
    @State private var draft = ""
    @State private var creating = false

    private var timeline: Timeline { remote.timeline }

    var body: some View {
        GeometryReader { geometry in
            VStack(spacing: 0) {
                Header(title: title, phase: remote.phase) {
                    if !timeline.changes.isEmpty {
                        DiffCounter(count: timeline.changes)
                    }
                    HeaderButton(symbol: "clock", label: "Sessions", action: remote.leave)
                    HeaderButton(symbol: "square.and.pencil", label: "New session") { creating = true }
                }
                ConnectionBanner(phase: remote.phase, onRetry: remote.activate)
                if timeline.items.isEmpty && !timeline.busy {
                    EmptySessionView(name: remote.computerName, workspace: workspace)
                } else {
                    TimelineView(timeline: timeline)
                        .environment(\.stopAgent) { remote.stopAgent($0) }
                }
                bottomBar(maxCardHeight: geometry.size.height * 0.35)
            }
        }
        .background(Theme.page)
        .sensoryFeedback(trigger: timeline.prompts.count) { old, new in
            new > old ? .warning : nil
        }
        .sheet(isPresented: $creating) {
            NewSessionSheet(remote: remote)
        }
        .sheet(item: openPanel) { panel in
            PanelSheet(panel: panel) { remote.reply(to: panel, with: $0) }
        }
    }

    private var title: String {
        let candidates = [timeline.info.title, remote.state.openSummary?.title ?? "", SessionTitle.folderName(workspace), remote.computerName]
        return candidates.first { !$0.isEmpty } ?? ""
    }

    private var workspace: String {
        timeline.info.workspace.isEmpty ? remote.state.openSummary?.workspace ?? "" : timeline.info.workspace
    }

    private var panel: Panel? {
        guard case .panel(let panel) = timeline.prompts.first else { return nil }
        return panel
    }

    private var openPanel: Binding<Panel?> {
        Binding(get: { panel }, set: { value in
            if value == nil, let panel {
                remote.reply(to: panel, with: nil)
            }
        })
    }

    private var composerContext: ComposerContext {
        ComposerContext(
            title: title,
            busy: timeline.busy,
            model: timeline.info.model.isEmpty ? remote.state.openSummary?.model ?? "" : timeline.info.model,
            effort: timeline.info.effort,
            mode: timeline.info.mode,
            modes: timeline.modes,
            context: timeline.info.context,
            agents: timeline.agents,
            runningAgents: timeline.runningAgents,
            menu: timeline.menu
        )
    }

    private func bottomBar(maxCardHeight: CGFloat) -> some View {
        VStack(spacing: 6) {
            if let notice = remote.state.notice {
                NoticeView(notice: notice, onDismiss: remote.dismissNotice)
            }
            if let note = timeline.note {
                PanelNote(panel: note, onDismiss: remote.dismissNote)
            }
            if let prompt = timeline.prompts.first, panel == nil {
                promptCard(prompt, maxBodyHeight: maxCardHeight)
                    .transition(.move(edge: .bottom).combined(with: .opacity))
            } else if !timeline.tasks.isEmpty && !draft.hasPrefix("/") {
                TasksCard(tasks: timeline.tasks)
            }
            if !timeline.queue.isEmpty {
                QueueList(items: timeline.queue)
            }
            Composer(
                text: $draft,
                context: composerContext,
                onSend: send,
                onInterrupt: remote.interrupt,
                onCommand: { _ = remote.send($0) },
                onMode: remote.choose(mode:)
            )
        }
        .padding(.horizontal, 8)
        .padding(.top, 4)
        .padding(.bottom, 6)
        .animation(.snappy(duration: 0.25), value: timeline.prompts.first?.id)
    }

    @ViewBuilder
    private func promptCard(_ prompt: Prompt, maxBodyHeight: CGFloat) -> some View {
        let queued = timeline.prompts.count - 1
        switch prompt {
        case .approval(let approval):
            ApprovalCard(approval: approval, queued: queued, maxBodyHeight: maxBodyHeight) { answer in
                remote.answer(approval, with: answer)
            }
            .id(approval.id)
        case .question(let question):
            AskCard(question: question, maxBodyHeight: maxBodyHeight) { choices in
                remote.reply(to: question, with: choices)
            }
            .id(question.id)
        case .panel:
            EmptyView()
        }
    }

    private func send() {
        if remote.send(draft) {
            draft = ""
        }
    }
}
