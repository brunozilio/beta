use super::{Fleet, Group, Mark, Row};
use crate::editor::Line;
use crate::terminal::FRAMES;
use crate::theme::{POINTER, STAR, Theme, clip, pad, width, window_around};

const HIDE_CURSOR: &str = "\x1b[?25l";
const HOME: &str = "\x1b[H";
const ERASE_LINE: &str = "\x1b[K";
const ENDED: &str = "·";
const NEW_TASK: &str = "describe a task for a new session";
const NOTHING: &str = "No sessions yet: describe a task below to start one";
const CHROME: usize = 4;
const LEAD: usize = 4;
const AGE: usize = 4;
const GAP: usize = 2;
const TITLE_SHARE: usize = 2;
const SHARE_OF: usize = 5;
const SHORTEST_TITLE: usize = 10;

pub struct View<'a> {
    pub theme: &'a Theme,
    pub columns: usize,
    pub rows: usize,
    pub tick: usize,
}

fn heading(group: Group) -> &'static str {
    match group {
        Group::NeedsInput => "Needs input",
        Group::Working => "Working",
        Group::Completed => "Completed",
    }
}

fn keys(row: Option<&Row>) -> &'static str {
    match row {
        None => "type a task and press enter · esc to return",
        Some(row) if row.current => "enter to return · ↑↓ to choose · type to start a new session",
        Some(row) if !row.live => {
            "enter to resume · space to reply · ctrl+x to remove · esc to return"
        }
        Some(row) if row.stoppable => {
            "enter to open · space to reply · ctrl+x to stop · esc to return"
        }
        Some(_) => "enter to open · space to reply · esc to return",
    }
}

impl View<'_> {
    fn mark(&self, row: &Row) -> String {
        let spin = FRAMES[1 + self.tick % (FRAMES.len() - 1)];
        let shape = match (row.live, row.mark) {
            (false, _) => ENDED,
            (true, Mark::Working) => spin,
            (true, _) => STAR,
        };
        let theme = self.theme;
        match row.mark {
            Mark::Waiting | Mark::Working => theme.accent(shape),
            Mark::Done => theme.green(shape),
            Mark::Failed => theme.red(shape),
            Mark::Stopped => theme.dim(shape),
        }
    }

    fn title_width(&self, rows: &[Row]) -> usize {
        let room = self.columns.saturating_sub(LEAD) * TITLE_SHARE / SHARE_OF;
        let longest = rows.iter().map(|row| width(&row.title)).max();
        longest.unwrap_or_default().min(room).max(SHORTEST_TITLE)
    }

    fn row(&self, row: &Row, chosen: bool, titled: usize) -> String {
        let theme = self.theme;
        let said_width = self
            .columns
            .saturating_sub(LEAD + titled + GAP * 2 + AGE + 1);
        let title = pad(&clip(&row.title, titled), titled);
        let title = if chosen {
            theme.bold(&theme.blue_bright(&title))
        } else {
            title
        };
        let pointer = if chosen {
            theme.blue_bright(POINTER)
        } else {
            " ".to_string()
        };
        let said = pad(&clip(&row.said, said_width), said_width);
        let age = format!("{:>AGE$}", clip(&row.age, AGE));
        let gap = " ".repeat(GAP);
        format!(
            "{pointer} {} {title}{gap}{}{gap}{}",
            self.mark(row),
            theme.dim(&said),
            theme.dim(&age)
        )
    }

    fn rule(&self) -> String {
        self.theme.dim(&"─".repeat(self.columns.saturating_sub(1)))
    }
}

impl Fleet {
    pub fn frame(&self, view: &View, rows: &[Row]) -> String {
        let room = view.rows.saturating_sub(CHROME).max(1);
        let mut lines = self.list(view, rows, room);
        lines.resize(room, String::new());
        lines.push(view.rule());
        lines.push(self.composer(view, rows));
        lines.push(view.rule());
        let chosen = rows.get(self.at(rows));
        let footer = self.flash.as_deref().unwrap_or(match &self.reply {
            Some(_) => "enter to send the reply · esc to cancel",
            None if !self.line.text.is_empty() => "enter to start a new session · esc to clear",
            None => keys(chosen),
        });
        lines.push(format!("  {}", view.theme.dim(footer)));
        let body: Vec<String> = lines
            .iter()
            .take(view.rows)
            .map(|line| format!("{line}{ERASE_LINE}"))
            .collect();
        format!("{HIDE_CURSOR}{HOME}{}", body.join("\r\n"))
    }

    fn list(&self, view: &View, rows: &[Row], room: usize) -> Vec<String> {
        if rows.is_empty() {
            return vec![String::new(), format!("  {}", view.theme.dim(NOTHING))];
        }
        let titled = view.title_width(rows);
        let at = self.at(rows);
        let mut lines = vec![String::new()];
        let mut chosen_line = 0;
        let mut last = None;
        for (index, row) in rows.iter().enumerate() {
            if last != Some(row.group) {
                if last.is_some() {
                    lines.push(String::new());
                }
                lines.push(format!(" {}", view.theme.bold(heading(row.group))));
                last = Some(row.group);
            }
            if index == at {
                chosen_line = lines.len();
            }
            lines.push(view.row(row, index == at, titled));
        }
        let shown = window_around(lines.len(), chosen_line, room);
        lines[shown].to_vec()
    }

    fn composer(&self, view: &View, rows: &[Row]) -> String {
        let theme = view.theme;
        let line = &self.line;
        if line.text.is_empty() {
            let replying = self.reply.as_ref().and_then(|id| {
                let row = rows.iter().find(|row| &row.id == id)?;
                Some(format!("reply to {}", row.title))
            });
            let hint = replying.unwrap_or_else(|| NEW_TASK.to_string());
            let mut chars = hint.chars();
            let first = chars.next().map(String::from).unwrap_or_default();
            let rest: String = chars.collect();
            return format!(
                "{} {}{}",
                theme.dim(POINTER),
                theme.inverse(&first),
                theme.dim(&rest)
            );
        }
        let room = view.columns.saturating_sub(GAP + 1).max(1);
        format!("{} {}", theme.dim(POINTER), caret(theme, line, room))
    }
}

fn caret(theme: &Theme, line: &Line, room: usize) -> String {
    let flat = line.text.replace('\n', " ");
    let (before, after) = flat.split_at(line.cursor.min(flat.len()));
    let skipped = before
        .chars()
        .count()
        .saturating_sub(room.saturating_sub(1));
    let before: String = before.chars().skip(skipped).collect();
    let mut rest = after.chars();
    let under = rest.next().map_or(" ".to_string(), String::from);
    let left = room.saturating_sub(before.chars().count() + 1);
    let after: String = rest.take(left).collect();
    format!("{before}{}{after}", theme.inverse(&under))
}
