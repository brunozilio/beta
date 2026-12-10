import SwiftUI

struct SessionView: View {
    let remote: RemoteModel
    let onShowComputers: () -> Void
    @State private var draft = ""

    private var timeline: Timeline { remote.timeline }

    var body: some View {
        GeometryReader { geometry in
            VStack(spacing: 0) {
                TopBar(title: title, phase: remote.phase, onBack: remote.leave, onShowComputers: onShowComputers)
                ConnectionBanner(phase: remote.phase, onRetry: remote.activate)
                if timeline.items.isEmpty && !timeline.busy {
                    EmptySessionView(name: remote.computer.name, workspace: workspace)
                } else {
                    TimelineView(timeline: timeline)
                        .environment(\.stopAgent) { remote.stopAgent($0) }
                }
                bottomBar(maxCardHeight: geometry.size.height * 0.45)
            }
        }
        .background(Theme.background)
        .sensoryFeedback(trigger: timeline.prompts.count) { old, new in
            new > old ? .warning : nil
        }
    }

    private var title: String {
        let candidates = [timeline.info.title, remote.state.openSummary?.title ?? "", SessionTitle.folderName(workspace), remote.computer.name]
        return candidates.first { !$0.isEmpty } ?? ""
    }

    private var workspace: String {
        timeline.info.workspace.isEmpty ? remote.state.openSummary?.workspace ?? "" : timeline.info.workspace
    }

    private var model: String {
        timeline.info.model.isEmpty ? remote.state.openSummary?.model ?? "" : timeline.info.model
    }

    private func bottomBar(maxCardHeight: CGFloat) -> some View {
        VStack(spacing: 8) {
            if let notice = remote.state.notice {
                NoticeView(notice: notice, onDismiss: remote.dismissNotice)
            }
            if let prompt = timeline.prompts.first {
                promptCard(prompt, maxBodyHeight: maxCardHeight)
                    .transition(.move(edge: .bottom).combined(with: .opacity))
            } else if !timeline.tasks.isEmpty {
                TasksCard(tasks: timeline.tasks)
            }
            Composer(
                text: $draft,
                busy: timeline.busy,
                model: model,
                context: timeline.info.context,
                onSend: send,
                onInterrupt: remote.interrupt
            )
        }
        .padding(.horizontal, 10)
        .padding(.top, 6)
        .padding(.bottom, 8)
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
        }
    }

    private func send() {
        if remote.send(draft) {
            draft = ""
        }
    }
}
