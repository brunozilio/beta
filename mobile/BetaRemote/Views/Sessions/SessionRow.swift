import SwiftUI

struct SessionRow: View {
    let session: SessionSummary

    var body: some View {
        HStack(spacing: 10) {
            VStack(alignment: .leading, spacing: 5) {
                HStack(spacing: 8) {
                    Text(SessionTitle.of(session))
                        .font(Theme.body.weight(.semibold))
                        .foregroundStyle(Color.white)
                        .lineLimit(1)
                    if session.busy {
                        WorkingDots(size: 5)
                    }
                }
                Text(session.workspace)
                    .font(Theme.small)
                    .foregroundStyle(Theme.dim)
                    .lineLimit(1)
                    .truncationMode(.middle)
                HStack(spacing: 8) {
                    Pill(text: session.origin)
                    if !session.model.isEmpty {
                        Text(ModelName.display(session.model))
                            .font(.caption)
                            .foregroundStyle(Theme.dim)
                    }
                }
            }
            Spacer(minLength: 0)
            Image(systemName: "chevron.right")
                .font(.caption.weight(.semibold))
                .foregroundStyle(Theme.cardBorder)
        }
        .contentShape(Rectangle())
    }
}
