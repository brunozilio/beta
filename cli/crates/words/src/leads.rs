const ASKS: (&str, &str) = ("the ", " guardrail asks: ");
const BLOCKED: (&str, &str) = ("blocked by the ", " guardrail: ");
pub const GUARDS: [(&str, &str); 16] = [
    ("workspace", "protection of the workspace"),
    ("secrets", "protection of credentials"),
    ("links", "protection of linked files"),
    ("sensitive", "protection of sensitive data"),
    ("foreground", "protection from endless commands"),
    ("hooks", "protection of the git hooks"),
    ("failures", "protection from repeated failures"),
    ("retry", "protection from repeated failures"),
    ("loop", "protection from repeated calls"),
    ("cycle", "protection from repeated calls"),
    ("git", "protection of the git folders"),
    ("configuration", "protection of the configuration"),
    ("worktree", "protection of the main code"),
    ("sandbox", "limits of the sandbox"),
    ("review", "protection of the review"),
    ("store", "protection of the program's data"),
];

pub(super) struct Led<'a> {
    pub(super) asks: bool,
    pub(super) lead: &'static str,
    pub(super) guard: &'a str,
    pub(super) reason: &'a str,
}

fn split<'a>(text: &'a str, (before, after): (&str, &str)) -> Option<(&'a str, &'a str)> {
    let (name, reason) = text.strip_prefix(before)?.split_once(after)?;
    let named = !name.is_empty() && !name.contains(char::is_whitespace);
    named.then_some((name, reason))
}

pub(super) fn led(text: &str) -> Option<Led<'_>> {
    let asks = split(text, ASKS).map(|found| ("Needs your answer ({}): {}", found));
    let found = asks.or_else(|| split(text, BLOCKED).map(|found| ("Not done ({}): {}", found)));
    let (lead, (name, reason)) = found?;
    let known = GUARDS.iter().find(|(known, _)| *known == name);
    Some(Led {
        asks: text.starts_with(ASKS.0),
        lead,
        guard: known.map_or(name, |(_, words)| words),
        reason,
    })
}
