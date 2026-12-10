import SwiftUI

enum InlineMarkdown {
    static func render(_ text: String, size: CGFloat = Theme.bodySize) -> AttributedString {
        let options = AttributedString.MarkdownParsingOptions(interpretedSyntax: .inlineOnlyPreservingWhitespace, failurePolicy: .returnPartiallyParsedIfPossible)
        var attributed = (try? AttributedString(markdown: text, options: options)) ?? AttributedString(text)
        var codeRanges: [Range<AttributedString.Index>] = []
        var linkRanges: [Range<AttributedString.Index>] = []
        for run in attributed.runs {
            if run.inlinePresentationIntent?.contains(.code) == true {
                codeRanges.append(run.range)
            }
            if run.link != nil {
                linkRanges.append(run.range)
            }
        }
        for range in codeRanges {
            attributed[range].font = .system(size: size * 0.9, design: .monospaced)
            attributed[range].backgroundColor = Theme.inlineCode
            attributed[range].foregroundColor = Theme.inlineCodeText
        }
        for range in linkRanges {
            attributed[range].foregroundColor = Theme.link
        }
        return attributed
    }
}
