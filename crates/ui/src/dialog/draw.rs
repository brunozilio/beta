use super::{Dialog, OTHER, shortcuts};
use crate::theme::{self, POINTER, Theme, Tone};

pub(super) const DIALOG_ROWS: usize = 10;
const PREVIEW_ROWS: usize = 8;
const PICK_FOOTER: &str = "enter to select · ↑↓ · 1-9 or letter · esc to cancel";
const SEARCH_FOOTER: &str = "type to search · enter · ↑↓ · esc to cancel";
const MULTI_FOOTER: &str = "space or 1-9 to toggle · enter to submit · ↑↓ · esc to cancel";
const TYPE_FOOTER: &str = "type your answer · enter to submit · ↑↓ · esc to cancel";
const FIELD_FOOTER: &str = "type your answer · ←→ to move · enter to submit · esc to cancel";
const PANEL_FOOTER: &str = "esc to close";
const TABS_FOOTER: &str = "←→ or tab to switch";
const PANEL_CHROME: usize = 3;

impl Dialog {
    pub fn lines(&self, theme: &Theme, columns: usize) -> Vec<String> {
        if let Some(slider) = &self.slider {
            return slider.lines(theme, columns);
        }
        let room = columns.saturating_sub(5).max(1);
        let mut inner: Vec<String> = theme::wrap(&self.title, room)
            .iter()
            .map(|row| theme.bold(row))
            .collect();
        if self.panel {
            return self.panel_lines(theme, columns, usize::MAX);
        }
        inner.extend(self.body.iter().cloned());
        if let Some(query) = &self.search {
            inner.push(format!("{} {query}▏", theme.dim("Search:")));
        }
        inner.push(String::new());
        inner.extend(self.rows(theme, columns));
        inner.extend(self.preview(theme, columns));
        let mut lines = theme::frame(theme, &inner, columns.saturating_sub(1), Tone::Accent);
        let footer = if self.search.is_some() {
            SEARCH_FOOTER
        } else if self.field() {
            FIELD_FOOTER
        } else if self.on_other() {
            TYPE_FOOTER
        } else if self.marked.is_some() {
            MULTI_FOOTER
        } else {
            PICK_FOOTER
        };
        let footer = theme::clip(footer, columns.saturating_sub(4));
        lines.push(theme.dim(&format!("  {footer}")));
        lines
    }

    pub fn panel_lines(&self, theme: &Theme, columns: usize, rows: usize) -> Vec<String> {
        let room = columns.saturating_sub(5).max(1);
        let mut inner = self.heading(theme, room);
        inner.push(String::new());
        let height = rows.saturating_sub(inner.len() + PANEL_CHROME).max(1);
        let top = self.scroll.min(self.body.len().saturating_sub(height));
        inner.extend(self.body.iter().skip(top).take(height).cloned());
        let mut lines = theme::frame(theme, &inner, columns.saturating_sub(1), Tone::Accent);
        let footer = if self.body.len() > height {
            let last = (top + height).min(self.body.len());
            format!(
                "{}–{last} of {} · ↑↓ to scroll · {PANEL_FOOTER}",
                top + 1,
                self.body.len()
            )
        } else {
            PANEL_FOOTER.to_string()
        };
        let footer = theme::clip(&footer, columns.saturating_sub(4));
        lines.push(theme.dim(&format!("  {footer}")));
        lines
    }

    fn heading(&self, theme: &Theme, room: usize) -> Vec<String> {
        if self.tabs.len() < 2 {
            return theme::wrap(&self.title, room)
                .iter()
                .map(|row| theme.bold(row))
                .collect();
        }
        let names: Vec<String> = self
            .tabs
            .iter()
            .enumerate()
            .map(|(at, (name, _))| match at == self.tab {
                true => theme.inverse(&theme.bold(&format!(" {name} "))),
                false => format!(" {name} "),
            })
            .collect();
        vec![format!(
            "{}  {}",
            names.join(" "),
            theme.dim(&format!("({TABS_FOOTER})"))
        )]
    }

    fn rows(&self, theme: &Theme, columns: usize) -> Vec<String> {
        let visible = self.visible();
        if visible.is_empty() {
            return vec![theme.dim("  No matches")];
        }
        let keys = if self.search.is_some() {
            vec![None; self.choices.len()]
        } else {
            shortcuts(&self.choices)
        };
        theme::window_around(visible.len(), self.selected, DIALOG_ROWS)
            .flat_map(|row| self.row(theme, columns, row, visible[row], keys[visible[row]]))
            .collect()
    }

    fn row(
        &self,
        theme: &Theme,
        columns: usize,
        row: usize,
        index: usize,
        key: Option<char>,
    ) -> Vec<String> {
        let selected = row == self.selected;
        let key = key.filter(|_| !(selected && self.on_other()));
        let key = key.map_or(String::new(), |key| format!(" ({key})"));
        let label = match self.field() {
            true => self.label(index, selected),
            false => format!(
                "{}. {}{}",
                row + 1,
                self.mark(index),
                self.label(index, selected)
            ),
        };
        let room = columns.saturating_sub(9);
        let text = theme::fit(&label, room.saturating_sub(key.len()));
        let line = if selected {
            let key = theme.dim(&key);
            format!("{}{key}", theme.accent(&format!("{POINTER} {text}")))
        } else {
            format!("  {text}{}", theme.dim(&key))
        };
        let hint = self.hints.get(index).filter(|hint| !hint.is_empty());
        let mut lines = vec![line];
        lines.extend(hint.map(|hint| {
            let hint = theme::fit(hint, columns.saturating_sub(12));
            theme.dim(&format!("     {hint}"))
        }));
        lines
    }

    fn mark(&self, index: usize) -> &'static str {
        match self.marked.as_ref().and_then(|marked| marked.get(index)) {
            Some(true) => "[x] ",
            Some(false) => "[ ] ",
            None => "",
        }
    }

    fn label(&self, index: usize, selected: bool) -> String {
        match self.typed.as_deref() {
            Some("") if index + 1 == self.choices.len() && !selected => {
                format!("{OTHER} (type your answer)")
            }
            Some(typed) if self.secret => {
                let hidden = "•".repeat(typed.chars().count());
                let at = "•".len() * self.caret.min(self.length());
                format!("{}▏{}", &hidden[..at], &hidden[at..])
            }
            Some(typed) if self.field() => self.shown(typed),
            Some(typed) if index + 1 == self.choices.len() && selected => {
                format!("{OTHER}: {}", self.shown(typed))
            }
            Some(typed) if index + 1 == self.choices.len() => format!("{OTHER}: {typed}"),
            _ => self.choices[index].clone(),
        }
    }

    fn shown(&self, typed: &str) -> String {
        let at = self.at(self.caret);
        format!("{}▏{}", &typed[..at], &typed[at..])
    }

    fn preview(&self, theme: &Theme, columns: usize) -> Vec<String> {
        let visible = self.visible();
        let Some(lines) = visible
            .get(self.selected)
            .and_then(|&index| self.previews.get(index))
            .filter(|lines| !lines.is_empty())
        else {
            return Vec::new();
        };
        let rule = "─".repeat(columns.saturating_sub(8));
        let mut out = vec![String::new(), theme.dim(&rule)];
        out.extend(
            lines
                .iter()
                .take(PREVIEW_ROWS)
                .map(|line| theme.dim(&theme::fit(line, columns.saturating_sub(9)))),
        );
        out
    }
}
