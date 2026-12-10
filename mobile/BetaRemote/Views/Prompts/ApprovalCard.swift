import SwiftUI

struct ApprovalCard: View {
    let approval: Approval
    let queued: Int
    let maxBodyHeight: CGFloat
    let onAnswer: (ApprovalAnswer) -> Void

    private var tool: String { ToolSummary.displayName(approval.tool) }

    var body: some View {
        PromptCard {
            HStack(alignment: .firstTextBaseline) {
                Text(ToolSummary.approvalTitle(tool: approval.tool, args: approval.args, preview: approval.preview))
                    .font(.system(size: Theme.bodySize * 1.05, weight: .bold))
                    .foregroundStyle(Theme.foreground)
                    .lineLimit(2)
                Spacer(minLength: 8)
                if queued > 0 {
                    Text("+\(queued) more")
                        .font(Theme.meta)
                        .foregroundStyle(Theme.secondary)
                }
            }
            .padding(.bottom, 4)
            if approval.preview == nil, case let detail = ToolSummary.detail(tool: approval.tool, args: approval.args), !detail.isEmpty {
                Text(detail)
                    .font(Theme.secondaryText)
                    .foregroundStyle(Theme.secondary)
                    .lineLimit(2)
                    .padding(.bottom, 2)
            }
            ScrollingBody(maxHeight: maxBodyHeight) {
                IOBox {
                    if let preview = approval.preview {
                        DiffView(diff: preview)
                            .padding(.vertical, 4)
                    } else {
                        IORow(label: "IN") {
                            SheetMono(text: ToolSummary.input(tool: approval.tool, args: approval.args))
                        }
                    }
                }
            }
            VStack(spacing: 4) {
                PromptOption(number: 1, title: "Yes", focused: true) { onAnswer(.yes) }
                PromptOption(number: 2, title: "Yes, and don’t ask again for \(tool) this session") { onAnswer(.always) }
                PromptOption(number: 3, title: "No") { onAnswer(.no) }
            }
            .padding(.top, 8)
        }
    }
}
