use toolbox::figures::percent;

use crate::theme::{Theme, format_tokens};
use words::tr;

const COLUMNS: usize = 10;
const ROWS: usize = 10;
const CELLS: usize = COLUMNS * ROWS;
const USED: &str = "⛁";
const FREE: &str = "⛶";
const BUFFER: &str = "⛝";

pub type Paint = fn(&Theme, &str) -> String;

pub struct Slice<'a> {
    pub label: &'a str,
    pub tokens: u64,
    pub paint: Paint,
}

pub struct Gauge<'a> {
    pub model: &'a str,
    pub slices: &'a [Slice<'a>],
    pub buffer: u64,
    pub window: u64,
}

impl Gauge<'_> {
    fn used(&self) -> u64 {
        self.slices.iter().map(|slice| slice.tokens).sum()
    }

    fn free(&self) -> u64 {
        self.window.saturating_sub(self.used() + self.buffer)
    }
}

fn cells_for(tokens: u64, window: u64) -> usize {
    if tokens == 0 || window == 0 {
        return 0;
    }
    let share = (tokens as f64 * CELLS as f64 / window as f64).round() as usize;
    share.clamp(1, CELLS)
}

fn cells(theme: &Theme, gauge: &Gauge) -> Vec<String> {
    let mut out: Vec<String> = Vec::with_capacity(CELLS);
    for slice in gauge.slices {
        let count = cells_for(slice.tokens, gauge.window);
        out.extend((0..count).map(|_| (slice.paint)(theme, USED)));
    }
    let buffer = cells_for(gauge.buffer, gauge.window);
    out.truncate(CELLS.saturating_sub(buffer));
    let free = CELLS.saturating_sub(out.len() + buffer);
    out.extend((0..free).map(|_| theme.dim(FREE)));
    out.extend((0..buffer).map(|_| theme.dim(BUFFER)));
    out.truncate(CELLS);
    out
}

fn legend(theme: &Theme, gauge: &Gauge) -> Vec<String> {
    let window = gauge.window;
    let used = gauge.used();
    let row = |mark: String, label: &str, tokens: u64| {
        format!(
            "{mark} {label}: {}",
            theme.dim(&format!(
                "{} ({})",
                format_tokens(tokens),
                percent(tokens, window)
            ))
        )
    };
    let mut lines = vec![
        theme.bold(gauge.model),
        theme.dim(&tr!(
            "{}/{} tokens ({})",
            format_tokens(used),
            format_tokens(window),
            percent(used, window)
        )),
        String::new(),
        theme.dim(tr!("Estimated tokens by category")),
    ];
    let filled = gauge.slices.iter().filter(|slice| slice.tokens > 0);
    lines.extend(filled.map(|slice| row((slice.paint)(theme, USED), slice.label, slice.tokens)));
    lines.push(row(theme.dim(FREE), tr!("Free space"), gauge.free()));
    if gauge.buffer > 0 {
        lines.push(row(
            theme.dim(BUFFER),
            tr!("Autocompact buffer"),
            gauge.buffer,
        ));
    }
    lines
}

pub fn render(theme: &Theme, gauge: &Gauge) -> Vec<String> {
    let cells = cells(theme, gauge);
    let legend = legend(theme, gauge);
    let rows = ROWS.max(legend.len());
    let blank = " ".repeat(COLUMNS * 2 - 1);
    let mut lines = vec![theme.bold(tr!("Context usage"))];
    for at in 0..rows {
        let grid = cells
            .chunks(COLUMNS)
            .nth(at)
            .map_or_else(|| blank.clone(), |row| row.join(" "));
        let side = legend.get(at).map_or("", String::as_str);
        lines.push(format!("{grid}   {side}").trim_end().to_string());
    }
    lines
}

#[cfg(test)]
mod tests;
