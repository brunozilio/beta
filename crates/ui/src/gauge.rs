use crate::theme::{Theme, format_tokens};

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

pub fn percent(part: u64, whole: u64) -> String {
    if whole == 0 {
        return "0%".to_string();
    }
    let share = part as f64 * 100.0 / whole as f64;
    match share {
        0.0 => "0%".to_string(),
        tiny if tiny < 0.1 => "<0.1%".to_string(),
        small if small < 1.0 => format!("{small:.1}%"),
        large => format!("{}%", large.round()),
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
        theme.dim(&format!(
            "{}/{} tokens ({})",
            format_tokens(used),
            format_tokens(window),
            percent(used, window)
        )),
        String::new(),
        theme.dim("Estimated tokens by category"),
    ];
    let filled = gauge.slices.iter().filter(|slice| slice.tokens > 0);
    lines.extend(filled.map(|slice| row((slice.paint)(theme, USED), slice.label, slice.tokens)));
    lines.push(row(theme.dim(FREE), "Free space", gauge.free()));
    if gauge.buffer > 0 {
        lines.push(row(theme.dim(BUFFER), "Autocompact buffer", gauge.buffer));
    }
    lines
}

pub fn render(theme: &Theme, gauge: &Gauge) -> Vec<String> {
    let cells = cells(theme, gauge);
    let legend = legend(theme, gauge);
    let rows = ROWS.max(legend.len());
    let blank = " ".repeat(COLUMNS * 2 - 1);
    let mut lines = vec![theme.bold("Context usage")];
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
mod tests {
    use super::*;
    use crate::theme::Level;

    fn plain() -> Theme {
        Theme::new(Level::Plain)
    }

    fn gauge<'a>(slices: &'a [Slice<'a>], buffer: u64) -> Gauge<'a> {
        Gauge {
            model: "mock:demo",
            slices,
            buffer,
            window: 1_000,
        }
    }

    fn slice(label: &str, tokens: u64) -> Slice<'_> {
        Slice {
            label,
            tokens,
            paint: Theme::dim,
        }
    }

    #[test]
    fn percent_keeps_small_shares_readable() {
        assert_eq!(percent(0, 100), "0%");
        assert_eq!(percent(1, 10_000), "<0.1%");
        assert_eq!(percent(4, 1_000), "0.4%");
        assert_eq!(percent(93, 100), "93%");
        assert_eq!(percent(5, 0), "0%");
    }

    #[test]
    fn the_grid_has_one_cell_per_hundredth_with_the_buffer_last() {
        let slices = [slice("System prompt", 100), slice("Messages", 1)];
        let lines = render(&plain(), &gauge(&slices, 30));
        let grid: String = lines[1..=10]
            .iter()
            .map(|line| line.chars().take(19).collect::<String>())
            .collect();
        assert_eq!(grid.matches(USED).count(), 11);
        assert_eq!(grid.matches(BUFFER).count(), 3);
        assert_eq!(grid.matches(FREE).count(), 86);
        assert!(lines[10].ends_with(&format!("{BUFFER} {BUFFER} {BUFFER}")));
    }

    #[test]
    fn the_legend_names_each_category_with_tokens_and_share() {
        let slices = [slice("System prompt", 100), slice("Skills", 0)];
        let text = render(&plain(), &gauge(&slices, 30)).join("\n");
        assert!(text.contains("Context usage"));
        assert!(text.contains("mock:demo"));
        assert!(text.contains("100/1.0k tokens (10%)"));
        assert!(text.contains("System prompt: 100 (10%)"));
        assert!(text.contains("Free space: 870 (87%)"));
        assert!(text.contains("Autocompact buffer: 30 (3%)"));
        assert!(!text.contains("Skills"));
    }

    #[test]
    fn a_full_window_never_overflows_the_grid() {
        let slices = [slice("Messages", 5_000)];
        let lines = render(&plain(), &gauge(&slices, 30));
        let grid: String = lines[1..=10]
            .iter()
            .map(|line| line.chars().take(19).collect::<String>())
            .collect();
        assert_eq!(grid.matches(USED).count(), 97);
        assert_eq!(grid.matches(BUFFER).count(), 3);
    }
}
