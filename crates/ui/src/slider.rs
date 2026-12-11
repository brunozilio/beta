use crate::keys::Key;
use crate::theme::{self, Theme};
use sys::tr;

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
mod tests {
    use super::*;
    use crate::theme::Level;

    const LEVELS: [&str; 5] = ["low", "medium", "high", "xhigh", "max"];

    fn plain() -> Theme {
        Theme::new(Level::Plain)
    }

    fn marker(lines: &[String]) -> (usize, String) {
        let track = &lines[3];
        let at = track.chars().position(|letter| letter == '▲').unwrap();
        let label: String = lines[4]
            .chars()
            .skip(at)
            .take_while(|c| *c != ' ')
            .collect();
        (at, label)
    }

    #[test]
    fn the_marker_sits_under_the_chosen_level() {
        let slider = Slider::new("Effort", &LEVELS, 1);
        let lines = slider.lines(&plain(), 80);
        assert_eq!(lines[0], "Effort");
        assert!(lines[2].starts_with("  Faster") && lines[2].ends_with("Smarter"));
        assert!(lines[4].contains("low") && lines[4].trim_end().ends_with("max"));
        let (_, label) = marker(&lines);
        assert!("medium".contains(&label) && !label.is_empty(), "{label}");
    }

    #[test]
    fn arrows_move_within_the_ends_and_enter_confirms() {
        let mut slider = Slider::new("Effort", &LEVELS, 0);
        assert_eq!(slider.answer(&Key::Left), None);
        assert_eq!(slider.selected, 0);
        slider.answer(&Key::Right);
        slider.answer(&Key::Tab);
        assert_eq!(slider.selected, 2);
        slider.answer(&Key::End);
        slider.answer(&Key::Right);
        assert_eq!(slider.selected, 4);
        assert_eq!(slider.answer(&Key::Enter), Some(Some(4)));
        assert_eq!(slider.answer(&Key::Escape), Some(None));
    }

    #[test]
    fn the_marker_moves_right_as_the_level_rises() {
        let at = |selected| marker(&Slider::new("Effort", &LEVELS, selected).lines(&plain(), 80)).0;
        assert!((0..4).all(|level| at(level) < at(level + 1)));
    }

    #[test]
    fn a_narrow_screen_still_fits_every_level() {
        let lines = Slider::new("Effort", &LEVELS, 4).lines(&plain(), 30);
        assert!(
            LEVELS.iter().all(|level| lines[4].contains(level)),
            "{}",
            lines[4]
        );
    }
}
