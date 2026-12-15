use super::common::header;
use super::denied::{at, until};
use sdk::{Kind, Refusal, Refused};

const STATUS: &str = "anthropic-ratelimit-unified-status";
const RESET: &str = "anthropic-ratelimit-unified-reset";
const REJECTED: &str = "rejected";

pub fn spent(refused: &Refused, mut found: Refusal) -> Refusal {
    let rejected =
        header(refused.headers, STATUS).is_some_and(|said| said.eq_ignore_ascii_case(REJECTED));
    if refused.status != 429 || !rejected || found.kind != Kind::Overloaded {
        return found;
    }
    let when = header(refused.headers, RESET)
        .and_then(|seconds| seconds.parse().ok())
        .and_then(at);
    found.kind = Kind::Provider;
    found.message = until(&found.message, when);
    found
}

#[cfg(test)]
mod tests;
