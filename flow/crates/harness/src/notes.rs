pub const BLOCKED: &str = "blocked";
pub const BREAKER: &str = "breaker";
pub const TIMEOUT: &str = "timeout";
pub const CANCELLED: &str = "cancelled";
pub const DEPTH: &str = "depth";
pub const ABANDONED: &str = "the parent run no longer waits for this child";

pub fn hook_failed(event: &str, hook: &str, error: &str) -> String {
    format!("the {event} hook {hook} failed: {error}")
}

pub fn update_ignored(event: &str, hook: &str) -> String {
    format!("the {event} hook {hook} answered an update that {event} does not take; it was ignored")
}

pub fn export_failed(error: &str) -> String {
    format!("the run's telemetry was dropped: {error}")
}

pub fn tally_lost(key: &str, error: &str) -> String {
    format!(
        "the breaker {key} could not be read or saved: {error}; its count may lag until the store answers"
    )
}

pub fn breaker_open(key: &str, until: i64) -> String {
    format!(
        "the breaker {key} is open after too many failures in a row; it lets attempts through again at {until}"
    )
}

pub fn timed_out(ms: u64) -> String {
    format!("the attempt did not answer within {ms} ms and was cancelled")
}

pub fn panicked(node: &str) -> String {
    format!("the step {node} stopped without an answer; make it return a value or a failure")
}

pub fn child_cancelled(run: &str) -> String {
    format!("the child run {run} was cancelled")
}

pub fn too_deep(run: &str, depth: u32) -> String {
    format!(
        "the child run {run} would nest deeper than {depth} runs; make the workflows call each other less deeply"
    )
}

pub fn not_started(run: &str) -> String {
    format!("the run {run} has not started; start it first")
}

pub fn corrupt(run: &str) -> String {
    format!(
        "the journal of {run} does not begin with WorkflowStarted; it is corrupt, so restore it or start another run"
    )
}

pub fn unregistered(name: &str, version: u32) -> String {
    format!(
        "{name} version {version} is not registered; register {name} version {version} and call again"
    )
}

pub fn unknown(name: &str) -> String {
    format!("no version of {name} is registered; register the workflow first")
}

pub fn taken(run: &str, name: &str, version: u32) -> String {
    format!(
        "the run {run} already holds a run of {name} version {version} with another start; start another run id, or resume this one"
    )
}

pub fn refused(reason: &str) -> String {
    format!("the run was not started: {reason}")
}

pub fn busy(run: &str) -> String {
    format!(
        "the run {run} is being carried on by another call; wait for that call's answer, then start it again to read where it stands"
    )
}

pub fn aborted() -> String {
    "the run was cancelled while the attempt ran; its answer is ignored".to_string()
}

pub fn advanced(run: &str) -> String {
    format!(
        "another worker advanced the run {run} at the same time; let it finish, or resume the run again"
    )
}

pub fn endless(run: &str) -> String {
    format!(
        "the run {run} kept moving without parking or ending; check the journal, which must keep what is appended"
    )
}

pub fn parent_lost(child: &str, error: &str) -> String {
    format!(
        "the child run {child} ended, but its parent could not be carried on: {error}; resume the parent run"
    )
}
