use super::{App, POLL};
use crate::screen::{Screen, Ui, lock};
use harness::{Insight, Outcome, Session};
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
        let interactive = self.interactive;
        let mut later = Later::default();
        self.run(|session| {
            let first = session.messages().is_empty();
            let outcome = session.send(text, extra)?;
            if interactive && !outcome.cancelled {
                later = afterwards(session, first);
            }
            Ok(outcome)
        })?;
        if let Some(insight) = later.insight {
            self.screen.notice(&format!(
                "{} · {}  /learn reads more, /learn known if you know it",
                insight.tag, insight.learn
            ))?;
        }
        match later.next {
            Some(next) => lock(&self.ui).suggest(&next),
            None => Ok(()),
        }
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

#[derive(Default)]
struct Later {
    insight: Option<Insight>,
    next: Option<String>,
}

fn afterwards(session: &mut Session, first: bool) -> Later {
    if first {
        let _ = session.name(None);
    }
    let asked = session.messages().iter().filter(|message| {
        let mut blocks = message.blocks.iter();
        message.role == Role::User && blocks.any(|block| matches!(block, Block::Text(_)))
    });
    let due = asked.count().is_multiple_of(INSIGHT_EVERY);
    let insight = (session.insightful() && due)
        .then(|| session.insight().ok().flatten())
        .flatten();
    let next = session
        .suggesting()
        .then(|| session.suggest().ok().flatten())
        .flatten();
    Later { insight, next }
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
