mod checklist;
mod draw;
mod fills;
mod form;
mod input;
mod loading;
mod review;
mod tabs;
mod touch;
mod typing;

pub use form::{Field, Filled, Step};

use super::keys::Key;
use super::slider::Slider;
use form::Form;
use std::cell::Cell;
use std::time::Instant;

fn other() -> &'static str {
    sys::tr!("Other")
}

pub const CARET: char = '\u{1}';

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
    pub plan: bool,
    pub scroll: usize,
    pub secret: bool,
    pub turned: isize,
    turns: Vec<bool>,
    buttons: usize,
    tabs: Vec<Tab>,
    tab: usize,
    slider: Option<Slider>,
    form: Option<Box<Form>>,
    fills: Vec<(String, String)>,
    filling: Option<usize>,
    since: Option<Instant>,
    caret: usize,
    view: Cell<usize>,
    spot: Cell<Option<(usize, usize)>>,
    reach: Cell<(usize, usize)>,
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
            plan: false,
            scroll: 0,
            secret: false,
            turned: 0,
            turns: Vec::new(),
            buttons: 0,
            tabs: Vec::new(),
            tab: 0,
            slider: None,
            form: None,
            fills: Vec::new(),
            filling: None,
            since: None,
            caret: 0,
            view: Cell::new(0),
            spot: Cell::new(None),
            reach: Cell::new((0, 0)),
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

    pub fn opened_at(mut self, tab: usize) -> Dialog {
        if let Some((title, body)) = self.tabs.get(tab).cloned() {
            self.tab = tab;
            self.title = title;
            self.body = body;
        }
        self
    }

    pub fn slider(slider: Slider) -> Dialog {
        let mut dialog = Dialog::new(&slider.title, &[], &[]);
        dialog.slider = Some(slider);
        dialog
    }

    pub fn open_ended(mut self, hints: &[&str], multi: bool) -> Dialog {
        self.hints = hints.iter().map(|hint| hint.to_string()).collect();
        if multi {
            self.marked = Some(vec![false; self.choices.len()]);
        }
        self.choices.push(other().to_string());
        self.typed = Some(String::new());
        self
    }

    fn telling(mut self, label: &str) -> Dialog {
        self = self.open_ended(&[], false);
        if let Some(last) = self.choices.last_mut() {
            *last = label.to_string();
        }
        self
    }

    pub(super) fn other_name(&self) -> &str {
        self.choices.last().map_or(other(), String::as_str)
    }

    pub fn secret(title: &str) -> Dialog {
        let mut dialog = Dialog::new(title, &[], &[]).open_ended(&[], false);
        dialog.secret = true;
        dialog
    }

    pub fn searchable(mut self, previews: Vec<Vec<String>>) -> Dialog {
        self.previews = previews;
        self.search = Some(String::new());
        self
    }

    pub fn turning(mut self, turns: &[bool]) -> Dialog {
        self.turns = turns.to_vec();
        self
    }

    pub(super) fn turns(&self) -> bool {
        self.turns.contains(&true)
    }

    fn turn(&mut self, step: isize, visible: &[usize]) -> Answer {
        let &index = visible.get(self.selected)?;
        if !self.turns.get(index).copied().unwrap_or(false) {
            return None;
        }
        self.turned = step;
        Some(Some(index))
    }

    pub(super) fn field(&self) -> bool {
        self.typed.is_some() && self.choices.len() == 1
    }

    pub(super) fn on_other(&self) -> bool {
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
        if let Some(form) = self.form.as_mut() {
            return form.answer(key);
        }
        if let Some(slider) = self.slider.as_mut() {
            return slider.answer(key);
        }
        if self.panel {
            return self.scroll_panel(key);
        }
        if let Some(answer) = self.checklist_key(key) {
            return answer;
        }
        if self.plan
            && let Some(answer) = self.review_key(key)
        {
            return answer;
        }
        if let Some(answer) = self.fill_key(key) {
            return answer;
        }
        if self.typed.is_some()
            && let Some(answer) = self.open_key(key)
        {
            return answer;
        }
        let visible = self.visible();
        match key {
            Key::Text(text) => self.typed(text, &visible),
            Key::Backspace | Key::KillWord | Key::KillBefore | Key::Paste(_) => self.searched(key),
            Key::Up | Key::WheelUp(..) if !visible.is_empty() => {
                self.selected = (self.selected + visible.len() - 1) % visible.len();
                None
            }
            Key::Down | Key::WheelDown(..) if !visible.is_empty() => {
                self.selected = (self.selected + 1) % visible.len();
                None
            }
            Key::Left => self.turn(-1, &visible),
            Key::Right => self.turn(1, &visible),
            Key::Enter => visible.get(self.selected).map(|&index| Some(index)),
            Key::Escape if self.search.as_ref().is_some_and(|query| !query.is_empty()) => {
                self.search = Some(String::new());
                None
            }
            Key::Escape | Key::Interrupt | Key::Eof => Some(None),
            _ => None,
        }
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
    use crate::theme::{Level, Theme};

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
        let lines = caret_lines(&dialog, 80).join("\n");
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
    fn a_panel_can_open_on_any_of_its_tabs_and_ignores_one_it_lacks() {
        let theme = Theme::new(Level::Plain);
        let page = |name: &str, row: &str| (name.to_string(), vec![row.to_string()]);
        let pages = vec![page("Status", "alpha"), page("Context", "beta")];
        let text = Dialog::panel(pages.clone())
            .opened_at(1)
            .panel_lines(&theme, 60, 12)
            .join("\n");
        assert!(text.contains("beta") && !text.contains("alpha"), "{text}");
        let mut panel = Dialog::panel(pages).opened_at(7);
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
    fn the_side_arrows_turn_only_the_rows_that_have_values_to_turn() {
        let choices = ["Language  ‹ English ›", "Reminders  all on", "Back"];
        let mut dialog = Dialog::new("Settings", &[], &choices)
            .searchable(Vec::new())
            .turning(&[true, false, false]);
        assert_eq!(dialog.answer(&Key::Right), Some(Some(0)));
        assert_eq!(dialog.turned, 1);
        assert_eq!(dialog.answer(&Key::Left), Some(Some(0)));
        assert_eq!(dialog.turned, -1);
        dialog.answer(&Key::Down);
        assert_eq!(dialog.answer(&Key::Right), None);
        let theme = Theme::new(Level::Plain);
        let footer = dialog.lines(&theme, 100).join("\n");
        assert!(footer.contains("←→ to change"), "{footer}");
        assert!(
            !Dialog::new("Pick", &[], &["a"])
                .searchable(Vec::new())
                .lines(&theme, 100)
                .join("\n")
                .contains("←→")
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
        let drawn = caret_lines(&dialog, 60).join("\n");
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
        let drawn = caret_lines(&dialog, 60).join("\n");
        assert!(drawn.contains("i▏ra.tés"), "{drawn}");
        assert_eq!(dialog.picked(), vec!["ira.tés".to_string()]);
    }

    #[test]
    fn a_search_deletes_by_word_and_by_line_and_takes_a_paste() {
        let choices = ["OpenRouter", "Open WebUI", "Ollama"];
        let mut dialog = Dialog::new("Pick", &[], &choices).searchable(Vec::new());
        dialog.answer(&Key::Text("open web".to_string()));
        assert_eq!(dialog.visible(), [1]);
        dialog.answer(&Key::KillWord);
        assert_eq!(dialog.search.as_deref(), Some("open "));
        dialog.answer(&Key::Backspace);
        assert_eq!(dialog.visible(), [0, 1]);
        dialog.answer(&Key::KillBefore);
        assert_eq!(dialog.visible(), [0, 1, 2]);
        dialog.answer(&Key::Paste("oll\n".to_string()));
        assert_eq!(dialog.visible(), [2]);
    }

    #[test]
    fn a_field_edits_by_word_and_by_line_as_the_composer_does() {
        let mut dialog = Dialog::new("Address", &[], &[]).open_ended(&[], false);
        dialog.answer(&Key::Text("one two three".to_string()));
        dialog.answer(&Key::KillWord);
        assert_eq!(dialog.picked(), ["one two"]);
        dialog.answer(&Key::WordLeft);
        dialog.answer(&Key::Text("and ".to_string()));
        assert_eq!(dialog.picked(), ["one and two"]);
        dialog.answer(&Key::KillAfter);
        assert_eq!(dialog.picked(), ["one and"]);
        dialog.answer(&Key::KillBefore);
        assert!(dialog.picked().is_empty());
        let mut secret = Dialog::secret("Key");
        secret.answer(&Key::Text("sk-1 sk-2".to_string()));
        secret.answer(&Key::KillWord);
        assert_eq!(secret.picked(), ["sk-1"]);
    }

    fn caret_lines(dialog: &Dialog, columns: usize) -> Vec<String> {
        let mut lines = dialog.lines(&Theme::new(Level::Plain), columns);
        if let Some((row, column)) = dialog.cursor() {
            let line = &mut lines[row];
            let at = line
                .char_indices()
                .nth(column)
                .map_or(line.len(), |(at, _)| at);
            line.insert(at, '▏');
        }
        lines
    }

    #[test]
    fn the_caret_is_the_terminal_cursor_and_takes_no_room_between_letters() {
        let mut dialog = Dialog::new("Address", &[], &[]).open_ended(&[], false);
        dialog.answer(&Key::Text("jira.atlassian.net".to_string()));
        for _ in 0..4 {
            dialog.answer(&Key::Left);
        }
        let drawn = dialog.lines(&Theme::new(Level::Plain), 60);
        let (row, column) = dialog.cursor().unwrap();
        assert!(drawn[row].contains("jira.atlassian.net"), "{drawn:?}");
        assert_eq!(drawn[row].chars().nth(column), Some('.'));
        assert!(!drawn.join("").contains(super::CARET));
        assert_eq!(Dialog::new("Pick", &[], &["a"]).cursor(), None);
    }

    fn typed_row(dialog: &Dialog) -> String {
        let drawn = caret_lines(dialog, 40);
        let row = drawn.iter().find(|row| row.contains('▏'));
        row.cloned().unwrap_or_default()
    }

    #[test]
    fn a_long_answer_scrolls_inside_the_field_and_keeps_the_caret_in_sight() {
        let mut dialog = Dialog::new("Address", &[], &[]).open_ended(&[], false);
        let long: String = ('a'..='z').chain('A'..='Z').collect();
        dialog.answer(&Key::Text(long.clone()));
        let end = typed_row(&dialog);
        assert!(
            end.contains("XYZ▏") && !end.contains('…') && !end.contains("abc"),
            "{end}"
        );
        dialog.answer(&Key::Left);
        dialog.answer(&Key::Left);
        let moved = typed_row(&dialog);
        assert!(
            moved.contains("X▏YZ") && moved.find('X') == end.find('X'),
            "{moved}"
        );
        dialog.answer(&Key::Home);
        let start = typed_row(&dialog);
        assert!(start.contains("▏abc") && !start.contains("XYZ"), "{start}");
        dialog.answer(&Key::Right);
        let still = typed_row(&dialog);
        assert!(
            still.contains("a▏bc") && still.find('a') == start.find('▏'),
            "{still}"
        );
        assert_eq!(dialog.picked(), vec![long]);
    }

    #[test]
    fn a_long_body_line_wraps_inside_the_box() {
        let line = "jira did not accept the call; check the address and the credentials again";
        let dialog = Dialog::new("/tools", &[line], &["Back"]);
        let drawn = dialog.lines(&Theme::new(Level::Plain), 40);
        let fits = |row: &String| crate::theme::width(row) <= 40;
        assert!(drawn.iter().all(fits), "{drawn:?}");
        let whole = |words: &str| drawn.iter().any(|row| row.contains(words));
        assert!(whole("│ jira did not accept the call; check"), "{drawn:?}");
        assert!(whole("│ the address and the credentials "), "{drawn:?}");
        assert!(whole("│ again "), "{drawn:?}");
    }
}
