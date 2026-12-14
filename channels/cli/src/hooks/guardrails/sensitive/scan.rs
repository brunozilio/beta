const KINDS: [(&str, &str, usize, Option<usize>); 20] = [
    ("AKIA", "AWS access key id", 16, Some(16)),
    ("ASIA", "AWS temporary access key id", 16, Some(16)),
    ("ghp_", "GitHub token", 36, Some(36)),
    ("gho_", "GitHub token", 36, Some(36)),
    ("ghu_", "GitHub token", 36, Some(36)),
    ("ghs_", "GitHub token", 36, Some(36)),
    ("ghr_", "GitHub token", 36, Some(36)),
    ("github_pat_", "GitHub token", 22, None),
    ("glpat-", "GitLab token", 20, None),
    ("sk-ant-", "Anthropic API key", 20, None),
    ("sk-proj-", "OpenAI API key", 20, None),
    ("xoxb-", "Slack token", 10, None),
    ("xoxp-", "Slack token", 10, None),
    ("xapp-", "Slack token", 10, None),
    ("AIza", "Google API key", 35, Some(35)),
    ("sk_live_", "Stripe live key", 16, None),
    ("rk_live_", "Stripe live key", 16, None),
    ("hf_", "Hugging Face token", 30, None),
    ("npm_", "npm token", 36, Some(36)),
    ("pypi-", "PyPI token", 50, None),
];

const PLACEHOLDERS: [&str; 9] = [
    "example",
    "test",
    "fake",
    "dummy",
    "sample",
    "placeholder",
    "xxxx",
    "your",
    "redacted",
];

const PRIVATE_KEY: &str = "PRIVATE KEY-----";

#[derive(Debug, PartialEq, Eq)]
pub struct Found {
    pub label: &'static str,
    pub shown: String,
    pub value: String,
}

pub fn credential(text: &str) -> Option<Found> {
    credentials(text).into_iter().next()
}

pub fn credentials(text: &str) -> Vec<Found> {
    let mut found: Vec<Found> = text
        .match_indices("-----BEGIN ")
        .filter_map(|(at, _)| private_key(&text[at..]))
        .collect();
    let words = text
        .split(|letter: char| !(letter.is_ascii_alphanumeric() || letter == '_' || letter == '-'));
    found.extend(words.filter_map(token));
    found
}

fn private_key(text: &str) -> Option<Found> {
    let line = text.lines().next().unwrap_or_default();
    let body = text.lines().nth(1).unwrap_or_default().trim();
    if !line.ends_with(PRIVATE_KEY) || body.len() < 40 || placeholder(body) {
        return None;
    }
    let closed = text.find("-----END ").and_then(|at| {
        let after = text[at..].find(PRIVATE_KEY)?;
        Some(at + after + PRIVATE_KEY.len())
    });
    let end = closed.unwrap_or_else(|| text.find(body).map_or(line.len(), |at| at + body.len()));
    Some(Found {
        label: "private key",
        shown: line.to_string(),
        value: text[..end].to_string(),
    })
}

fn token(word: &str) -> Option<Found> {
    KINDS.iter().find_map(|(prefix, label, least, exact)| {
        let body = word.strip_prefix(prefix)?;
        let length = body.chars().count();
        let fits = match exact {
            Some(exact) => length == *exact,
            None => length >= *least,
        };
        (fits && random(body) && !placeholder(word)).then(|| Found {
            label,
            shown: format!("{prefix}… ({} characters)", word.chars().count()),
            value: word.to_string(),
        })
    })
}

fn placeholder(word: &str) -> bool {
    let lower = word.to_ascii_lowercase();
    PLACEHOLDERS.iter().any(|each| lower.contains(each))
}

fn random(body: &str) -> bool {
    let mut seen: Vec<char> = body.chars().collect();
    seen.sort_unstable();
    seen.dedup();
    let letter = body.chars().any(|each| each.is_ascii_alphabetic());
    let digit = body.chars().any(|each| each.is_ascii_digit());
    letter && digit && seen.len() >= 8
}

#[cfg(test)]
mod tests;
