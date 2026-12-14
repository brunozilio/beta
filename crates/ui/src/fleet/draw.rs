use super::{Fleet, Group, Mark, Row};
use crate::mention::Known;
use crate::terminal::{BOTTOM_ROWS, FRAMES, composer};
use crate::theme::{POINTER, STAR, Theme, Tone, clip, pad, width, window_around};
use words::tr;

const ENDED: &str = "·";
const INDENT: &str = "  ";
const LEAD: usize = 4;
const AGE: usize = 4;
const GAP: usize = 2;
const EDGES: usize = 2;
const TITLE_SHARE: usize = 2;
const SHARE_OF: usize = 5;
const SHORTEST_TITLE: usize = 10;

pub struct View<'a> {
    pub theme: &'a Theme,
    pub columns: usize,
    pub rows: usize,
    pub tick: usize,
}

pub type Frame = (Vec<String>, Option<(usize, usize)>);

fn heading(group: Group) -> &'static str {
    match group {
        Group::NeedsInput => tr!("Needs input"),
        Group::Working => tr!("Working"),
        Group::Completed => tr!("Completed"),
    }
}

fn keys(row: Option<&Row>) -> &'static str {
    match row {
        None => tr!("type a task and press enter · esc to return"),
        Some(row) if row.current => {
            tr!("enter to return · ↑↓ to choose · type to start a new session")
        }
        Some(row) if !row.live => {
            tr!("enter to resume · space to reply · ctrl+x to remove · esc to return")
        }
        Some(row) if row.stoppable => {
            tr!("enter to open · space to reply · ctrl+x to stop · esc to return")
        }
        Some(_) => tr!("enter to open · space to reply · esc to return"),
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

    fn inner(&self) -> usize {
        self.columns.saturating_sub(1)
    }

    fn title_width(&self, rows: &[Row]) -> usize {
        let room = self.inner().saturating_sub(LEAD) * TITLE_SHARE / SHARE_OF;
        let longest = rows.iter().map(|row| width(&row.title)).max();
        longest.unwrap_or_default().min(room).max(SHORTEST_TITLE)
    }

    fn row(&self, row: &Row, chosen: bool, titled: usize) -> String {
        let theme = self.theme;
        let said_width = self
            .inner()
            .saturating_sub(LEAD + titled + GAP * 2 + AGE + EDGES);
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
}

impl Fleet {
    pub fn frame(&self, view: &View, rows: &[Row]) -> Frame {
        let (input, cursor) = self.composer(view, rows);
        let room = view
            .rows
            .saturating_sub(input.len() + 2 + BOTTOM_ROWS)
            .max(1);
        let mut lines = vec![String::new()];
        lines.extend(self.list(view, rows, room.saturating_sub(1).max(1)));
        lines.resize(room + 1, String::new());
        let top = lines.len();
        lines.extend(input);
        lines.push(view.theme.dim(&format!("{INDENT}{}", self.footer(rows))));
        lines.resize(lines.len() + BOTTOM_ROWS, String::new());
        (lines, cursor.map(|(row, column)| (top + row, column)))
    }

    fn footer(&self, rows: &[Row]) -> String {
        let chosen = rows.get(self.at(rows));
        let keys = match &self.reply {
            Some(_) => tr!("enter to send the reply · esc to cancel"),
            None if !self.line.text.is_empty() => {
                tr!("enter to start a new session · esc to clear")
            }
            None => keys(chosen),
        };
        self.flash.clone().unwrap_or_else(|| keys.to_string())
    }

    fn list(&self, view: &View, rows: &[Row], room: usize) -> Vec<String> {
        if rows.is_empty() {
            return vec![format!(
                "{INDENT}{}",
                view.theme
                    .dim(tr!("No sessions yet: describe a task below to start one"))
            )];
        }
        let titled = view.title_width(rows);
        let at = self.at(rows);
        let mut lines = Vec::new();
        let mut chosen_line = 0;
        let mut last = None;
        for (index, row) in rows.iter().enumerate() {
            if last != Some(row.group) {
                if last.is_some() {
                    lines.push(String::new());
                }
                lines.push(format!("{INDENT}{}", view.theme.bold(heading(row.group))));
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

    fn composer(&self, view: &View, rows: &[Row]) -> Frame {
        let theme = view.theme;
        let placeholder = if self.line.text.is_empty() {
            let replying = self.reply.as_ref().and_then(|id| {
                let row = rows.iter().find(|row| &row.id == id)?;
                Some(tr!("reply to {}", row.title))
            });
            let hint =
                replying.unwrap_or_else(|| tr!("describe a task for a new session").to_string());
            let room = view.inner().saturating_sub(9);
            theme.dim(&format!(" {}", clip(&hint, room)))
        } else {
            String::new()
        };
        composer(
            theme,
            &self.line,
            &Known::default(),
            &placeholder,
            view.inner(),
            Tone::Dim,
        )
    }
}
