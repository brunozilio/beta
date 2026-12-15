use crate::notes;
use json::Value;
use sdk::{Clock, Failure, StepCall, Steps};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::thread;
use std::time::Duration;

const POLL: Duration = Duration::from_millis(5);

pub(crate) struct Answer {
    pub(crate) result: Result<Value, Failure>,
    pub(crate) end: i64,
}

pub(crate) fn execute(steps: &dyn Steps, clock: &dyn Clock, calls: &[StepCall]) -> Vec<Answer> {
    match calls {
        [] => Vec::new(),
        [call] if call.timeout.is_none() => vec![Answer {
            result: guarded(steps, call),
            end: clock.now_ms(),
        }],
        _ => thread::scope(|scope| {
            let started = clock.now_ms();
            let (sender, receiver) = mpsc::channel();
            for (index, call) in calls.iter().enumerate() {
                let sender = sender.clone();
                scope.spawn(move || {
                    let _ = sender.send((index, guarded(steps, call)));
                });
            }
            drop(sender);
            gather(steps, clock, calls, started, &receiver)
        }),
    }
}

fn guarded(steps: &dyn Steps, call: &StepCall) -> Result<Value, Failure> {
    let answered = catch_unwind(AssertUnwindSafe(|| steps.run(call)));
    answered.unwrap_or_else(|_| Err(Failure::new(notes::panicked(&call.node))))
}

type Answered = (usize, Result<Value, Failure>);

fn gather(
    steps: &dyn Steps,
    clock: &dyn Clock,
    calls: &[StepCall],
    started: i64,
    receiver: &Receiver<Answered>,
) -> Vec<Answer> {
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
        overdue(steps, clock, calls, started, &mut answers);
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

fn overdue(
    steps: &dyn Steps,
    clock: &dyn Clock,
    calls: &[StepCall],
    started: i64,
    answers: &mut [Option<Answer>],
) {
    let now = clock.now_ms();
    for (call, slot) in calls.iter().zip(answers.iter_mut()) {
        let Some(limit) = call.timeout else {
            continue;
        };
        if slot.is_none() && now >= started.saturating_add_unsigned(limit) {
            steps.cancel(call);
            let failure = Failure::of_kind(notes::TIMEOUT, notes::timed_out(limit));
            *slot = Some(Answer {
                result: Err(failure),
                end: now,
            });
        }
    }
}

#[cfg(test)]
mod tests;
