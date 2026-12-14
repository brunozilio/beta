use super::scanner::scanner;
use super::{Event, Terminal};
use crate::editor::Line;
use crate::theme;
use std::io::Write;
use std::time::{Duration, Instant};
use words::tr;

const GHOST_MARGIN: usize = 7;
const PAUSE: Duration = Duration::from_millis(600);
const FEWEST_CHARS: usize = 3;

pub(super) struct Drafts {
    pub(super) watched: String,
    pub(super) since: Instant,
    asked: String,
    waiting: Option<Instant>,
    offered: Option<(String, String)>,
}

impl Default for Drafts {
    fn default() -> Self {
        Drafts {
            watched: String::new(),
            since: Instant::now(),
            asked: String::new(),
            waiting: None,
            offered: None,
        }
    }
}

impl<W: Write> Terminal<W> {
    pub fn offer(&mut self, request: &str, command: Option<&str>) {
        if self.request().as_deref() != Some(request) {
            self.drafts.asked.clear();
        }
        self.drafts.waiting = None;
        self.drafts.offered = command.map(|command| (request.to_string(), command.to_string()));
    }

    pub(super) fn request(&self) -> Option<String> {
        let command = self.shell()?;
        let request = command.text.trim();
        (!request.is_empty()).then(|| request.to_string())
    }

    pub(super) fn drafted(&mut self) -> Option<Event> {
        if self.drafts.watched != self.line.text {
            self.drafts.watched.clone_from(&self.line.text);
            self.drafts.since = Instant::now();
            return None;
        }
        let quiet = self.turn.is_none() && self.dialog.is_none() && self.ghost().is_none();
        let request = self.request().filter(|_| quiet)?;
        let fresh = request != self.drafts.asked && request.chars().count() >= FEWEST_CHARS;
        if !fresh || self.drafts.since.elapsed() < PAUSE || self.offered().is_some() {
            return None;
        }
        self.drafts.asked.clone_from(&request);
        self.drafts.waiting = Some(Instant::now());
        Some(Event::Draft(request))
    }

    pub(super) fn offered(&self) -> Option<String> {
        let (request, command) = self.drafts.offered.as_ref()?;
        let current = self.request()?;
        (current == *request && *command != current).then(|| command.clone())
    }

    pub(super) fn drafting(&self) -> Option<Duration> {
        let since = self.drafts.waiting?;
        (self.request()? == self.drafts.asked).then(|| since.elapsed())
    }

    pub(super) fn take_offer(&mut self) {
        if let Some(command) = self.offered() {
            self.undo.replaced(self.line.clone());
            self.line = Line::of(&format!("!{command}"));
            self.drafts.offered = None;
        }
    }

    pub(super) fn ask(&self) -> Option<Event> {
        self.request()
            .filter(|_| self.turn.is_none())
            .map(Event::Ask)
    }

    pub(super) fn ghost(&self) -> Option<String> {
        let typed = self.line.text.as_str();
        if typed.is_empty() {
            return (!self.suggestion.is_empty()).then(|| self.suggestion.clone());
        }
        let at_end = self.line.cursor == typed.len() && !typed.contains('\n');
        self.shell().filter(|_| at_end)?;
        let offered = Some(self.suggestion.as_str())
            .filter(|offered| offered.len() > typed.len() && offered.starts_with(typed));
        let found = offered.or_else(|| self.history.completing(typed))?;
        found.get(typed.len()..).map(str::to_string)
    }

    pub(super) fn take_ghost(&mut self) {
        let Some(rest) = self.ghost() else {
            return;
        };
        self.undo.replaced(self.line.clone());
        self.line = Line::of(&format!("{}{rest}", self.line.text));
        if self.line.text == self.suggestion {
            self.suggestion.clear();
        }
    }

    pub(super) fn inline_ghost(&self, columns: usize) -> String {
        let Some(command) = self.shell() else {
            return String::new();
        };
        let shown = match (self.ghost(), self.offered(), self.drafting()) {
            (Some(rest), _, _) => self.theme.dim(&rest),
            (None, Some(offered), _) => self
                .theme
                .dim(&format!("  → {offered}  {}", tr!("tab to use"))),
            (None, None, Some(elapsed)) => format!(
                "  {} {}",
                self.theme.dim("→"),
                scanner(&self.theme, elapsed, self.motion)
            ),
            (None, None, None) => return String::new(),
        };
        let room = columns
            .saturating_sub(GHOST_MARGIN)
            .saturating_sub(theme::width(&command.text));
        if room <= 1 {
            return String::new();
        }
        theme::clip(&shown, room)
    }
}
