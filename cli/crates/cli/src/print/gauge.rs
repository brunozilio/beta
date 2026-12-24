use commands::Meter;
use toolbox::figures::{format_tokens, percent};
use words::tr;

const COLUMNS: usize = 10;
const ROWS: usize = 10;
const CELLS: usize = COLUMNS * ROWS;
const USED: &str = "⛁";
const FREE: &str = "⛶";
const BUFFER: &str = "⛝";

fn used(meter: &Meter) -> u64 {
    meter.slices.iter().map(|(_, tokens)| tokens).sum()
}

fn cells_for(tokens: u64, window: u64) -> usize {
    if tokens == 0 || window == 0 {
        return 0;
    }
    let share = (tokens as f64 * CELLS as f64 / window as f64).round() as usize;
    share.clamp(1, CELLS)
}

fn cells(meter: &Meter) -> Vec<&'static str> {
    let counts = meter.slices.iter();
    let counts = counts.map(|(_, tokens)| cells_for(*tokens, meter.window));
    let buffer = cells_for(meter.buffer, meter.window);
    let used = counts.sum::<usize>().min(CELLS - buffer);
    let mut out = vec![USED; used];
    out.resize(CELLS - buffer, FREE);
    out.resize(CELLS, BUFFER);
    out
}

fn row(mark: &str, label: &str, (tokens, window): (u64, u64)) -> String {
    let share = percent(tokens, window);
    format!("{mark} {label}: {} ({share})", format_tokens(tokens))
}

fn legend(meter: &Meter) -> Vec<String> {
    let (window, used) = (meter.window, used(meter));
    let mut lines = vec![
        meter.title.clone(),
        tr!(
            "{}/{} tokens ({})",
            format_tokens(used),
            format_tokens(window),
            percent(used, window)
        ),
        String::new(),
        tr!("Estimated tokens by category").to_string(),
    ];
    let filled = meter.slices.iter().filter(|(_, tokens)| *tokens > 0);
    lines.extend(filled.map(|(label, tokens)| row(USED, label, (*tokens, window))));
    let free = window.saturating_sub(used + meter.buffer);
    lines.push(row(FREE, tr!("Free space"), (free, window)));
    if meter.buffer > 0 {
        let label = tr!("Autocompact buffer");
        lines.push(row(BUFFER, label, (meter.buffer, window)));
    }
    lines
}

pub fn drawn(meter: &Meter) -> Vec<String> {
    let (cells, legend) = (cells(meter), legend(meter));
    let blank = " ".repeat(COLUMNS * 2 - 1);
    let mut lines = vec![tr!("Context usage").to_string()];
    for at in 0..ROWS.max(legend.len()) {
        let grid = cells.chunks(COLUMNS).nth(at);
        let grid = grid.map_or_else(|| blank.clone(), |row| row.join(" "));
        let side = legend.get(at).map_or("", String::as_str);
        lines.push(format!("{grid}   {side}").trim_end().to_string());
    }
    lines
}

#[cfg(test)]
mod tests;
