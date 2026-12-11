use super::{CARET, Dialog, shortcuts};
use crate::theme::{self, POINTER, Theme, Tone};
use sys::tr;

pub(super) const DIALOG_ROWS: usize = 10;
const PREVIEW_ROWS: usize = 8;
const PANEL_CHROME: usize = 3;

#[derive(Clone, Copy)]
pub(super) enum Typing {
    Search,
    Fill,
    Suggested,
    Field,
    Type,
    Multi,
    Pick,
}

pub(super) fn body_rows(line: &str, room: usize) -> Vec<String> {
    match line.contains('\x1b') {
        true => theme::hang(line, room),
        false => theme::wrap(line, room),
    }
}

impl Dialog {
    pub fn cursor(&self) -> Option<(usize, usize)> {
        self.spot.get()
    }

    fn pin(&self, inner: &mut [String]) {
        for (row, line) in inner.iter_mut().enumerate() {
            let Some(at) = line.find(CARET) else {
                continue;
            };
            let column = theme::width(&line[..at]);
            line.remove(at);
            self.spot.set(Some((row + 1, column + 2)));
            return;
        }
    }

    pub fn lines(&self, theme: &Theme, columns: usize) -> Vec<String> {
        self.spot.set(None);
        if let Some(slider) = &self.slider {
            return slider.lines(theme, columns);
        }
        if let Some(since) = self.since {
            return self.loading_lines(theme, columns, since);
        }
        if self.panel {
            return self.panel_lines(theme, columns, usize::MAX);
        }
        if self.plan {
            return self.review_lines(theme, columns, usize::MAX);
        }
        let (mut inner, footer) = match &self.form {
            Some(form) => {
                let room = columns.saturating_sub(5).max(1);
                let mut inner = form.heading(theme, room);
                inner.extend(form.current().inner(theme, columns));
                (inner, form.footer())
            }
            None => (self.inner(theme, columns), self.footer()),
        };
        self.pin(&mut inner);
        let mut lines = theme::frame(theme, &inner, columns.saturating_sub(1), Tone::Accent);
        let footer = theme::clip(footer, columns.saturating_sub(4));
        lines.push(theme.dim(&format!("  {footer}")));
        lines
    }

    pub fn sized(&self, theme: &Theme, columns: usize, rows: usize) -> Vec<String> {
        match (self.panel, self.plan) {
            (true, _) => self.panel_lines(theme, columns, rows),
            (_, true) => self.review_lines(theme, columns, rows),
            _ => self.lines(theme, columns),
        }
    }

    fn inner(&self, theme: &Theme, columns: usize) -> Vec<String> {
        let room = columns.saturating_sub(5).max(1);
        let mut inner: Vec<String> = theme::wrap(&self.title, room)
            .iter()
            .map(|row| theme.bold(row))
            .collect();
        inner.extend(self.body.iter().flat_map(|line| body_rows(line, room)));
        if let Some(query) = &self.search {
            inner.push(format!("{} {query}{CARET}", theme.dim(tr!("Search:"))));
        }
        inner.push(String::new());
        inner.extend(self.rows(theme, columns));
        inner.extend(self.fill_rows(theme, columns));
        inner.extend(self.preview(theme, columns));
        inner
    }

    pub(super) fn typing(&self) -> Typing {
        if self.search.is_some() {
            Typing::Search
        } else if self.filling.is_some() {
            Typing::Fill
        } else if self.field() && !self.fills.is_empty() {
            Typing::Suggested
        } else if self.field() {
            Typing::Field
        } else if self.on_other() {
            Typing::Type
        } else if self.marked.is_some() {
            Typing::Multi
        } else {
            Typing::Pick
        }
    }

    pub(super) fn footer(&self) -> &'static str {
        match self.typing() {
            Typing::Search => tr!("type to search · enter · ↑↓ · esc to cancel"),
            Typing::Fill => tr!("enter to fill · ↑↓ · esc to cancel"),
            Typing::Suggested => {
                tr!("type your answer · ↓ for suggestions · enter to submit · esc to cancel")
            }
            Typing::Field => {
                tr!("type your answer · ←→ to move · enter to submit · esc to cancel")
            }
            Typing::Type => tr!("type your answer · enter to submit · ↑↓ · esc to cancel"),
            Typing::Multi => tr!("space or 1-9 to toggle · enter to submit · ↑↓ · esc to cancel"),
            Typing::Pick => tr!("enter to select · ↑↓ · 1-9 or letter · esc to cancel"),
        }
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
            tr!(
                "{}–{} of {} · ↑↓ to scroll · esc to close",
                top + 1,
                last,
                self.body.len()
            )
        } else {
            tr!("esc to close").to_string()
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
            theme.dim(&format!("({})", tr!("←→ or tab to switch")))
        )]
    }

    pub(super) fn rows(&self, theme: &Theme, columns: usize) -> Vec<String> {
        let visible = self.visible();
        if visible.is_empty() {
            return vec![theme.dim(&format!("  {}", tr!("No matches")))];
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
        let selected = row == self.selected && self.filling.is_none();
        let key = key.filter(|_| !self.field() && !(selected && self.on_other()));
        let key = key.map_or(String::new(), |key| format!(" ({key})"));
        let room = columns.saturating_sub(9);
        let label = match self.field() {
            true => self.label(index, selected, room),
            false => {
                let number = format!("{}. {}", row + 1, self.mark(index));
                let room = room.saturating_sub(number.chars().count());
                format!("{number}{}", self.label(index, selected, room))
            }
        };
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

    fn label(&self, index: usize, selected: bool, room: usize) -> String {
        let prefix = format!("{}: ", self.other_name());
        match self.typed.as_deref() {
            Some(typed) if self.field() && self.filling.is_some() => typed.to_string(),
            Some("") if index + 1 == self.choices.len() && !selected => {
                tr!("{} (type your answer)", self.other_name())
            }
            Some(typed) if self.secret => self.shown(&"•".repeat(typed.chars().count()), room),
            Some(typed) if self.field() => self.shown(typed, room),
            Some(typed) if index + 1 == self.choices.len() && selected => {
                let room = room.saturating_sub(prefix.chars().count());
                format!("{prefix}{}", self.shown(typed, room))
            }
            Some(typed) if index + 1 == self.choices.len() => format!("{prefix}{typed}"),
            _ => self.choices[index].clone(),
        }
    }

    fn shown(&self, typed: &str, room: usize) -> String {
        let chars: Vec<char> = typed.chars().collect();
        let caret = self.caret.min(chars.len());
        let visible = room.saturating_sub(1).max(1);
        let mut start = self.view.get().min(chars.len().saturating_sub(visible));
        start = start.min(caret).max(caret.saturating_sub(visible));
        self.view.set(start);
        let end = chars.len().min(start + visible);
        let before: String = chars[start..caret].iter().collect();
        let after: String = chars[caret..end].iter().collect();
        format!("{before}{CARET}{after}")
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
