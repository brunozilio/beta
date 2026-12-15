use crate::flow::{Flow, RUN};
use crate::host::Host;
use crate::journal::{append_first, append_late, last, stamp};
use crate::notes;
use crate::trace::{Parent, Spanned};
use json::Value;
use sdk::{Definition, Entry, Event, Outcome, hook};

pub(crate) enum Call {
    Start {
        workflow: String,
        version: Option<u32>,
        input: Value,
    },
    Child {
        workflow: String,
        version: u32,
        input: Value,
    },
    Resume,
    Signal {
        name: String,
        payload: Value,
    },
    Cancel {
        reason: Option<String>,
    },
}

impl Call {
    fn name(&self) -> &'static str {
        match self {
            Call::Start { .. } | Call::Child { .. } => "start",
            Call::Resume => "resume",
            Call::Signal { .. } => "signal",
            Call::Cancel { .. } => "cancel",
        }
    }
}

pub(crate) fn call(
    host: &Host,
    run: &str,
    call: Call,
    depth: u32,
    parent: Option<&Parent>,
) -> Result<Outcome, String> {
    let span = host
        .tracer
        .map(|tracer| Spanned::open(tracer, host.random, host.clock, call.name(), parent));
    let (result, span) = carry(host, run, call, depth, span);
    if let Some(span) = span {
        span.close(run, host.clock.now_ms(), &result);
    }
    if depth == 0
        && let Some(tracer) = host.tracer
        && let Err(error) = tracer.export()
    {
        host.notes.note(run, &notes::export_failed(&error));
    }
    result
}

fn carry<'a>(
    host: &'a Host<'a>,
    run: &str,
    call: Call,
    depth: u32,
    span: Option<Spanned<'a>>,
) -> (Result<Outcome, String>, Option<Spanned<'a>>) {
    let found = host.journal.read(run).and_then(|entries| {
        let def = definition(host, run, &call, &entries)?;
        Ok((def, entries))
    });
    let (def, entries) = match found {
        Ok(found) => found,
        Err(error) => return (Err(error), span),
    };
    let mut flow = Flow::new(host, def, run, depth, span);
    let result = flow
        .enter(call, &entries)
        .and_then(|()| flow.advance())
        .map(|outcome| flow.finish(outcome));
    (result, flow.span)
}

pub(crate) fn definition<'a>(
    host: &Host<'a>,
    run: &str,
    call: &Call,
    entries: &[Entry],
) -> Result<&'a Definition, String> {
    let definitions = host.definitions;
    let registered = |name: &str, version: u32| {
        definitions
            .get(name, version)
            .ok_or_else(|| notes::unregistered(name, version))
    };
    match (entries.first(), call) {
        (Some(entry), _) => match &entry.event {
            Event::WorkflowStarted { name, version, .. } => registered(name, *version),
            _ => Err(notes::corrupt(run)),
        },
        (
            None,
            Call::Start {
                workflow,
                version: Some(version),
                ..
            },
        )
        | (
            None,
            Call::Child {
                workflow, version, ..
            },
        ) => registered(workflow, *version),
        (None, Call::Start { workflow, .. }) => definitions
            .latest(workflow)
            .ok_or_else(|| notes::unknown(workflow)),
        (None, _) => Err(notes::not_started(run)),
    }
}

impl Flow<'_> {
    fn enter(&mut self, call: Call, entries: &[Entry]) -> Result<(), String> {
        let Some(Entry {
            event: Event::WorkflowStarted { input: held, .. },
            ..
        }) = entries.first()
        else {
            return match call {
                Call::Start { input, .. } | Call::Child { input, .. } => self.begin(input),
                _ => Err(notes::not_started(&self.run)),
            };
        };
        let same = match &call {
            Call::Start {
                version,
                input,
                workflow,
            } => {
                *workflow == self.def.name
                    && version.is_none_or(|version| version == self.def.version)
                    && input == held
            }
            Call::Child {
                workflow, version, ..
            } => *workflow == self.def.name && *version == self.def.version,
            _ => true,
        };
        if !same {
            return Err(notes::taken(&self.run, &self.def.name, self.def.version));
        }
        let now = self.host.clock.now_ms();
        self.fire("Resumed", &RUN, || hook::Event::Resumed { at: now });
        match outside(call, entries) {
            Some(event) => {
                let (journal, def) = (self.host.journal, self.def);
                append_late(journal, def, &self.run, last(entries), &[event], now).map(|_| ())
            }
            None => Ok(()),
        }
    }

    fn begin(&mut self, input: Value) -> Result<(), String> {
        let fired = self.fire("RunStart", &RUN, || hook::Event::RunStart {
            input: input.clone(),
        });
        let input = match fired {
            Some(dispatched) => {
                if let Some(reason) = &dispatched.block {
                    return Err(notes::refused(reason));
                }
                dispatched.value().unwrap_or(input)
            }
            None => input,
        };
        let started = Event::WorkflowStarted {
            name: self.def.name.clone(),
            version: self.def.version,
            input,
        };
        let entries = stamp(vec![started], 0, self.host.clock.now_ms());
        append_first(self.host.journal, &self.run, 0, &entries)
    }

    fn finish(&mut self, outcome: Outcome) -> Outcome {
        let outcome = match outcome {
            Outcome::Parked { wake, signals } => Outcome::Parked {
                wake: wake.into_iter().chain(self.wakes.iter().copied()).min(),
                signals,
            },
            other => other,
        };
        match &outcome {
            Outcome::Parked { wake, signals } => {
                self.fire("Parked", &RUN, || hook::Event::Parked {
                    wake: *wake,
                    signals: signals.clone(),
                });
            }
            _ if self.ended => {
                self.fire("RunEnd", &RUN, || hook::Event::RunEnd {
                    outcome: outcome.clone(),
                });
            }
            _ => {}
        }
        outcome
    }
}

fn outside(call: Call, entries: &[Entry]) -> Option<Event> {
    if entries.iter().any(|entry| entry.event.ends()) {
        return None;
    }
    match call {
        Call::Signal { name, payload } => Some(Event::SignalReceived { name, payload }),
        Call::Cancel { reason } => {
            let asked = |entry: &Entry| matches!(entry.event, Event::CancelRequested { .. });
            (!entries.iter().any(asked)).then_some(Event::CancelRequested { reason })
        }
        _ => None,
    }
}
