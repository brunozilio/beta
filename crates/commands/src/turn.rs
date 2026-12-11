use crate::app::App;
use harness::{Insight, Outcome, Session};
use sdk::{Block, Kind, Refusal, Role};
use sys::tr;

impl<'a> App<'a> {
    pub fn turn(&mut self, text: &str, extra: Option<&str>) -> Result<(), String> {
        let interactive = self.interactive;
        let headless = self.remote.headless();
        let mut later = Later::default();
        let host = self.host;
        let pictures = self.console.pictures();
        let kept = crate::pasted::keep(host.files, &host.root, host.clock.now_ms(), pictures);
        let told = match (extra, kept.note.as_deref()) {
            (Some(extra), Some(note)) => Some(format!("{extra}\n\n{note}")),
            (extra, note) => extra.or(note).map(str::to_string),
        };
        self.run(|session| {
            let first = session.messages().is_empty();
            let outcome = session.send_with(text, told.as_deref(), kept.images)?;
            if interactive && !outcome.cancelled {
                later = afterwards(session, first);
            } else if headless && first {
                let _ = session.name(None);
            }
            Ok(outcome)
        })?;
        if interactive && later.finished {
            crate::views::lsp::offer(self)?;
        }
        if let Some(insight) = later.insight {
            self.console.brief(&tr!(
                "{} · {} · /learn reads more",
                insight.tag,
                insight.learn
            ))?;
        }
        match later.next {
            Some(next) => self.console.suggest(&next),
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
            tr!("The older conversation was summarized; the latest answer stays as it was.")
        } else {
            tr!("There is nothing to compact yet.")
        };
        self.console.brief(said)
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
        let (console, session) = (self.console, &mut self.session);
        let mut work = Some(work);
        let mut result = None;
        self.remote.busy(true);
        let worked = console.working(&mut || {
            result = work.take().map(|work| work(session));
        });
        self.remote.busy(false);
        self.remote.status(crate::views::remote::status(self));
        worked?;
        match result {
            Some(Ok(outcome)) if outcome.cancelled => self
                .console
                .brief(tr!("Interrupted · What should the agent do instead?")),
            Some(Ok(_)) | None => Ok(()),
            Some(Err(refusal)) => Err(advice(&refusal)),
        }
    }
}

const INSIGHT_EVERY: usize = 3;

#[derive(Default)]
struct Later {
    finished: bool,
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
    Later {
        finished: true,
        insight,
        next,
    }
}

fn advice(refusal: &Refusal) -> String {
    let next = match refusal.kind {
        Kind::Unauthorized => tr!("Connect again with /connect."),
        Kind::TooLong => tr!("Free room with /compact, or start over with /clear."),
        Kind::Overloaded => tr!("The model is busy; try again in a moment."),
        Kind::Network => tr!("Check the connection and send the message again."),
        Kind::Provider => return format!("{refusal}."),
    };
    format!("{refusal}. {next}")
}
