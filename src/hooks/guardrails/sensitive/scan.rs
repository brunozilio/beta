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
mod tests {
    use super::credential;

    fn label(text: &str) -> Option<&'static str> {
        credential(text).map(|found| found.label)
    }

    #[test]
    fn tokens_with_a_known_prefix_and_a_random_body_are_found() {
        let cases = [
            (
                "aws_access_key_id = AKIA2E0A8F3B244C9986",
                "AWS access key id",
            ),
            (
                "GITHUB_TOKEN=ghp_7Kq2mZ9xV4bN1cR8tY3wE6uI0oP5aS2dF7gH",
                "GitHub token",
            ),
            (
                "key: sk-ant-api03-9fK2mQ7vX1zR4tB8nL6wY3",
                "Anthropic API key",
            ),
            ("Bearer xoxb-1234-5678-9aBcDeFgHiJk", "Slack token"),
            ("stripe sk_live_51Hq8ZkL2m9Xv4Rt7", "Stripe live key"),
        ];
        for (text, expected) in cases {
            assert_eq!(label(text), Some(expected), "{text}");
        }
    }

    #[test]
    fn test_credentials_and_placeholders_are_not_credentials() {
        for text in [
            "docker run -e POSTGRES_USER=postgres -e POSTGRES_PASSWORD=123 postgres",
            "postgres://postgres:123@localhost:5432/app",
            "AKIAIOSFODNN7EXAMPLE",
            "ghp_xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx",
            "sk_test_51Hq8ZkL2m9Xv4Rt7aB",
            "GITHUB_TOKEN=ghp_YOUR_TOKEN_HERE_1234567890abcdefghij",
            "ghp_111111111111111111111111111111111111",
            "-----BEGIN PRIVATE KEY-----\n...\n-----END PRIVATE KEY-----",
        ] {
            assert_eq!(label(text), None, "{text}");
        }
    }

    #[test]
    fn ordinary_text_with_similar_words_passes() {
        for text in [
            "commit 3f9a2b7c1d8e4f6a0b5c9d2e7f1a3b8c4d6e0f2a",
            "id 550e8400-e29b-41d4-a716-446655440000",
            "use the AKIA prefix to tell an access key",
            "run hf_transfer before the download",
            "the sk-learn style of naming",
        ] {
            assert_eq!(label(text), None, "{text}");
        }
    }

    #[test]
    fn a_private_key_block_is_found_and_shown_by_its_header_only() {
        let text = "-----BEGIN OPENSSH PRIVATE KEY-----\nb3BlbnNzaC1rZXktdjEAAAAABG5vbmUAAAAEbm9uZQAAAAAAAAABAAAAMwAAAAtzc2gtZW\n-----END OPENSSH PRIVATE KEY-----";
        let found = credential(text).unwrap();
        assert_eq!(found.label, "private key");
        assert_eq!(found.shown, "-----BEGIN OPENSSH PRIVATE KEY-----");
    }

    #[test]
    fn the_shown_form_keeps_only_the_prefix_and_the_length() {
        let found = credential("ghp_7Kq2mZ9xV4bN1cR8tY3wE6uI0oP5aS2dF7gH").unwrap();
        assert_eq!(found.shown, "ghp_… (40 characters)");
    }
}
