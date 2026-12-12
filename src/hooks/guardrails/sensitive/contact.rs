use super::digits::{mentions, runs};
use super::scan::Found;

const FAKE_DOMAINS: [&str; 8] = [
    "example.",
    ".example",
    ".test",
    ".invalid",
    ".local",
    "localhost",
    "noreply",
    ".agent.",
];

const PHONE_WORDS: [&str; 6] = ["phone", "telefone", "celular", "whatsapp", "fone", "mobile"];

pub fn contact(text: &str) -> Option<Found> {
    contacts(text).into_iter().next()
}

pub fn contacts(text: &str) -> Vec<Found> {
    let mut found = Vec::new();
    for line in text.lines() {
        found.extend(emails(line));
        found.extend(phones(line));
    }
    found
}

fn emails(line: &str) -> Vec<Found> {
    let words = line.split(|letter: char| {
        !(letter.is_ascii_alphanumeric() || matches!(letter, '.' | '_' | '%' | '+' | '-' | '@'))
    });
    words.filter_map(email).collect()
}

fn email(word: &str) -> Option<Found> {
    let word = word.trim_end_matches('.');
    let (user, domain) = word.split_once('@')?;
    let domain = domain.to_lowercase();
    let tld = domain.rsplit('.').next().unwrap_or_default();
    let real = !user.is_empty()
        && user != "git"
        && !domain.contains('@')
        && domain.contains('.')
        && tld.len() >= 2
        && tld.chars().all(|letter| letter.is_ascii_alphabetic())
        && !FAKE_DOMAINS.iter().any(|fake| domain.contains(fake));
    real.then(|| Found {
        label: "email address",
        shown: format!("…@{domain}"),
        value: word.to_string(),
    })
}

fn phones(line: &str) -> Vec<Found> {
    let named = mentions(line, &PHONE_WORDS);
    runs(line, &[' ', '-', '(', ')'])
        .into_iter()
        .filter_map(|run| {
            let mark = line[..run.start].chars().next_back();
            let start = match mark {
                Some('+' | '(') => run.start - 1,
                _ => run.start,
            };
            let marked = run.grouped && start < run.start;
            let fits = (10..=13).contains(&run.digits.len());
            (fits && (named || marked)).then(|| Found {
                label: "phone number",
                shown: format!("…{}", &run.digits[run.digits.len() - 4..]),
                value: line[start..run.end].to_string(),
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::contact;

    fn label(text: &str) -> Option<&'static str> {
        contact(text).map(|found| found.label)
    }

    #[test]
    fn a_real_email_or_phone_is_found_and_shown_in_part() {
        assert_eq!(
            label("contato: maria.silva@acme.com.br"),
            Some("email address")
        );
        assert_eq!(contact("maria@acme.io").unwrap().shown, "…@acme.io");
        for text in [
            "celular (11) 98765-4321",
            "+55 11 98765-4321",
            "phone 415 555 0132 99",
        ] {
            assert_eq!(label(text), Some("phone number"), "{text}");
        }
        assert_eq!(contact("+55 11 98765-4321").unwrap().shown, "…4321");
    }

    #[test]
    fn example_addresses_dates_and_versions_pass() {
        for text in [
            "dev@example.com",
            "someone@app.test",
            "git@github.com:acme/app.git",
            "12345+bot@users.noreply.github.com",
            "deployed 2024-01-15 10:30",
            "version 1.2.3",
            "order 4539148803436467",
            "@types/node",
        ] {
            assert_eq!(label(text), None, "{text}");
        }
    }
}
