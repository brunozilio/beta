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
    text.lines()
        .find_map(|line| email(line).or_else(|| phone(line)))
}

fn email(line: &str) -> Option<Found> {
    line.split(|letter: char| {
        !(letter.is_ascii_alphanumeric() || matches!(letter, '.' | '_' | '%' | '+' | '-' | '@'))
    })
    .find_map(|word| {
        let (user, domain) = word.split_once('@')?;
        let domain = domain.trim_end_matches('.').to_lowercase();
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
        })
    })
}

fn phone(line: &str) -> Option<Found> {
    let lower = line.to_lowercase();
    let named = PHONE_WORDS.iter().any(|word| lower.contains(word));
    let plain: String = line
        .chars()
        .filter(|letter| !matches!(letter, '(' | ')'))
        .collect();
    let marked = line.contains('+') || line.contains('(');
    let mut digits = String::new();
    let mut found = None;
    for letter in plain.chars().chain(std::iter::once('\n')) {
        match letter {
            '0'..='9' => digits.push(letter),
            ' ' | '-' if !digits.is_empty() => {}
            _ => {
                let size = digits.len();
                if (10..=13).contains(&size) && (named || marked) && found.is_none() {
                    found = Some(format!("…{}", &digits[size - 4..]));
                }
                digits.clear();
            }
        }
    }
    found.map(|shown| Found {
        label: "phone number",
        shown,
    })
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
