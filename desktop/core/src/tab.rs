//! One open session as a screen keeps it: the transcript, the decisions
//! waiting for the person, the draft and the queue of lines sent while busy.

use crate::front::{Pending, Update};
use crate::git::{self, Changed};
use crate::session::Handle;
use crate::transcript::Transcript;
use sdk::front::{Answer, Verdict};
use std::collections::VecDeque;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Choosing {
    pub question: usize,
    pub picked: Vec<Vec<usize>>,
    pub typed: Vec<String>,
}

pub struct Tab {
    pub root: String,
    pub branch: String,
    pub handle: Option<Handle>,
    pub transcript: Transcript,
    pub pending: VecDeque<Pending>,
    pub choosing: Choosing,
    pub menu: Vec<(String, String)>,
    pub queued: VecDeque<String>,
    pub history: Vec<String>,
    pub ended: Option<String>,
    pub diff: Vec<Changed>,
    pub stale: bool,
}

/// What a round of updates brought that the window should tell about.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Drained {
    pub changed: bool,
    pub waiting: bool,
    pub finished: bool,
}

impl Tab {
    pub fn new(root: String) -> Tab {
        Tab {
            branch: git::branch(&root),
            root,
            handle: None,
            transcript: Transcript::default(),
            pending: VecDeque::new(),
            choosing: Choosing::default(),
            menu: Vec::new(),
            queued: VecDeque::new(),
            history: Vec::new(),
            ended: None,
            diff: Vec::new(),
            stale: true,
        }
    }

    pub fn title(&self) -> String {
        let folder = self.root.rsplit('/').next().unwrap_or(&self.root);
        match self.branch.as_str() {
            "" => folder.to_string(),
            branch => format!("{folder} · {branch}"),
        }
    }

    pub fn send(&mut self, line: &str) {
        let line = line.trim();
        if line.is_empty() {
            return;
        }
        let Some(handle) = &self.handle else {
            return;
        };
        if handle.send(line) {
            self.queued.push_back(line.to_string());
            self.history.push(line.to_string());
        }
    }

    pub fn drain(&mut self) -> Drained {
        let mut drained = Drained::default();
        let updates: Vec<Update> = match &self.handle {
            Some(handle) => handle.updates.try_iter().collect(),
            None => Vec::new(),
        };
        for update in updates {
            drained.changed = true;
            self.take(update, &mut drained);
        }
        drained
    }

    pub fn take(&mut self, update: Update, drained: &mut Drained) {
        match update {
            Update::Show(shown) => {
                self.stale |= matches!(&shown, crate::Shown::Result { .. });
                self.transcript.apply(shown);
            }
            Update::Pending(pending) => {
                if self.pending.is_empty() {
                    self.choosing = Choosing::default();
                }
                self.pending.push_back(pending);
                drained.waiting = true;
            }
            Update::Busy(true) => {
                self.transcript.busy = true;
                if let Some(line) = self.queued.pop_front() {
                    self.transcript.said(&line);
                }
            }
            Update::Busy(false) => {
                self.transcript.busy = false;
                self.transcript.running = None;
                drained.finished = true;
            }
            Update::Clear => self.transcript.items.clear(),
            Update::Replay(items) => self.transcript.items = items,
            Update::Menu(menu) => self.menu = menu,
            Update::Ended(ended) => {
                self.ended = Some(
                    ended
                        .err()
                        .unwrap_or_else(|| "sessão encerrada".to_string()),
                );
            }
        }
    }

    pub fn approve(&mut self, answer: Answer) {
        if let Some(Pending::Approve { reply, .. }) = self.pending.front() {
            let _ = reply.send(answer);
            self.next();
        }
    }

    pub fn verdict(&mut self, verdict: Verdict) {
        if let Some(Pending::Review { reply, .. }) = self.pending.front() {
            let _ = reply.send(verdict);
            self.next();
        }
    }

    /// Picks or drops a choice of the question in view; one choice only unless it is multi.
    pub fn toggle(&mut self, choice: usize, multi: bool) {
        let question = self.choosing.question;
        if self.choosing.picked.len() <= question {
            self.choosing.picked.resize(question + 1, Vec::new());
        }
        let picked = &mut self.choosing.picked[question];
        match (picked.iter().position(|each| *each == choice), multi) {
            (Some(at), _) => {
                picked.remove(at);
            }
            (None, true) => picked.push(choice),
            (None, false) => *picked = vec![choice],
        }
    }

    pub fn type_answer(&mut self, text: &str) {
        let question = self.choosing.question;
        if self.choosing.typed.len() <= question {
            self.choosing.typed.resize(question + 1, String::new());
        }
        self.choosing.typed[question] = text.to_string();
    }

    /// Sends the answers of every question: the typed text wins over the picked choices.
    pub fn answer(&mut self) {
        let Some(Pending::Ask { questions, reply }) = self.pending.front() else {
            return;
        };
        let answers = questions.iter().enumerate().map(|(at, question)| {
            let typed = self
                .choosing
                .typed
                .get(at)
                .map(|text| text.trim())
                .unwrap_or_default();
            if !typed.is_empty() {
                return vec![typed.to_string()];
            }
            let picked = self.choosing.picked.get(at).cloned().unwrap_or_default();
            picked
                .iter()
                .filter_map(|index| question.choices.get(*index).map(|choice| choice.0.clone()))
                .collect()
        });
        let _ = reply.send(Some(answers.collect()));
        self.next();
    }

    pub fn dismiss(&mut self) {
        match self.pending.front() {
            Some(Pending::Approve { .. }) => self.approve(Answer::No),
            Some(Pending::Review { .. }) => self.verdict(Verdict::Dismissed),
            Some(Pending::Ask { reply, .. }) => {
                let _ = reply.send(None);
                self.next();
            }
            Some(Pending::Sheet { reply, .. }) => {
                let _ = reply.send(false);
                self.next();
            }
            None => {}
        }
    }

    fn next(&mut self) {
        self.pending.pop_front();
        self.choosing = Choosing::default();
    }

    pub fn refresh_diff(&mut self) {
        if let Ok(diff) = git::diff(&self.root) {
            self.diff = diff;
        }
        self.branch = git::branch(&self.root);
        self.stale = false;
    }
}

#[cfg(test)]
mod tests;
