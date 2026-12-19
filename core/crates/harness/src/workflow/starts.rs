use crate::workflow::flow::{Flow, Point};
use crate::workflow::notes;
use crate::workflow::trace::{Attempt, span_id};
use json::Value;
use runtime::workflow::{ChildRun, Command, Decision, StepRun, UndoRun};
use sdk::workflow::{Breaker, Event, Failure, Kind, hook};

pub(crate) enum Task<'d> {
    Step {
        step: &'d StepRun,
        input: Value,
        breaker: Option<Breaker>,
        span: String,
    },
    Undo {
        undo: &'d UndoRun,
        span: String,
    },
    Child(&'d ChildRun),
    Cancel(&'d str),
}

enum Admission {
    Run(Value),
    Refused(Value, Failure),
}

impl Flow<'_> {
    pub(crate) fn starts<'d>(
        &self,
        decision: &'d Decision,
        now: i64,
    ) -> Result<(Vec<Event>, Vec<Task<'d>>), String> {
        let mut events = Vec::new();
        let mut tasks = Vec::new();
        for command in &decision.commands {
            match command {
                Command::RunStep(step) if step.scheduled => {
                    tasks.push(self.step_task(step, step.input.clone(), self.step_span()));
                }
                Command::RunStep(step) => {
                    let span = self.step_span();
                    match self.admit(step, &decision.state, now, &span)? {
                        Admission::Run(input) => {
                            events.push(step.schedule(input.clone()));
                            tasks.push(self.step_task(step, input, span));
                        }
                        Admission::Refused(input, failure) => {
                            self.refused(step, span, now, &failure);
                            events.push(step.schedule(input));
                            events.push(step.finish(Err(failure)));
                        }
                    }
                }
                Command::Compensate(undo) => {
                    if !undo.scheduled {
                        events.push(undo.schedule());
                    }
                    let span = self.step_span();
                    tasks.push(Task::Undo { undo, span });
                }
                Command::ScheduleRetry(backoff) => {
                    events.push(backoff.schedule(self.host.random.fraction(), now));
                }
                Command::StartChild(child) => {
                    events.push(child.start());
                    tasks.push(Task::Child(child));
                }
                Command::AwaitChild(child) => tasks.push(Task::Child(child)),
                Command::CancelChild { run } => tasks.push(Task::Cancel(run)),
            }
        }
        Ok((events, tasks))
    }

    fn step_task<'d>(&self, step: &'d StepRun, input: Value, span: String) -> Task<'d> {
        Task::Step {
            step,
            input,
            breaker: self.breaker(&step.node),
            span,
        }
    }

    pub(crate) fn step_span(&self) -> String {
        match &self.span {
            Some(_) => span_id(self.host.random),
            None => String::new(),
        }
    }

    pub(crate) fn breaker(&self, node: &str) -> Option<Breaker> {
        match &self.def.node(node)?.kind {
            Kind::Step { policy, .. } => policy.breaker.clone(),
            _ => None,
        }
    }

    fn admit(
        &self,
        step: &StepRun,
        state: &Value,
        now: i64,
        span: &str,
    ) -> Result<Admission, String> {
        if let Some(breaker) = self.breaker(&step.node) {
            let tally = self.host.breakers.get(&breaker.key)?;
            if !breaker.admits(&tally, now) {
                let until = tally
                    .opened
                    .unwrap_or(now)
                    .saturating_add_unsigned(breaker.cooldown);
                let failure =
                    Failure::of_kind(notes::BREAKER, notes::breaker_open(&breaker.key, until));
                return Ok(Admission::Refused(step.input.clone(), failure));
            }
        }
        let at = Point {
            node: Some(&step.node),
            visit: step.visit,
            attempt: step.attempt,
            span,
        };
        let fired = self.fire("PreStep", &at, || hook::Event::PreStep {
            input: step.input.clone(),
            state: state.clone(),
        });
        let Some(dispatched) = fired else {
            return Ok(Admission::Run(step.input.clone()));
        };
        let block = dispatched.block.clone();
        let input = dispatched.value().unwrap_or_else(|| step.input.clone());
        Ok(match block {
            Some(reason) => Admission::Refused(input, Failure::of_kind(notes::BLOCKED, reason)),
            None => Admission::Run(input),
        })
    }

    fn refused(&self, step: &StepRun, span: String, now: i64, failure: &Failure) {
        let Some(spanned) = &self.span else {
            return;
        };
        let attempt = Attempt {
            id: span,
            node: &step.node,
            visit: step.visit,
            attempt: step.attempt,
            key: &step.key,
            start: now,
            end: now,
        };
        spanned.step(&self.run, attempt, Err(failure));
    }
}
