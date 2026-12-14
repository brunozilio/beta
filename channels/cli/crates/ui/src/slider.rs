use crate::keys::Key;
use crate::theme::{self, Theme};
use words::tr;

const TRACK: usize = 46;
const MARGIN: usize = 6;
const INDENT: &str = "  ";
const RAINBOW: [fn(&Theme, &str) -> String; 5] = [
    Theme::red,
    Theme::accent,
    Theme::green,
    Theme::cyan,
    Theme::blue_bright,
];

pub struct Slider {
    pub title: String,
    pub levels: Vec<String>,
    pub selected: usize,
}

impl Slider {
    pub fn new(title: &str, levels: &[&str], selected: usize) -> Slider {
        Slider {
            title: title.to_string(),
            levels: levels.iter().map(|level| level.to_string()).collect(),
            selected: selected.min(levels.len().saturating_sub(1)),
        }
    }

    pub fn answer(&mut self, key: &Key) -> Option<Option<usize>> {
        let last = self.levels.len().saturating_sub(1);
        match key {
            Key::Left | Key::BackTab => self.selected = self.selected.saturating_sub(1),
            Key::Right | Key::Tab => self.selected = (self.selected + 1).min(last),
            Key::Home => self.selected = 0,
            Key::End => self.selected = last,
            Key::Enter => return Some(Some(self.selected)),
            Key::Escape | Key::Interrupt | Key::Eof => return Some(None),
            _ => {}
        }
        None
    }

    fn starts(&self, width: usize) -> Vec<usize> {
        let count = self.levels.len();
        let span = width.saturating_sub(1);
        self.levels
            .iter()
            .enumerate()
            .map(|(at, level)| {
                let center = match count {
                    0 | 1 => span / 2,
                    _ => at * span / (count - 1),
                };
                let size = level.chars().count();
                center
                    .saturating_sub(size / 2)
                    .min(width.saturating_sub(size))
            })
            .collect()
    }

    fn paint(&self, theme: &Theme, at: usize, level: &str) -> String {
        if at != self.selected {
            return theme.dim(level);
        }
        let last = self.levels.len().saturating_sub(1);
        if at == last && last > 0 {
            let colored = level
                .chars()
                .enumerate()
                .map(|(index, letter)| RAINBOW[index % RAINBOW.len()](theme, &letter.to_string()));
            return theme.bold(&colored.collect::<String>());
        }
        let hue = RAINBOW[(at + 2) % RAINBOW.len()];
        theme.bold(&hue(theme, level))
    }

    fn labels(&self, theme: &Theme, starts: &[usize]) -> String {
        let mut line = String::new();
        let mut column = 0;
        for (at, (level, start)) in self.levels.iter().zip(starts).enumerate() {
            line.push_str(&" ".repeat(start.saturating_sub(column)));
            line.push_str(&self.paint(theme, at, level));
            column = start.max(&column) + level.chars().count();
        }
        line
    }

    fn track(&self, starts: &[usize], width: usize) -> String {
        let size = self
            .levels
            .get(self.selected)
            .map_or(0, |level| level.chars().count());
        let start = starts.get(self.selected).copied().unwrap_or(0);
        let mark = (start + size / 2).min(width.saturating_sub(1));
        (0..width)
            .map(|column| if column == mark { '▲' } else { '─' })
            .collect()
    }

    pub fn lines(&self, theme: &Theme, columns: usize) -> Vec<String> {
        let labels: usize = self
            .levels
            .iter()
            .map(|level| level.chars().count() + 2)
            .sum();
        let (left, right) = (tr!("Faster"), tr!("Smarter"));
        let ends_width = theme::width(left) + theme::width(right);
        let floor = labels.max(ends_width + 1);
        let width = TRACK.min(columns.saturating_sub(MARGIN)).max(floor);
        let starts = self.starts(width);
        let ends = " ".repeat(width.saturating_sub(ends_width));
        vec![
            theme.bold(&self.title),
            String::new(),
            format!("{INDENT}{left}{ends}{right}"),
            format!("{INDENT}{}", self.track(&starts, width)),
            format!("{INDENT}{}", self.labels(theme, &starts)),
            String::new(),
            theme.dim(&format!(
                "{INDENT}{}",
                tr!("←→ to choose · enter to confirm · esc to cancel")
            )),
        ]
    }
}

#[cfg(test)]
mod tests;
