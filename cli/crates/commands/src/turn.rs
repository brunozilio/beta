use crate::app::App;
use crate::console::Tone;
use crate::side::{Insight, Insights};
use harness::{Outcome, Session};
use sdk::ports::Clock;
use sdk::{Block, Kind, Refusal, Role};
use words::tr;

impl<'a> App<'a> {
    pub fn turn(&mut self, text: &str, extra: Option<&str>) -> Result<(), String> {
        match self.once(text, extra) {
            Ok(false) => self.asked(),
            ended => {
                self.commands.take();
                ended.map(|_| ())
            }
        }
    }

    pub(crate) fn once(&mut self, text: &str, extra: Option<&str>) -> Result<bool, String> {
        let interactive = self.interactive;
        let headless = self.remote.headless();
        let mut later = Later::default();
        let (mut finished, mut first) = (false, false);
        let mut tally = None;
        let mut cancelled = false;
        let host = self.host;
        let saved = self.kept();
        let pictures = self.console.pictures();
        let kept = crate::pasted::keep(host.lent.files, &host.root, host.clock.now_ms(), pictures);
        let told = match (extra, kept.note.as_deref()) {
            (Some(extra), Some(note)) => Some(format!("{extra}\n\n{note}")),
            (extra, note) => extra.or(note).map(str::to_string),
        };
        self.run(|session| {
            first = session.messages().is_empty();
            let (outcome, said) = timed(session, host.clock, |session| {
                session.send_with(text, told.as_deref(), kept.images)
            })?;
            tally = said;
            cancelled = outcome.cancelled;
            finished = interactive && !outcome.cancelled;
            if !finished && headless && first {
                let _ = crate::side::name(session, &saved, &host.root);
            }
            Ok(outcome)
        })?;
        self.tally(tally.as_deref())?;
        if finished {
            crate::views::lsp::offer(self)?;
            let mut insights = std::mem::take(&mut self.insights);
            let shelled = self.shelled.untold();
            let ran = self.run(|session| {
                later = afterwards(
                    session,
                    (&saved, &shelled, &host.root),
                    &mut insights,
                    first,
                );
                Ok(Outcome::default())
            });
            self.insights = insights;
            ran?;
        }
        if let Some(insight) = later.insight {
            self.console.brief(&tr!(
                "{} · {} · /learn reads more",
                words::translate(&insight.tag),
                insight.learn
            ))?;
        }
        if let Some(next) = later.next {
            self.console.suggest(&next)?;
        }
        Ok(cancelled)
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
        let mut tally = None;
        let clock = self.host.clock;
        self.run(|session| {
            let woken = |session: &mut Session| session.wake(builtin::prompts::WOKEN);
            let (outcome, said) = timed(session, clock, woken)?;
            tally = said;
            Ok(outcome)
        })?;
        self.tally(tally.as_deref())
    }

    fn tally(&self, line: Option<&str>) -> Result<(), String> {
        match line.filter(|_| self.interactive) {
            Some(line) => {
                let said = self.console.tone(Tone::Dim, line);
                self.console.print(&format!("  {said}"))
            }
            None => Ok(()),
        }
    }

    pub fn aside(&mut self, question: &str) -> Result<(), String> {
        let front = self.host.front;
        self.run(|session| crate::side::aside(session, front, question))
    }

    fn run(
        &mut self,
        work: impl FnOnce(&mut Session<'a>) -> Result<Outcome, Refusal>,
    ) -> Result<(), String> {
        let (console, session) = (self.console, &mut self.session);
        let glance = session.glance();
        let mut work = Some(work);
        let mut result = None;
        self.remote.busy(true);
        let seen = (&glance, &self.mode, self.host.home.as_str());
        let worked = crate::app::busy(console, seen, &mut || {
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
    insight: Option<Insight>,
    next: Option<String>,
}

fn afterwards(
    session: &mut Session,
    (saved, shelled, root): (&builtin::store::JsonFiles, &[String], &str),
    insights: &mut Insights,
    first: bool,
) -> Later {
    if first {
        let _ = crate::side::name(session, saved, root);
    }
    let asked = session.messages().iter().filter(|message| {
        let mut blocks = message.blocks.iter();
        message.role == Role::User && blocks.any(|block| matches!(block, Block::Text(_)))
    });
    let due = asked.count().is_multiple_of(INSIGHT_EVERY);
    let insight = (crate::switches::on(session, crate::switches::INSIGHTS) && due)
        .then(|| insights.ask(session).ok().flatten())
        .flatten();
    let next = crate::switches::on(session, crate::switches::SUGGEST)
        .then(|| crate::side::suggest(session, shelled).ok().flatten())
        .flatten();
    Later { insight, next }
}

fn timed<'a>(
    session: &mut Session<'a>,
    clock: &dyn Clock,
    work: impl FnOnce(&mut Session<'a>) -> Result<Outcome, Refusal>,
) -> Result<(Outcome, Option<String>), Refusal> {
    let from = session.calls();
    let begun = clock.now_ms();
    let outcome = work(session)?;
    let elapsed = u64::try_from(clock.now_ms().saturating_sub(begun)).unwrap_or(0);
    let said = crate::tally::line(&session.spent_since(from), elapsed);
    Ok((outcome, said))
}

fn advice(refusal: &Refusal) -> String {
    let next = match refusal.kind {
        Kind::Unauthorized => tr!("Connect again with /provider."),
        Kind::TooLong => tr!("Free room with /compact, or start over with /clear."),
        Kind::Overloaded => tr!("The model is busy; try again in a moment."),
        Kind::Network => tr!("Check the connection and send the message again."),
        Kind::Provider => return format!("{refusal}."),
    };
    format!("{refusal}. {next}")
}
