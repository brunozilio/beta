use super::flow::{Source, said};
use super::status::pick_verb;
use super::{Fold, Observing, Stream, TEXT_INDENT, THINKING, THOUGHT_ICON, Terminal, Turn};
use crate::live::End;
use crate::markdown::Markdown;
use crate::theme;
use crate::theme::STAR;
use crate::theme::TodoLine;
use crate::theme::TodoStatus;
use std::io::Write;
use std::time::Instant;
use words::tr;

impl<W: Write> Terminal<W> {
    pub fn stream(&mut self, delta: &str, thinking: bool) -> Result<(), String> {
        let text = if self.stream.open && self.stream.thinking == thinking {
            delta
        } else {
            if delta.trim().is_empty() {
                return Ok(());
            }
            self.open_stream(thinking)?;
            delta.trim_start()
        };
        if let Some(Source::Said { text: kept, .. }) = self
            .flow
            .entries
            .get_mut(self.stream.at + 1)
            .map(|each| &mut each.source)
        {
            kept.push_str(text);
        }
        let joined = format!("{}{text}", self.stream.partial);
        let columns = self.columns().saturating_sub(TEXT_INDENT).max(1);
        let mut rows: Vec<String> = joined
            .split('\n')
            .flat_map(|row| theme::wrap(row, columns))
            .collect();
        self.stream.partial = rows.pop().unwrap_or_default();
        for row in &rows {
            self.commit(row)?;
        }
        self.refresh()
    }

    pub fn end_stream(&mut self) -> Result<(), String> {
        if !self.stream.open {
            return Ok(());
        }
        self.stream.open = false;
        let partial = std::mem::take(&mut self.stream.partial);
        if !partial.is_empty() {
            self.commit(&partial)?;
        }
        if self.stream.thinking {
            self.collapse_thought();
        }
        self.refresh()
    }

    pub(super) fn collapse_thought(&mut self) {
        let at = self.stream.at;
        if self.keys.is_none() {
            return;
        }
        let Some(Source::Said { text, .. }) =
            self.flow.entries.get(at + 1).map(|each| &each.source)
        else {
            return;
        };
        let text = text.clone();
        let seconds = self
            .stream
            .since
            .map_or(0, |since| since.elapsed().as_secs());
        let title = format!("{THOUGHT_ICON} {}", tr!("Thought for {}s", seconds));
        let short = format!(
            "{} {}",
            self.theme.thought(&title),
            self.theme.dim(theme::expand_hint())
        );
        self.cut(at);
        self.insert(at, Source::text(""));
        self.insert(at + 1, Source::text(&short));
        self.folds.retain(|fold| fold.entry < at);
        self.folds.push(Fold {
            entry: at + 1,
            full: Source::Thought { title, text },
        });
    }

    pub(super) fn open_stream(&mut self, thinking: bool) -> Result<(), String> {
        self.end_stream()?;
        let head = if thinking {
            format!(
                "\n{}",
                self.theme.thought(&format!("{STAR} {}", tr!("Thinking…")))
            )
        } else {
            String::new()
        };
        let at = self.flow.entries.len();
        self.put(&head)?;
        if self.interactive {
            let text = String::new();
            self.insert(at + 1, Source::Said { text, thinking });
        }
        self.stream = Stream {
            partial: String::new(),
            thinking,
            open: true,
            first: !thinking,
            markdown: Markdown::new(),
            at,
            since: Some(Instant::now()),
        };
        Ok(())
    }

    pub(super) fn commit(&mut self, row: &str) -> Result<(), String> {
        let stream = &mut self.stream;
        let thinking = stream.thinking;
        let line = said(
            &self.theme,
            &mut stream.markdown,
            &mut stream.first,
            thinking,
            row,
        );
        line.map_or(Ok(()), |line| self.grow(&line))
    }

    pub fn begin_turn(&mut self) -> Result<(), String> {
        self.start()?;
        self.kept = None;
        self.calls.clear();
        if self
            .tasks
            .iter()
            .all(|task| task.status == TodoStatus::Completed)
        {
            self.tasks.clear();
        }
        self.turn = Some(Turn {
            started: Instant::now(),
            label: THINKING.to_string(),
            tokens: 0,
            verb: pick_verb(),
        });
        self.refresh()
    }

    pub fn end_turn(&mut self) -> Result<(), String> {
        self.end_stream()?;
        self.live.settle();
        self.stop_running();
        self.turn = None;
        self.refresh()
    }

    pub fn set_label(&mut self, label: &str) -> Result<(), String> {
        self.end_stream()?;
        if let Some(turn) = self.turn.as_mut() {
            turn.label = label.to_string();
        }
        self.refresh()
    }

    pub fn agent_start(
        &mut self,
        id: &str,
        agent: &str,
        label: &str,
        prompt: &str,
    ) -> Result<(), String> {
        self.live.start(id, agent, label, prompt);
        self.refresh()
    }

    pub fn agent_said(&mut self, id: &str, text: &str) {
        self.live.said(id, text);
    }

    pub fn agent_result(&mut self, id: &str, ok: bool, text: &str) {
        self.live.result(id, ok, text);
    }

    pub fn agent_step(&mut self, id: &str, step: &str) -> Result<(), String> {
        self.live.step(id, step);
        self.refresh()
    }

    pub fn agent_tokens(&mut self, id: &str, count: u64) {
        self.live.tokens(id, count);
        self.add_tokens(count);
    }

    pub fn agent_done(&mut self, id: &str, end: End) -> Option<String> {
        self.live.finish(id, end)
    }

    pub fn add_tokens(&mut self, count: u64) {
        if let Some(turn) = self.turn.as_mut() {
            turn.tokens = turn.tokens.saturating_add(count);
        }
    }

    pub fn set_observing(&mut self, observing: Observing) {
        self.observing = Some(observing);
    }

    pub fn set_tasks(&mut self, tasks: Vec<TodoLine>) {
        self.tasks = tasks;
    }
}
