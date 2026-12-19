use crate::workflow::dispatch::{Dispatched, dispatch, listens};
use crate::workflow::host::Host;
use crate::workflow::journal::{Appended, append_first, append_late, last, stamp};
use crate::workflow::notes;
use crate::workflow::trace::Spanned;
use runtime::workflow::{Change, decide};
use sdk::workflow::{Definition, Entry, Event, HookCtx, Outcome, SpanRef, hook};

const MOST_ROUNDS: usize = 100_000;

pub(crate) struct Point<'p> {
    pub(crate) node: Option<&'p str>,
    pub(crate) visit: u32,
    pub(crate) attempt: u32,
    pub(crate) span: &'p str,
}

pub(crate) const RUN: Point<'static> = Point {
    node: None,
    visit: 0,
    attempt: 0,
    span: "",
};

pub(crate) struct Flow<'a> {
    pub(crate) host: &'a Host<'a>,
    pub(crate) def: &'a Definition,
    pub(crate) run: String,
    pub(crate) depth: u32,
    pub(crate) span: Option<Spanned<'a>>,
    pub(crate) ended: bool,
    pub(crate) wakes: Vec<i64>,
}

impl<'a> Flow<'a> {
    pub(crate) fn new(
        host: &'a Host<'a>,
        def: &'a Definition,
        run: &str,
        depth: u32,
        mut span: Option<Spanned<'a>>,
    ) -> Self {
        if let Some(span) = &mut span {
            span.workflow = def.name.clone();
            span.version = def.version;
        }
        Flow {
            host,
            def,
            run: run.to_string(),
            depth,
            span,
            ended: false,
            wakes: Vec::new(),
        }
    }

    pub(crate) fn note(&self, note: &str) {
        self.host.notes.note(&self.run, note);
    }

    pub(crate) fn fire(
        &self,
        name: &str,
        at: &Point,
        event: impl FnOnce() -> hook::Event,
    ) -> Option<Dispatched> {
        if !listens(self.host.hooks, name, at.node) {
            return None;
        }
        let (trace, run_span) = self
            .span
            .as_ref()
            .map_or(("", ""), |span| (span.trace.as_str(), span.id.as_str()));
        let ctx = HookCtx {
            run: &self.run,
            workflow: &self.def.name,
            version: self.def.version,
            node: at.node,
            visit: at.visit,
            attempt: at.attempt,
            span: SpanRef {
                trace,
                id: if at.span.is_empty() {
                    run_span
                } else {
                    at.span
                },
                tracer: self.span.as_ref().and(self.host.tracer),
            },
        };
        let dispatched = dispatch(self.host.hooks, &ctx, event());
        for note in &dispatched.notes {
            self.note(note);
        }
        Some(dispatched)
    }

    pub(crate) fn advance(&mut self) -> Result<Outcome, String> {
        for _ in 0..MOST_ROUNDS {
            if let Some(outcome) = self.round()? {
                return Ok(outcome);
            }
        }
        Err(notes::endless(&self.run))
    }

    fn round(&mut self) -> Result<Option<Outcome>, String> {
        let entries = self.host.journal.read(&self.run)?;
        let now = self.host.clock.now_ms();
        let decision = decide(self.def, &self.run, &entries, now)?;
        self.wakes.clear();
        let mut end = last(&entries);
        if !decision.record.is_empty() {
            let recorded = stamp(decision.record.clone(), end, now);
            if let Appended::Moved = append_first(self.host.journal, &self.run, end, &recorded)? {
                return Ok(None);
            }
            end = last(&recorded);
            self.ended |= recorded.iter().any(|entry| entry.event.ends());
            self.transitions(&recorded, decision.changes.clone());
        }
        let (starts, tasks) = self.starts(&decision, now)?;
        let mut moved = !starts.is_empty();
        if moved {
            let stamped = stamp(starts, end, now);
            if let Appended::Moved = append_first(self.host.journal, &self.run, end, &stamped)? {
                return Ok(None);
            }
            end = last(&stamped);
        }
        let results = self.results(&decision, tasks)?;
        if !results.is_empty() {
            let at = self.host.clock.now_ms();
            append_late(self.host.journal, self.def, &self.run, end, &results, at)?;
            moved = true;
        }
        Ok(if moved { None } else { decision.outcome })
    }

    fn transitions(&mut self, recorded: &[Entry], changes: Vec<Change>) {
        let listened = listens(self.host.hooks, "Transition", None);
        if self.span.is_none() && !listened {
            return;
        }
        let moves = recorded.iter().filter_map(|entry| match &entry.event {
            Event::Transitioned { from, to } => Some((entry.at, from, to)),
            _ => None,
        });
        for ((at, from, to), change) in moves.zip(changes) {
            let diff = change.diff;
            if let Some(span) = &mut self.span {
                span.mark(at, from, to, &diff);
            }
            self.fire("Transition", &RUN, || hook::Event::Transition {
                from: from.clone(),
                to: to.clone(),
                diff,
            });
        }
    }
}
