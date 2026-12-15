use crate::ai_providers::jv::Jv;
use crate::ai_providers::support::limits::epoch;
use json::Value;
use sdk::Kind;

const HOLDERS: [&str; 9] = [
    "token",
    "authentication",
    "api key",
    "api-key",
    "api_key",
    "apikey",
    "credential",
    "session",
    "signature",
];
const STATES: [&str; 8] = [
    "expired",
    "invalid",
    "revoked",
    "missing",
    "not valid",
    "malformed",
    "incorrect",
    "not found",
];
const PLAIN: [&str; 7] = [
    "unauthenticated",
    "not authenticated",
    "sign in",
    "signed out",
    "log in",
    "logged out",
    "login",
];
const SPENT: [&str; 11] = [
    "usage_limit_reached",
    "usage_not_included",
    "usage_limit_exceeded",
    "insufficient_quota",
    "billing_not_active",
    "credit_balance_exhausted",
    "spend_limit_reached",
    "api_key_spend_limit_exceeded",
    "project_spend_limit_exceeded",
    "organization_spend_limit_exceeded",
    "organization_usage_limit_exceeded",
];
const MINUTE: u64 = 60;
const HOUR: u64 = 60 * MINUTE;
const DAY: u64 = 24 * HOUR;

pub fn credential(reason: &str) -> bool {
    let lower = reason.to_lowercase();
    let among = |words: &[&str]| words.iter().any(|word| lower.contains(word));
    among(&PLAIN) || (among(&HOLDERS) && among(&STATES))
}

pub fn forbidden(reason: &str) -> Kind {
    if reason.trim().is_empty() || credential(reason) {
        Kind::Unauthorized
    } else {
        Kind::Provider
    }
}

pub fn denied(status: u16, reason: &str) -> Option<Kind> {
    match status {
        401 => Some(Kind::Unauthorized),
        403 => Some(forbidden(reason)),
        _ => None,
    }
}

pub fn exhausted(error: &Value) -> bool {
    ["code", "type"]
        .iter()
        .any(|key| SPENT.contains(&error.text(key)))
}

pub fn wait(seconds: u64) -> String {
    let minutes = seconds.div_ceil(MINUTE).max(1) * MINUTE;
    let (days, hours, rest) = (minutes / DAY, minutes % DAY / HOUR, minutes % HOUR / MINUTE);
    let parts = [(days, "d"), (hours, "h"), (rest, "min")];
    let said: Vec<String> = parts
        .iter()
        .filter(|(amount, _)| *amount > 0)
        .map(|(amount, unit)| format!("{amount} {unit}"))
        .collect();
    said.join(" ")
}

pub fn resets(error: &Value) -> Option<String> {
    let whole = |key: &str| {
        error
            .number(key)
            .filter(|found| found.is_finite() && *found > 0.0 && found.fract() == 0.0)
    };
    if let Some(seconds) = whole("resets_in_seconds") {
        return Some(format!("it resets in {}", wait(seconds as u64)));
    }
    at(whole("resets_at")? as i64)
}

pub fn until(message: &str, when: Option<String>) -> String {
    let said = message.trim().trim_end_matches('.');
    match when {
        Some(when) => format!("{said}; {when}"),
        None => said.to_string(),
    }
}

pub fn at(seconds: i64) -> Option<String> {
    Some(format!("it resets at {}", epoch(seconds)?))
}

pub fn spent(message: &str, error: &Value) -> String {
    until(message, resets(error))
}

#[cfg(test)]
mod tests;
