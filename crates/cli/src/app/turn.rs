use super::{App, POLL};
use crate::screen::{Screen, Ui, lock};
use harness::{Outcome, Session};
use sdk::{Block, Kind, Refusal, Role};
use std::collections::VecDeque;
use std::io::Write;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::thread;
use ui::terminal::Event;

const INTERRUPTED: &str = "Interrupted · What should the agent do instead?";
const COMPACTED: &str = "The older conversation was summarized; the latest answer stays as it was.";
const NOTHING_TO_COMPACT: &str = "There is nothing to compact yet.";

impl<'a, W: Write + Send> App<'a, W> {
    pub fn turn(&mut self, text: &str, extra: Option<&str>) -> Result<(), String> {
        let first = self.session.messages().is_empty();
        self.run(|session| session.send(text, extra))?;
        if !self.interactive {
            return Ok(());
        }
        if first {
            let _ = self.session.name(None);
        }
        self.observe()?;
        if self.session.suggesting()
            && let Ok(Some(next)) = self.session.suggest()
        {
            lock(&self.ui).suggest(&next)?;
        }
        Ok(())
    }

    pub fn compact(&mut self, focus: &str) -> Result<(), String> {
        let mut compacted = false;
        self.run(|session| {
            compacted = session.compact(focus)?;
            Ok(Outcome::default())
        })?;
        let said = if compacted {
            COMPACTED
        } else {
            NOTHING_TO_COMPACT
        };
        self.screen.notice(said)
    }

    pub fn wake(&mut self) -> Result<(), String> {
        self.run(|session| session.wake())
    }

    pub fn aside(&mut self, question: &str) -> Result<(), String> {
        self.run(|session| session.aside(question))
    }

    fn run(
        &mut self,
        work: impl FnOnce(&mut Session<'a>) -> Result<Outcome, Refusal>,
    ) -> Result<(), String> {
        lock(&self.ui).begin_turn()?;
        self.screen.cancel(false);
        let done = AtomicBool::new(false);
        let mode = self.session.mode();
        let (ui, screen, queue) = (&self.ui, self.screen, &mut self.queue);
        let session = &mut self.session;
        let (result, pumped) = if self.interactive {
            thread::scope(|scope| {
                let pumping = scope.spawn(|| pump(ui, queue, screen, &mode, &done));
                let result = work(session);
                done.store(true, Ordering::SeqCst);
                (result, pumping.join().unwrap_or(Ok(())))
            })
        } else {
            (work(session), Ok(()))
        };
        {
            let mut term = lock(&self.ui);
            term.end_stream()?;
            term.end_turn()?;
        }
        pumped?;
        match result {
            Ok(outcome) if outcome.cancelled => lock(&self.ui).print(INTERRUPTED),
            Ok(_) => Ok(()),
            Err(refusal) => Err(advice(&refusal)),
        }
    }
}

const INSIGHT_EVERY: usize = 3;

impl<W: Write + Send> App<'_, W> {
    fn observe(&mut self) -> Result<(), String> {
        let asked = self.session.messages().iter().filter(|message| {
            let mut blocks = message.blocks.iter();
            message.role == Role::User && blocks.any(|block| matches!(block, Block::Text(_)))
        });
        if !self.session.insightful() || !asked.count().is_multiple_of(INSIGHT_EVERY) {
            return Ok(());
        }
        match self.session.insight() {
            Ok(Some(insight)) => self.screen.notice(&format!(
                "{} · {}  /learn reads more, /learn known if you know it",
                insight.tag, insight.learn
            )),
            _ => Ok(()),
        }
    }
}

fn advice(refusal: &Refusal) -> String {
    let next = match refusal.kind {
        Kind::Unauthorized => " Connect again with /connect.",
        Kind::TooLong => " Free room with /compact, or start over with /clear.",
        Kind::Overloaded => " The model is busy; try again in a moment.",
        Kind::Network => " Check the connection and send the message again.",
        Kind::Provider => "",
    };
    format!("{refusal}.{next}")
}

fn pump<W: Write>(
    ui: &Ui<W>,
    queue: &mut VecDeque<String>,
    screen: &Screen<W>,
    mode: &AtomicUsize,
    done: &AtomicBool,
) -> Result<(), String> {
    while !done.load(Ordering::SeqCst) {
        let event = lock(ui).poll_event();
        let event = event.inspect_err(|_| screen.cancel(true))?;
        match event {
            Event::Line(text) => {
                queue.push_back(text);
                lock(ui).set_queued(queue.iter().cloned().collect())?;
            }
            Event::Unqueue => {
                queue.pop_back();
            }
            Event::Interrupt => screen.cancel(true),
            Event::CycleMode(chosen) => mode.store(chosen, Ordering::SeqCst),
            Event::Eof | Event::Rewind | Event::Tick => thread::sleep(POLL),
        }
    }
    Ok(())
}
