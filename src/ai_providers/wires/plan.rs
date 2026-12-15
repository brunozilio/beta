use super::denied::{at, until};
use sdk::{Kind, Refusal, Refused};

const STATUS: &str = "anthropic-ratelimit-unified-status";
const RESET: &str = "anthropic-ratelimit-unified-reset";
const REJECTED: &str = "rejected";

fn header<'a>(refused: &'a Refused, name: &str) -> Option<&'a str> {
    refused
        .headers
        .iter()
        .find(|(found, _)| found.eq_ignore_ascii_case(name))
        .map(|(_, value)| value.trim())
}

pub fn spent(refused: &Refused, mut found: Refusal) -> Refusal {
    let rejected = header(refused, STATUS).is_some_and(|said| said.eq_ignore_ascii_case(REJECTED));
    if refused.status != 429 || !rejected || found.kind != Kind::Overloaded {
        return found;
    }
    let when = header(refused, RESET)
        .and_then(|seconds| seconds.parse().ok())
        .and_then(at);
    found.kind = Kind::Provider;
    found.message = until(&found.message, when);
    found
}

#[cfg(test)]
mod tests;
