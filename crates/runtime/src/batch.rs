use crate::call::{Call, Ready, block};
use crate::run::{Control, Job};
use json::Value;
use sdk::{Block, Output};
use std::thread;

const STOPPED: &str = "the tool stopped unexpectedly; try the call again on its own";

pub(crate) fn results(job: &Job, calls: &[Call], control: &mut dyn Control) -> Vec<Block> {
    let attempted = outcomes(job, calls, control, false);
    let paired = calls.iter().zip(attempted);
    paired
        .map(|(call, attempted)| block(call, attempted))
        .collect()
}

pub fn single(
    job: &Job,
    id: &str,
    name: &str,
    input: &Value,
    control: &mut dyn Control,
) -> Result<Output, String> {
    let call = Call {
        id: id.to_string(),
        name: name.to_string(),
        input: job.fitted(name, input).unwrap_or_else(|| input.clone()),
    };
    job.attempt(&call, control, false)
}

pub(crate) fn outcomes(
    job: &Job,
    calls: &[Call],
    control: &mut dyn Control,
    whole: bool,
) -> Vec<Result<Output, String>> {
    let together = calls.len() > 1 && calls.iter().all(|call| job.concurrent(call));
    if !together {
        let each = calls.iter();
        return each.map(|call| job.attempt(call, control, whole)).collect();
    }
    let ready: Vec<Result<Ready, String>> = calls
        .iter()
        .map(|call| job.ready(call, control, whole))
        .collect();
    let ran = run_together(job, calls, &ready);
    let finished = calls.iter().zip(ready).zip(ran);
    finished
        .map(|((call, ready), outcome)| {
            ready.and_then(|ready| job.finish(call, &ready, outcome, control))
        })
        .collect()
}

fn run_together(
    job: &Job,
    calls: &[Call],
    ready: &[Result<Ready, String>],
) -> Vec<Result<Output, String>> {
    thread::scope(|scope| {
        let started: Vec<_> = calls
            .iter()
            .zip(ready)
            .map(|(call, ready)| {
                let ready = ready.as_ref().ok()?;
                Some(scope.spawn(move || ready.run(job, call)))
            })
            .collect();
        started
            .into_iter()
            .map(|handle| match handle {
                Some(handle) => handle.join().unwrap_or_else(|_| Err(STOPPED.to_string())),
                None => Err(String::new()),
            })
            .collect()
    })
}

#[cfg(test)]
mod tests;
