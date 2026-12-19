use crate::workflow::execute::{Answer, execute};
use crate::workflow::flow::{Flow, Point};
use crate::workflow::notes;
use crate::workflow::starts::Task;
use crate::workflow::trace::Attempt;
use json::Value;
use runtime::workflow::Decision;
use sdk::workflow::{Breaker, Event, Failure, StepCall, hook};

impl Flow<'_> {
    pub(crate) fn results(
        &mut self,
        decision: &Decision,
        tasks: Vec<Task>,
    ) -> Result<Vec<Event>, String> {
        let calls: Vec<StepCall> = tasks
            .iter()
            .filter_map(|task| self.call(task, &decision.state))
            .collect();
        let forward: Vec<bool> = tasks
            .iter()
            .filter(|task| matches!(task, Task::Step { .. } | Task::Undo { .. }))
            .map(|task| matches!(task, Task::Step { .. }))
            .collect();
        let carrying = self.host.carrying;
        let aborted = |index: usize| {
            let run = calls.get(index).map(|call| call.run.as_str());
            forward.get(index) == Some(&true) && run.is_some_and(|run| carrying.cancelled(run))
        };
        let start = self.host.clock.now_ms();
        let answers = execute(self.host.steps, self.host.clock, &calls, &aborted);
        let mut answers = answers.into_iter();
        let mut events = Vec::new();
        for task in tasks {
            match task {
                Task::Step {
                    step,
                    breaker,
                    span,
                    ..
                } => {
                    let Some(answer) = answers.next() else {
                        continue;
                    };
                    let attempt = Attempt {
                        id: span,
                        node: &step.node,
                        visit: step.visit,
                        attempt: step.attempt,
                        key: &step.key,
                        start,
                        end: answer.end,
                    };
                    events.push(step.finish(self.finished(answer, attempt, breaker.as_ref())));
                }
                Task::Undo { undo, span } => {
                    let Some(answer) = answers.next() else {
                        continue;
                    };
                    let attempt = Attempt {
                        id: span,
                        node: &undo.undo,
                        visit: undo.visit,
                        attempt: undo.attempt,
                        key: &undo.key,
                        start,
                        end: answer.end,
                    };
                    events.push(undo.finish(self.finished(answer, attempt, None)));
                }
                Task::Child(child) => events.extend(self.child(child)?),
                Task::Cancel(run) => self.abandon(run)?,
            }
        }
        Ok(events)
    }

    fn finished(
        &self,
        answer: Answer,
        attempt: Attempt,
        breaker: Option<&Breaker>,
    ) -> Result<Value, Failure> {
        let at = Point {
            node: Some(attempt.node),
            visit: attempt.visit,
            attempt: attempt.attempt,
            span: &attempt.id,
        };
        let result = self.settled(answer.result, &at);
        if let Some(breaker) = breaker {
            self.tally(breaker, result.is_ok(), answer.end);
        }
        if let Some(span) = &self.span {
            span.step(&self.run, attempt, result.as_ref().map(|_| ()));
        }
        result
    }

    fn call(&self, task: &Task, state: &Value) -> Option<StepCall> {
        let (node, visit, attempt, key, input, timeout, span) = match task {
            Task::Step {
                step, input, span, ..
            } => (
                &step.node,
                step.visit,
                step.attempt,
                &step.key,
                input,
                step.timeout,
                span,
            ),
            Task::Undo { undo, span } => (
                &undo.undo,
                undo.visit,
                undo.attempt,
                &undo.key,
                &undo.input,
                undo.timeout,
                span,
            ),
            Task::Child(_) | Task::Cancel(_) => return None,
        };
        Some(StepCall {
            run: self.run.clone(),
            workflow: self.def.name.clone(),
            version: self.def.version,
            node: node.clone(),
            visit,
            attempt,
            key: key.clone(),
            input: input.clone(),
            state: state.clone(),
            timeout,
            trace: self
                .span
                .as_ref()
                .map_or_else(String::new, |spanned| spanned.trace.clone()),
            span: span.clone(),
        })
    }

    fn settled(&self, result: Result<Value, Failure>, at: &Point) -> Result<Value, Failure> {
        match result {
            Ok(output) => {
                let fired = self.fire("PostStep", at, || hook::Event::PostStep {
                    output: output.clone(),
                });
                Ok(fired
                    .and_then(|dispatched| dispatched.value())
                    .unwrap_or(output))
            }
            Err(failure) => {
                let fired = self.fire("StepError", at, || hook::Event::StepError {
                    failure: failure.clone(),
                });
                Err(fired
                    .and_then(|dispatched| dispatched.failure())
                    .unwrap_or(failure))
            }
        }
    }

    fn tally(&self, breaker: &Breaker, succeeded: bool, now: i64) {
        let breakers = self.host.breakers;
        let saved = breakers
            .get(&breaker.key)
            .and_then(|tally| breakers.put(&breaker.key, &breaker.after(&tally, succeeded, now)));
        if let Err(error) = saved {
            self.note(&notes::tally_lost(&breaker.key, &error));
        }
    }
}
