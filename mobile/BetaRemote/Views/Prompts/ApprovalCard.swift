import SwiftUI

struct ApprovalCard: View {
    let approval: Approval
    let queued: Int
    let maxBodyHeight: CGFloat
    let onAnswer: (ApprovalAnswer) -> Void

    var body: some View {
        PromptCard {
            HStack(alignment: .firstTextBaseline) {
                Text(ToolSummary.approvalTitle(tool: approval.tool, args: approval.args, preview: approval.preview))
                    .font(.headline)
                    .foregroundStyle(Color.white)
                    .lineLimit(2)
                Spacer(minLength: 8)
                if queued > 0 {
                    Text("+\(queued) more")
                        .font(.caption)
                        .foregroundStyle(Theme.dim)
                }
            }
            if approval.preview == nil, case let detail = ToolSummary.detail(tool: approval.tool, args: approval.args), !detail.isEmpty {
                Text(detail)
                    .font(Theme.small)
                    .foregroundStyle(Theme.dim)
                    .lineLimit(2)
            }
            ScrollingBody(maxHeight: maxBodyHeight) {
                IOBox {
                    if let preview = approval.preview {
                        DiffView(diff: preview)
                            .padding(6)
                    } else {
                        IORow(label: "IN") {
                            MonoText(text: ToolSummary.input(tool: approval.tool, args: approval.args))
                        }
                    }
                }
            }
            VStack(spacing: 8) {
                PromptButton(title: "Yes", style: .primary) { onAnswer(.yes) }
                PromptButton(title: "Always allow \(ToolSummary.displayName(approval.tool)) in this session", style: .secondary) { onAnswer(.always) }
                PromptButton(title: "No", style: .destructive) { onAnswer(.no) }
            }
        }
    }
}
