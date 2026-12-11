use super::{
    FLASH, FLASH_LONGEST, FLASH_PER_CHAR, FRAME_MS, FRAMES, OBSERVER_ICON, OBSERVER_NAME,
    SHINE_REST, SHINE_STEP_MS, SHINE_WIDTH, TASK_ROWS, THINKING, THOUGHT_ROWS, Terminal, Turn,
    prefix,
};
use crate::markdown::inline;
use crate::theme;
use crate::theme::STAR;
use crate::theme::TodoStatus;
use std::io::Write;
use std::time::Duration;
use std::time::SystemTime;
use std::time::UNIX_EPOCH;
use sys::tr;

impl<W: Write> Terminal<W> {
    pub(super) fn flashing(&self) -> Option<&str> {
        let (text, at) = self.flash.as_ref()?;
        let chars = u32::try_from(text.chars().count()).unwrap_or(u32::MAX);
        let lasts = FLASH.max(FLASH_PER_CHAR.saturating_mul(chars));
        (at.elapsed() < lasts.min(FLASH_LONGEST)).then_some(text.as_str())
    }

    pub(super) fn scroll_hint(&self) -> String {
        if let Some(text) = self.flashing() {
            let line = text.split_whitespace().collect::<Vec<_>>().join(" ");
            let line = theme::clip(&line, self.columns().saturating_sub(3));
            return self.theme.dim(&format!("  {line}"));
        }
        if self.scroll == 0 {
            return String::new();
        }
        let below = match (self.scroll, self.turn.is_some()) {
            (1, true) => tr!("↓ 1 row below · page down to follow").to_string(),
            (rows, true) => tr!("↓ {} rows below · page down to follow", rows),
            (1, false) => tr!("↓ 1 row below · page down to go to the end").to_string(),
            (rows, false) => tr!("↓ {} rows below · page down to go to the end", rows),
        };
        self.theme.dim(&format!("  {below}"))
    }

    pub(super) fn hint_clicked(&mut self, row: usize) -> bool {
        if self.scroll == 0 || self.flashing().is_some() {
            return false;
        }
        let hint = self.scroll_hint();
        let hit = self.layout().get(row).is_some_and(|line| *line == hint);
        if hit {
            self.scroll = 0;
        }
        hit
    }

    pub(super) fn queued_rows(&self) -> Vec<String> {
        let room = self.columns().saturating_sub(16);
        self.queued
            .iter()
            .map(|text| {
                let first = text.lines().next().unwrap_or("");
                self.theme.dim(&format!(
                    "  ⏵ {}",
                    tr!("queued · {}", theme::clip(first, room))
                ))
            })
            .collect()
    }

    pub(super) fn observer_rows(&self) -> Vec<String> {
        let names = self
            .observing
            .as_ref()
            .map_or_else(Vec::new, |probe| probe());
        let room = self.columns().saturating_sub(theme::BRANCH_INDENT);
        let mut rows = Vec::new();
        for (name, thought) in &names {
            let label = match name.as_str() {
                OBSERVER_NAME => format!("{OBSERVER_ICON} {}", tr!("Observer reviewing…")),
                _ => format!("{OBSERVER_ICON} {}", tr!("Observer · {} reviewing…", name)),
            };
            rows.push(self.theme.cyan(&label));
            let wrapped: Vec<String> = thought
                .iter()
                .flat_map(|line| theme::wrap(line, room))
                .collect();
            let tail = &wrapped[wrapped.len().saturating_sub(THOUGHT_ROWS)..];
            let lines: Vec<String> = tail.iter().map(|line| self.theme.thought(line)).collect();
            if !lines.is_empty() {
                rows.extend(
                    theme::branch(&self.theme, &lines)
                        .split('\n')
                        .map(str::to_string),
                );
            }
        }
        rows
    }

    pub(super) fn status_row(&self) -> String {
        self.turn
            .as_ref()
            .map_or(String::new(), |turn| self.status_line(turn))
    }

    pub(super) fn partial_line(&self) -> Option<String> {
        let stream = &self.stream;
        if !stream.open || stream.partial.is_empty() {
            return None;
        }
        let shown = if stream.thinking {
            self.theme.thought(&stream.partial)
        } else {
            inline(&self.theme, &stream.partial)
        };
        Some(format!("{}{shown}", prefix(stream.first)))
    }

    pub(super) fn task_rows(&self) -> Vec<String> {
        if self.turn.is_none() || self.tasks.is_empty() {
            return Vec::new();
        }
        let mut lines = theme::todo_lines(&self.theme, &self.tasks);
        let hidden = lines.len().saturating_sub(TASK_ROWS);
        lines.truncate(TASK_ROWS);
        if hidden > 0 {
            lines.push(self.theme.dim(&tr!("… +{} more", hidden)));
        }
        theme::branch(&self.theme, &lines)
            .split('\n')
            .map(str::to_string)
            .collect()
    }

    pub(super) fn status_line(&self, turn: &Turn) -> String {
        let elapsed = turn.started.elapsed();
        let tokens = if turn.tokens > 0 {
            format!(
                " · {}",
                tr!("↓ {} tokens", theme::format_tokens(turn.tokens))
            )
        } else {
            String::new()
        };
        let current = self
            .tasks
            .iter()
            .find(|task| task.status == TodoStatus::InProgress)
            .map(|task| task.content.as_str());
        let shown = if turn.label == THINKING {
            current.unwrap_or(turn.verb)
        } else {
            turn.label.as_str()
        };
        let spinner = if self.motion {
            spinner_frame(elapsed)
        } else {
            STAR
        };
        let status = format!("{spinner} {shown}…");
        let counter = format!("({}s{tokens})", elapsed.as_secs());
        format!(
            "{} {}",
            self.shine(&status, elapsed),
            self.theme.dim(&counter)
        )
    }

    pub(super) fn shine(&self, text: &str, elapsed: Duration) -> String {
        if !self.motion {
            return self.theme.accent(text);
        }
        let chars: Vec<char> = text.chars().collect();
        let step = (elapsed.as_millis() / SHINE_STEP_MS) as usize;
        let from = (step % (chars.len() + SHINE_REST)).min(chars.len());
        let to = (from + SHINE_WIDTH).min(chars.len());
        let part = |from: usize, to: usize| chars[from..to].iter().collect::<String>();
        format!(
            "{}{}{}",
            self.theme.accent(&part(0, from)),
            self.theme.bold(&self.theme.accent(&part(from, to))),
            self.theme.accent(&part(to, chars.len()))
        )
    }
}

pub(super) fn pick_verb() -> &'static str {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |time| time.subsec_nanos());
    let verbs = [
        tr!("Thinking"),
        tr!("Pondering"),
        tr!("Working"),
        tr!("Brewing"),
        tr!("Crafting"),
        tr!("Computing"),
        tr!("Musing"),
    ];
    verbs[nanos as usize % verbs.len()]
}

fn spinner_frame(elapsed: Duration) -> &'static str {
    FRAMES[(elapsed.as_millis() / u128::from(FRAME_MS)) as usize % FRAMES.len()]
}

#[cfg(test)]
mod tests {
    use super::spinner_frame;
    use std::time::Duration;

    #[test]
    fn spinner_advances_every_frame() {
        assert_eq!(spinner_frame(Duration::from_millis(0)), "·");
        assert_eq!(spinner_frame(Duration::from_millis(130)), "✢");
        assert_eq!(spinner_frame(Duration::from_millis(1200)), "·");
    }
}
