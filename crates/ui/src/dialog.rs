use super::keys::Key;
use super::slider::Slider;
use super::theme::{self, POINTER, Theme, Tone};

const DIALOG_ROWS: usize = 10;
const PREVIEW_ROWS: usize = 8;
const PICK_FOOTER: &str = "enter to select · ↑↓ · 1-9 or letter · esc to cancel";
const SEARCH_FOOTER: &str = "type to search · enter · ↑↓ · esc to cancel";
const MULTI_FOOTER: &str = "space or 1-9 to toggle · enter to submit · ↑↓ · esc to cancel";
const TYPE_FOOTER: &str = "type your answer · enter to submit · ↑↓ · esc to cancel";
const FIELD_FOOTER: &str = "type your answer · ←→ to move · enter to submit · esc to cancel";
const PANEL_FOOTER: &str = "esc to close";
const TABS_FOOTER: &str = "←→ or tab to switch";
const PANEL_CHROME: usize = 3;
const PANEL_PAGE: usize = 10;
const OTHER: &str = "Other";

pub type Answer = Option<Option<usize>>;
pub type Tab = (String, Vec<String>);

pub struct Dialog {
    pub title: String,
    pub body: Vec<String>,
    pub choices: Vec<String>,
    pub previews: Vec<Vec<String>>,
    pub selected: usize,
    pub search: Option<String>,
    pub hints: Vec<String>,
    pub marked: Option<Vec<bool>>,
    pub typed: Option<String>,
    pub panel: bool,
    pub scroll: usize,
    pub secret: bool,
    tabs: Vec<Tab>,
    tab: usize,
    slider: Option<Slider>,
    caret: usize,
}

impl Dialog {
    pub fn new(title: &str, body: &[&str], choices: &[&str]) -> Dialog {
        Dialog {
            title: title.to_string(),
            body: body.iter().map(|line| line.to_string()).collect(),
            choices: choices.iter().map(|choice| choice.to_string()).collect(),
            previews: Vec::new(),
            selected: 0,
            search: None,
            hints: Vec::new(),
            marked: None,
            typed: None,
            panel: false,
            scroll: 0,
            secret: false,
            tabs: Vec::new(),
            tab: 0,
            slider: None,
            caret: 0,
        }
    }

    pub fn panel(tabs: Vec<Tab>) -> Dialog {
        let (title, body) = tabs.first().cloned().unwrap_or_default();
        let mut dialog = Dialog::new(&title, &[], &[]);
        dialog.body = body;
        dialog.panel = true;
        dialog.tabs = tabs;
        dialog
    }

    pub fn slider(slider: Slider) -> Dialog {
        let mut dialog = Dialog::new(&slider.title, &[], &[]);
        dialog.slider = Some(slider);
        dialog
    }

    fn turn_to(&mut self, step: isize) {
        let count = self.tabs.len();
        if count < 2 {
            return;
        }
        self.tab = (self.tab as isize + step).rem_euclid(count as isize) as usize;
        if let Some((title, body)) = self.tabs.get(self.tab) {
            self.title = title.clone();
            self.body = body.clone();
        }
        self.scroll = 0;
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

    pub fn open_ended(mut self, hints: &[&str], multi: bool) -> Dialog {
        self.hints = hints.iter().map(|hint| hint.to_string()).collect();
        if multi {
            self.marked = Some(vec![false; self.choices.len()]);
        }
        self.choices.push(OTHER.to_string());
        self.typed = Some(String::new());
        self
    }

    pub fn secret(title: &str) -> Dialog {
        let mut dialog = Dialog::new(title, &[], &[]).open_ended(&[], false);
        dialog.secret = true;
        dialog
    }

    fn field(&self) -> bool {
        self.typed.is_some() && self.choices.len() == 1
    }

    fn on_other(&self) -> bool {
        self.typed.is_some() && self.selected + 1 == self.choices.len()
    }

    pub fn picked(&self) -> Vec<String> {
        let typed = self
            .typed
            .as_deref()
            .map(str::trim)
            .filter(|text| !text.is_empty())
            .map(str::to_string);
        let Some(marked) = &self.marked else {
            if self.on_other() {
                return typed.into_iter().collect();
            }
            return self
                .choices
                .get(self.selected)
                .cloned()
                .into_iter()
                .collect();
        };
        let mut out: Vec<String> = marked
            .iter()
            .zip(&self.choices)
            .filter(|(on, _)| **on)
            .map(|(_, choice)| choice.clone())
            .collect();
        out.extend(typed);
        out
    }

    fn open_key(&mut self, key: &Key) -> Option<Answer> {
        let typing = self.on_other();
        match key {
            Key::Text(text) | Key::Paste(text) if typing => {
                let (text, at) = (text.replace('\n', " "), self.at(self.caret));
                self.typed.as_mut()?.insert_str(at, &text);
                self.caret += text.chars().count();
                Some(None)
            }
            Key::Backspace if typing && self.caret > 0 => {
                self.caret -= 1;
                let at = self.at(self.caret);
                self.typed.as_mut()?.remove(at);
                Some(None)
            }
            Key::Delete if typing && self.caret < self.length() => {
                let at = self.at(self.caret);
                self.typed.as_mut()?.remove(at);
                Some(None)
            }
            Key::Backspace | Key::Delete if typing => Some(None),
            Key::Left | Key::Right | Key::Home | Key::End if typing => {
                self.caret = match key {
                    Key::Left => self.caret.saturating_sub(1),
                    Key::Right => (self.caret + 1).min(self.length()),
                    Key::Home => 0,
                    _ => self.length(),
                };
                Some(None)
            }
            Key::Text(text) if text == " " && self.marked.is_some() => {
                self.toggle(self.selected);
                Some(None)
            }
            Key::Text(text) => Some(self.shortcut(text).and_then(|index| self.jump(index))),
            Key::Enter => Some((!self.picked().is_empty()).then_some(Some(self.selected))),
            _ => None,
        }
    }

    fn length(&self) -> usize {
        self.typed
            .as_deref()
            .map_or(0, |typed| typed.chars().count())
    }

    fn at(&self, caret: usize) -> usize {
        let typed = self.typed.as_deref().unwrap_or("");
        let found = typed.char_indices().nth(caret);
        found.map_or(typed.len(), |(at, _)| at)
    }

    fn shown(&self, typed: &str) -> String {
        let at = self.at(self.caret);
        format!("{}▏{}", &typed[..at], &typed[at..])
    }

    fn jump(&mut self, index: usize) -> Answer {
        self.selected = index;
        if self.on_other() {
            return None;
        }
        if self.marked.is_some() {
            self.toggle(index);
            return None;
        }
        Some(Some(index))
    }

    fn toggle(&mut self, index: usize) {
        if let Some(on) = self
            .marked
            .as_mut()
            .and_then(|marked| marked.get_mut(index))
        {
            *on = !*on;
        }
    }

    fn shortcut(&self, text: &str) -> Option<usize> {
        let first = text.chars().next()?;
        if let Some(digit) = first.to_digit(10) {
            let digit = digit as usize;
            return (1..=self.choices.len()).contains(&digit).then(|| digit - 1);
        }
        let wanted = first.to_ascii_lowercase();
        shortcuts(&self.choices)
            .iter()
            .position(|key| *key == Some(wanted))
    }

    pub fn searchable(mut self, previews: Vec<Vec<String>>) -> Dialog {
        self.previews = previews;
        self.search = Some(String::new());
        self
    }

    pub fn visible(&self) -> Vec<usize> {
        let Some(query) = self.search.as_deref().filter(|query| !query.is_empty()) else {
            return (0..self.choices.len()).collect();
        };
        let query = query.to_lowercase();
        (0..self.choices.len())
            .filter(|&index| self.choices[index].to_lowercase().contains(&query))
            .collect()
    }

    pub fn answer(&mut self, key: &Key) -> Answer {
        if let Some(slider) = self.slider.as_mut() {
            return slider.answer(key);
        }
        if self.panel {
            return self.scroll_panel(key);
        }
        if self.typed.is_some()
            && let Some(answer) = self.open_key(key)
        {
            return answer;
        }
        let visible = self.visible();
        match key {
            Key::Text(text) => self.typed(text, &visible),
            Key::Backspace => {
                self.search.as_mut()?.pop();
                self.selected = 0;
                None
            }
            Key::Up if !visible.is_empty() => {
                self.selected = (self.selected + visible.len() - 1) % visible.len();
                None
            }
            Key::Down if !visible.is_empty() => {
                self.selected = (self.selected + 1) % visible.len();
                None
            }
            Key::Enter => visible.get(self.selected).map(|&index| Some(index)),
            Key::Escape if self.search.as_ref().is_some_and(|query| !query.is_empty()) => {
                self.search = Some(String::new());
                None
            }
            Key::Escape | Key::Interrupt | Key::Eof => Some(None),
            _ => None,
        }
    }

    fn typed(&mut self, text: &str, visible: &[usize]) -> Answer {
        if let Some(query) = self.search.as_mut() {
            query.push_str(text);
            self.selected = 0;
            return None;
        }
        let first = text.chars().next()?;
        if let Some(digit) = first.to_digit(10) {
            let digit = digit as usize;
            return (1..=visible.len())
                .contains(&digit)
                .then(|| Some(visible[digit - 1]));
        }
        let keys = shortcuts(&self.choices);
        let wanted = first.to_ascii_lowercase();
        keys.iter().position(|key| *key == Some(wanted)).map(Some)
    }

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

    fn scroll_panel(&mut self, key: &Key) -> Answer {
        let last = self.body.len().saturating_sub(1);
        self.scroll = match key {
            Key::Up | Key::WheelUp => self.scroll.saturating_sub(1),
            Key::Down | Key::WheelDown => (self.scroll + 1).min(last),
            Key::PageUp => self.scroll.saturating_sub(PANEL_PAGE),
            Key::PageDown => (self.scroll + PANEL_PAGE).min(last),
            Key::Home => 0,
            Key::End => last,
            Key::Right | Key::Tab => {
                self.turn_to(1);
                return None;
            }
            Key::Left | Key::BackTab => {
                self.turn_to(-1);
                return None;
            }
            Key::Escape | Key::Enter | Key::Interrupt | Key::Eof => return Some(None),
            _ => self.scroll,
        };
        None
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

pub fn shortcuts(choices: &[String]) -> Vec<Option<char>> {
    let firsts: Vec<Option<char>> = choices
        .iter()
        .map(|choice| {
            choice
                .chars()
                .next()
                .map(|c| c.to_ascii_lowercase())
                .filter(char::is_ascii_alphabetic)
        })
        .collect();
    firsts
        .iter()
        .map(|first| {
            first.filter(|c| firsts.iter().filter(|other| **other == Some(*c)).count() == 1)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::Level;

    fn text(value: &str) -> Key {
        Key::Text(value.into())
    }

    #[test]
    fn digits_arrows_and_letters_pick_choices() {
        let mut dialog = Dialog::new("Proceed?", &[], &["Yes", "Yes, always", "No"]);
        assert_eq!(dialog.answer(&Key::Down), None);
        assert_eq!(dialog.selected, 1);
        assert_eq!(dialog.answer(&Key::Up), None);
        assert_eq!(dialog.answer(&Key::Up), None);
        assert_eq!(dialog.selected, 2);
        assert_eq!(dialog.answer(&Key::Enter), Some(Some(2)));
        assert_eq!(dialog.answer(&text("3")), Some(Some(2)));
        assert_eq!(dialog.answer(&text("4")), None);
        assert_eq!(dialog.answer(&text("n")), Some(Some(2)));
        assert_eq!(dialog.answer(&text("y")), None);
        assert_eq!(dialog.answer(&Key::Escape), Some(None));
    }

    #[test]
    fn shortcuts_are_unique_first_letters_and_shown_next_to_the_label() {
        let choices = ["Yes".to_string(), "No".to_string(), "1 more".to_string()];
        assert_eq!(shortcuts(&choices), vec![Some('y'), Some('n'), None]);
        let theme = Theme::new(Level::Plain);
        let mut dialog = Dialog::new("Proceed?", &["ls -la"], &["Yes", "No"]);
        dialog.selected = 1;
        let lines = dialog.lines(&theme, 80);
        assert!(lines.iter().any(|line| line.contains("❯ 2. No (n)")));
        assert!(lines.iter().any(|line| line.contains("  1. Yes (y)")));
        assert!(
            lines
                .last()
                .is_some_and(|line| line.contains("esc to cancel"))
        );
    }

    #[test]
    fn long_titles_wrap_inside_the_frame() {
        let theme = Theme::new(Level::Plain);
        let dialog = Dialog::new("one two three four", &[], &["Yes"]);
        let lines = dialog.lines(&theme, 16);
        assert_eq!(lines[1], "│ one two     │");
        assert_eq!(lines[2], "│ three four  │");
    }

    #[test]
    fn search_filters_choices_and_shows_the_selected_preview() {
        let previews = vec![
            vec!["> fix parser".to_string()],
            vec!["> add glob".to_string()],
        ];
        let mut dialog = Dialog::new("Resume", &[], &["Parser", "Glob tool"]).searchable(previews);
        assert_eq!(dialog.answer(&text("gl")), None);
        assert_eq!(dialog.visible(), vec![1]);
        let theme = Theme::new(Level::Plain);
        let lines = dialog.lines(&theme, 80).join("\n");
        assert!(lines.contains("Search: gl"));
        assert!(lines.contains("> add glob"));
        assert!(!lines.contains("Parser"));
        assert_eq!(dialog.answer(&Key::Escape), None);
        assert_eq!(dialog.visible(), vec![0, 1]);
        assert_eq!(dialog.answer(&text("zz")), None);
        assert_eq!(dialog.answer(&Key::Enter), None);
        assert_eq!(dialog.answer(&Key::Backspace), None);
        assert_eq!(dialog.answer(&Key::Backspace), None);
        assert_eq!(dialog.answer(&Key::Enter), Some(Some(0)));
    }

    #[test]
    fn a_secret_is_typed_without_ever_being_drawn() {
        let mut dialog = Dialog::secret("API key");
        assert_eq!(dialog.answer(&Key::Enter), None);
        dialog.answer(&Key::Paste("sk-hidden".to_string()));
        dialog.answer(&Key::Text("42".to_string()));
        let drawn = dialog.lines(&Theme::new(Level::Plain), 60).join("\n");
        assert!(
            !drawn.contains("sk-hidden") && !drawn.contains("42"),
            "{drawn}"
        );
        assert!(drawn.contains(&"•".repeat(11)), "{drawn}");
        assert_eq!(dialog.answer(&Key::Enter), Some(Some(0)));
        assert_eq!(dialog.picked(), vec!["sk-hidden42".to_string()]);
    }

    #[test]
    fn other_is_always_last_and_takes_typed_text() {
        let mut dialog =
            Dialog::new("Stack?", &[], &["Rust", "Go"]).open_ended(&["fast", ""], false);
        assert_eq!(dialog.choices.len(), 3);
        assert_eq!(dialog.answer(&text("3")), None);
        assert_eq!(dialog.answer(&Key::Enter), None);
        assert_eq!(dialog.answer(&text("Elixir 1")), None);
        assert_eq!(dialog.answer(&Key::Backspace), None);
        assert_eq!(dialog.answer(&Key::Enter), Some(Some(2)));
        assert_eq!(dialog.picked(), vec!["Elixir"]);
        let theme = Theme::new(Level::Plain);
        let lines = dialog.lines(&theme, 80).join("\n");
        assert!(lines.contains("❯ 3. Other: Elixir ▏ "));
        assert!(!lines.contains("(o)"));
        assert!(lines.contains("     fast"));
        assert!(lines.contains("type your answer"));
    }

    #[test]
    fn a_panel_shows_its_body_and_closes_on_escape_or_enter() {
        let theme = Theme::new(Level::Plain);
        let mut panel = Dialog::panel(vec![(
            "Status".to_string(),
            vec!["  Model     alpha".to_string()],
        )]);
        let text = panel.lines(&theme, 60).join("\n");
        assert!(text.contains("Model     alpha"), "{text}");
        assert!(text.contains("esc to close"), "{text}");
        assert!(!text.contains("No matches"), "{text}");
        assert_eq!(panel.answer(&Key::Down), None);
        assert_eq!(panel.answer(&Key::Text("x".into())), None);
        assert_eq!(panel.answer(&Key::Escape), Some(None));
        assert_eq!(panel.answer(&Key::Enter), Some(None));
    }

    #[test]
    fn a_tall_panel_scrolls_and_says_where_it_is() {
        let theme = Theme::new(Level::Plain);
        let body: Vec<String> = (1..=30).map(|n| format!("row {n}")).collect();
        let mut panel = Dialog::panel(vec![("Help".to_string(), body)]);
        let text = panel.panel_lines(&theme, 60, 12).join("\n");
        assert!(text.contains("Help") && text.contains("row 1 "), "{text}");
        assert!(text.contains("1–7 of 30"), "{text}");
        panel.answer(&Key::End);
        let text = panel.panel_lines(&theme, 60, 12).join("\n");
        assert!(
            text.contains("row 30") && !text.contains("row 23 "),
            "{text}"
        );
        assert!(text.contains("24–30 of 30"), "{text}");
    }

    #[test]
    fn a_panel_with_tabs_switches_pages_with_the_arrows_and_tab() {
        let theme = Theme::new(Level::Plain);
        let page = |name: &str, row: &str| (name.to_string(), vec![row.to_string()]);
        let mut panel = Dialog::panel(vec![page("Status", "alpha"), page("Context", "beta")]);
        let text = panel.panel_lines(&theme, 60, 12).join("\n");
        assert!(text.contains(" Status   Context "), "{text}");
        assert!(text.contains("alpha") && !text.contains("beta"), "{text}");
        assert_eq!(panel.answer(&Key::Right), None);
        let text = panel.panel_lines(&theme, 60, 12).join("\n");
        assert!(text.contains("beta") && !text.contains("alpha"), "{text}");
        panel.answer(&Key::Tab);
        assert!(
            panel
                .panel_lines(&theme, 60, 12)
                .join("\n")
                .contains("alpha")
        );
        panel.answer(&Key::Left);
        assert!(
            panel
                .panel_lines(&theme, 60, 12)
                .join("\n")
                .contains("beta")
        );
    }

    #[test]
    fn single_choice_still_picks_with_one_key() {
        let mut dialog = Dialog::new("Stack?", &[], &["Rust", "Go"]).open_ended(&[], false);
        assert_eq!(dialog.answer(&text("g")), Some(Some(1)));
        assert_eq!(dialog.picked(), vec!["Go"]);
    }

    #[test]
    fn multi_select_toggles_and_submits_marked_choices_with_other() {
        let mut dialog =
            Dialog::new("Stores?", &[], &["Postgres", "SQLite", "Redis"]).open_ended(&[], true);
        assert_eq!(dialog.answer(&Key::Enter), None);
        assert_eq!(dialog.answer(&text(" ")), None);
        assert_eq!(dialog.answer(&text("3")), None);
        assert_eq!(dialog.answer(&text("4")), None);
        assert_eq!(dialog.answer(&Key::Paste("Kafka".into())), None);
        let theme = Theme::new(Level::Plain);
        let lines = dialog.lines(&theme, 80).join("\n");
        assert!(lines.contains("1. [x] Postgres"));
        assert!(lines.contains("2. [ ] SQLite"));
        assert_eq!(dialog.answer(&Key::Up), None);
        assert!(
            dialog
                .lines(&theme, 80)
                .join("\n")
                .contains("space or 1-9 to toggle")
        );
        assert_eq!(dialog.answer(&Key::Enter), Some(Some(2)));
        assert_eq!(dialog.picked(), vec!["Postgres", "Redis", "Kafka"]);
    }

    #[test]
    fn a_single_text_field_shows_what_is_typed_without_a_number_or_another_choice() {
        let mut dialog = Dialog::new("Address", &[], &[]).open_ended(&[], false);
        dialog.answer(&Key::Text("jira.test".to_string()));
        let drawn = dialog.lines(&Theme::new(Level::Plain), 60).join("\n");
        assert!(drawn.contains("jira.test▏"));
        assert!(!drawn.contains("Other") && !drawn.contains("1."));
        assert!(drawn.contains("enter to submit") && !drawn.contains("↑↓"));
        assert_eq!(dialog.picked(), vec!["jira.test".to_string()]);
    }

    #[test]
    fn the_arrows_move_inside_what_is_typed_so_a_slip_is_fixed_in_place() {
        let mut dialog = Dialog::new("Address", &[], &[]).open_ended(&[], false);
        dialog.answer(&Key::Text("jra.tést".to_string()));
        for _ in 0..7 {
            dialog.answer(&Key::Left);
        }
        dialog.answer(&Key::Text("i".to_string()));
        dialog.answer(&Key::End);
        dialog.answer(&Key::Backspace);
        dialog.answer(&Key::Home);
        dialog.answer(&Key::Left);
        dialog.answer(&Key::Backspace);
        dialog.answer(&Key::Delete);
        dialog.answer(&Key::Right);
        let drawn = dialog.lines(&Theme::new(Level::Plain), 60).join("\n");
        assert!(drawn.contains("i▏ra.tés"), "{drawn}");
        assert_eq!(dialog.picked(), vec!["ira.tés".to_string()]);
    }
}
