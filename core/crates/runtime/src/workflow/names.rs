use sdk::workflow::idempotency::key;
use sdk::workflow::{Failure, Policy};

pub(crate) const TIMEOUT: &str = "timeout";
pub(crate) const DEADLOCK: &str = "deadlock";
pub(crate) const LIMIT: &str = "max_transitions";

pub(crate) fn retry_timer(node: &str, visit: u32, failed: u32) -> String {
    format!("retry:{visit}:{failed}:{node}")
}

pub(crate) fn undo_timer(node: &str, visit: u32, failed: u32) -> String {
    format!("undo:{visit}:{failed}:{node}")
}

pub(crate) fn sleep_timer(node: &str, visit: u32) -> String {
    format!("sleep:{visit}:{node}")
}

pub(crate) fn timeout_timer(node: &str, visit: u32) -> String {
    format!("timeout:{visit}:{node}")
}

pub(crate) fn child_run(run: &str, node: &str, visit: u32) -> String {
    format!("{run}/{node}.{visit}")
}

pub(crate) fn undo_key(run: &str, node: &str, undo: &str, visit: u32, attempt: u32) -> String {
    key(run, &format!("{node}/undo/{undo}"), visit, attempt)
}

pub(crate) fn overdue(policy: &Policy, first: Option<i64>, at: i64) -> bool {
    match (first, policy.schedule_to_close) {
        (Some(first), Some(limit)) => at >= first.saturating_add_unsigned(limit),
        _ => false,
    }
}

pub(crate) fn overrun(policy: &Policy, last: Option<&Failure>) -> Failure {
    let limit = policy.schedule_to_close.unwrap_or_default();
    let last = last.map_or_else(|| "nothing".to_string(), |last| last.message.clone());
    Failure {
        message: format!(
            "it ran out of its schedule_to_close of {limit} ms; its last attempt failed with: {last}"
        ),
        fatal: true,
        kind: TIMEOUT.to_string(),
    }
}

pub(crate) fn settle(
    policy: &Policy,
    failure: &Failure,
    attempt: u32,
    first: Option<i64>,
    at: i64,
) -> Option<Failure> {
    if failure.fatal || !policy.retry.allows(attempt) {
        return Some(failure.clone());
    }
    if overdue(policy, first, at) {
        return Some(overrun(policy, Some(failure)));
    }
    None
}

#[cfg(test)]
mod tests;
