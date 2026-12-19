use crate::workflow::notes;
use json::Value;
use sdk::workflow::{Clock, Failure, StepCall, Steps};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::thread;
use std::time::Duration;

const POLL: Duration = Duration::from_millis(5);

pub(crate) struct Answer {
    pub(crate) result: Result<Value, Failure>,
    pub(crate) end: i64,
}

pub(crate) type Aborted<'a> = &'a dyn Fn(usize) -> bool;

pub(crate) struct Watch<'a> {
    steps: &'a dyn Steps,
    clock: &'a dyn Clock,
    calls: &'a [StepCall],
    aborted: Aborted<'a>,
    started: i64,
}

pub(crate) fn execute(
    steps: &dyn Steps,
    clock: &dyn Clock,
    calls: &[StepCall],
    aborted: Aborted,
) -> Vec<Answer> {
    if calls.is_empty() {
        return Vec::new();
    }
    thread::scope(|scope| {
        let watch = Watch {
            steps,
            clock,
            calls,
            aborted,
            started: clock.now_ms(),
        };
        let (sender, receiver) = mpsc::channel();
        for (index, call) in calls.iter().enumerate() {
            let sender = sender.clone();
            scope.spawn(move || {
                let _ = sender.send((index, guarded(steps, call)));
            });
        }
        drop(sender);
        gather(&watch, &receiver)
    })
}

fn guarded(steps: &dyn Steps, call: &StepCall) -> Result<Value, Failure> {
    let answered = catch_unwind(AssertUnwindSafe(|| steps.run(call)));
    answered.unwrap_or_else(|_| Err(Failure::new(notes::panicked(&call.node))))
}

type Answered = (usize, Result<Value, Failure>);

fn gather(watch: &Watch, receiver: &Receiver<Answered>) -> Vec<Answer> {
    let (clock, calls) = (watch.clock, watch.calls);
    let mut answers: Vec<Option<Answer>> = calls.iter().map(|_| None).collect();
    while answers.iter().any(Option::is_none) {
        match receiver.recv_timeout(POLL) {
            Ok((index, result)) => {
                if let Some(slot @ None) = answers.get_mut(index) {
                    let end = clock.now_ms();
                    *slot = Some(Answer { result, end });
                }
            }
            Err(RecvTimeoutError::Disconnected) => break,
            Err(RecvTimeoutError::Timeout) => {}
        }
        overdue(watch, &mut answers);
    }
    let answered = answers.into_iter().zip(calls);
    answered
        .map(|(answer, call)| {
            answer.unwrap_or_else(|| Answer {
                result: Err(Failure::new(notes::panicked(&call.node))),
                end: clock.now_ms(),
            })
        })
        .collect()
}

fn overdue(watch: &Watch, answers: &mut [Option<Answer>]) {
    let now = watch.clock.now_ms();
    let open = watch.calls.iter().zip(answers.iter_mut()).enumerate();
    for (index, (call, slot)) in open.filter(|(_, (_, slot))| slot.is_none()) {
        let timed_out = call
            .timeout
            .filter(|limit| now >= watch.started.saturating_add_unsigned(*limit));
        let failure = match timed_out {
            Some(limit) => Failure::of_kind(notes::TIMEOUT, notes::timed_out(limit)),
            None if (watch.aborted)(index) => Failure::of_kind(notes::CANCELLED, notes::aborted()),
            None => continue,
        };
        watch.steps.cancel(call, &failure);
        *slot = Some(Answer {
            result: Err(failure),
            end: now,
        });
    }
}

#[cfg(test)]
mod tests;
