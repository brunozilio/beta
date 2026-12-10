import CoreText
import UIKit

@MainActor
struct GridPainter {
    let font: TerminalFont
    let origin: CGPoint

    func cellRect(row: Int, column: Int, columns: Int = 1) -> CGRect {
        CGRect(
            x: origin.x + CGFloat(column) * font.cellWidth,
            y: origin.y + CGFloat(row) * font.lineHeight,
            width: CGFloat(columns) * font.cellWidth,
            height: font.lineHeight
        )
    }

    func paint(_ grid: TerminalGrid, rows: Range<Int>, in context: CGContext) {
        for row in rows where row >= 0 && row < grid.rows {
            paintBackgrounds(grid, row: row, in: context)
            paintGlyphs(grid, row: row, in: context)
            paintLinks(grid, row: row, in: context)
        }
    }

    func paint(_ cell: Cell, at position: CellPosition, colors: (foreground: RGB, background: RGB), in context: CGContext) {
        let rect = cellRect(row: position.row, column: position.column)
        context.setFillColor(colors.background.cgColor)
        context.fill(rect)
        guard cell.scalar != " " else { return }
        draw([(cell.scalar, position.column)], style: cell.style, color: colors.foreground, row: position.row, in: context)
    }

    private func paintBackgrounds(_ grid: TerminalGrid, row: Int, in context: CGContext) {
        var column = 0
        while column < grid.columns {
            let background = TerminalPalette.colors(of: grid[row, column].style).background
            var end = column + 1
            while end < grid.columns, TerminalPalette.colors(of: grid[row, end].style).background == background {
                end += 1
            }
            if background != TerminalPalette.background {
                context.setFillColor(background.cgColor)
                context.fill(cellRect(row: row, column: column, columns: end - column).integral)
            }
            column = end
        }
    }

    private func paintGlyphs(_ grid: TerminalGrid, row: Int, in context: CGContext) {
        var column = 0
        while column < grid.columns {
            let style = grid[row, column].style
            var run: [(Unicode.Scalar, Int)] = []
            var end = column
            while end < grid.columns, grid[row, end].style == style {
                let scalar = grid[row, end].scalar
                if scalar != " " {
                    run.append((scalar, end))
                }
                end += 1
            }
            if !run.isEmpty {
                draw(run, style: style, color: TerminalPalette.colors(of: style).foreground, row: row, in: context)
            }
            column = end
        }
    }

    private func draw(_ run: [(Unicode.Scalar, Int)], style: CellStyle, color: RGB, row: Int, in context: CGContext) {
        context.saveGState()
        context.textMatrix = .identity
        context.translateBy(x: origin.x, y: origin.y + CGFloat(row) * font.lineHeight + font.ascent)
        context.scaleBy(x: 1, y: -1)
        context.setFillColor(color.cgColor)
        var batchFont: CTFont?
        var glyphs: [CGGlyph] = []
        var points: [CGPoint] = []
        func flush() {
            if let batchFont, !glyphs.isEmpty {
                CTFontDrawGlyphs(batchFont, glyphs, points, glyphs.count, context)
            }
            glyphs.removeAll(keepingCapacity: true)
            points.removeAll(keepingCapacity: true)
        }
        for (scalar, column) in run {
            let placed = font.glyph(scalar, bold: style.bold, italic: style.italic)
            guard placed.glyph != 0 else { continue }
            if batchFont.map({ !CFEqual($0, placed.font) }) ?? true {
                flush()
                batchFont = placed.font
            }
            glyphs.append(placed.glyph)
            points.append(CGPoint(x: CGFloat(column) * font.cellWidth + placed.offset, y: 0))
        }
        flush()
        context.restoreGState()
    }

    private func paintLinks(_ grid: TerminalGrid, row: Int, in context: CGContext) {
        let thickness = max(font.size / 14, 0.75)
        for column in 0..<grid.columns where grid[row, column].link != nil {
            let cell = grid[row, column]
            let rect = cellRect(row: row, column: column)
            context.setFillColor(TerminalPalette.colors(of: cell.style).foreground.cgColor)
            context.fill(CGRect(x: rect.minX, y: rect.minY + font.ascent + thickness * 1.5, width: rect.width, height: thickness))
        }
    }
}

extension RGB {
    var cgColor: CGColor {
        CGColor(srgbRed: CGFloat(red) / 255, green: CGFloat(green) / 255, blue: CGFloat(blue) / 255, alpha: 1)
    }

    var uiColor: UIColor {
        UIColor(cgColor: cgColor)
    }
}
