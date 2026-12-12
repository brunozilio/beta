use super::digits::{mentions, runs};
use super::scan::Found;

const CARD_WORDS: [&str; 6] = ["card", "cartão", "cartao", "pan", "credit", "crédito"];

const TEST_CARDS: [&str; 12] = [
    "378282246310005",
    "371449635398431",
    "378734493671000",
    "6011111111111117",
    "6011000990139424",
    "3056930009020004",
    "36227206271667",
    "3566002020360505",
    "4012888888881881",
    "5200828282828210",
    "5105105105105100",
    "2223003122003222",
];

pub fn card(text: &str) -> Option<Found> {
    cards(text).into_iter().next()
}

pub fn cards(text: &str) -> Vec<Found> {
    let mut found = Vec::new();
    for line in text.lines() {
        let named = mentions(line, &CARD_WORDS);
        for run in runs(line, &[' ', '-']) {
            if (run.grouped || named) && real_card(&run.digits) {
                found.push(Found {
                    label: "card number",
                    shown: format!("•••• {}", &run.digits[run.digits.len() - 4..]),
                    value: line[run.start..run.end].to_string(),
                });
            }
        }
    }
    found
}

pub fn document(text: &str) -> Option<Found> {
    documents(text).into_iter().next()
}

pub fn documents(text: &str) -> Vec<Found> {
    let mut found = Vec::new();
    for line in text.lines() {
        found.extend(cpf(line));
        found.extend(ssn(line));
    }
    found
}

fn cpf(line: &str) -> Vec<Found> {
    let named = mentions(line, &["cpf"]);
    runs(line, &['.', '-'])
        .into_iter()
        .filter(|run| (run.grouped || named) && run.digits.len() == 11 && real_cpf(&run.digits))
        .map(|run| Found {
            label: "CPF",
            shown: format!("***.***.***-{}", &run.digits[9..]),
            value: line[run.start..run.end].to_string(),
        })
        .collect()
}

fn ssn(line: &str) -> Vec<Found> {
    if !mentions(line, &["ssn", "social security"]) {
        return Vec::new();
    }
    runs(line, &['-'])
        .into_iter()
        .filter(|run| run.grouped && run.digits.len() == 9 && real_ssn(&run.digits))
        .map(|run| Found {
            label: "Social Security number",
            shown: format!("***-**-{}", &run.digits[5..]),
            value: line[run.start..run.end].to_string(),
        })
        .collect()
}

fn real_card(digits: &str) -> bool {
    let brand = [
        "4", "51", "52", "53", "54", "55", "2", "34", "37", "6011", "65", "35",
    ];
    (13..=19).contains(&digits.len())
        && brand.iter().any(|prefix| digits.starts_with(prefix))
        && luhn(digits)
        && variety(digits) >= 5
        && !TEST_CARDS.contains(&digits)
}

fn luhn(digits: &str) -> bool {
    let sum: u32 = digits
        .bytes()
        .rev()
        .enumerate()
        .map(|(at, byte)| {
            let digit = u32::from(byte - b'0');
            match at % 2 {
                1 if digit * 2 > 9 => digit * 2 - 9,
                1 => digit * 2,
                _ => digit,
            }
        })
        .sum();
    sum.is_multiple_of(10)
}

fn real_cpf(digits: &str) -> bool {
    let values: Vec<u32> = digits.bytes().map(|byte| u32::from(byte - b'0')).collect();
    let checked = |count: usize| {
        let sum: u32 = (0..count)
            .map(|at| values[at] * (count as u32 + 1 - at as u32))
            .sum();
        let rest = sum * 10 % 11;
        (rest % 10) == values[count]
    };
    variety(digits) > 1 && checked(9) && checked(10)
}

fn real_ssn(digits: &str) -> bool {
    let area = &digits[..3];
    area != "000"
        && area != "666"
        && !area.starts_with('9')
        && &digits[3..5] != "00"
        && &digits[5..] != "0000"
        && variety(digits) > 2
}

fn variety(digits: &str) -> usize {
    let mut seen: Vec<char> = digits.chars().collect();
    seen.sort_unstable();
    seen.dedup();
    seen.len()
}

#[cfg(test)]
mod tests {
    use super::{card, document};

    #[test]
    fn a_real_looking_card_number_is_found_and_shown_by_its_last_four_digits() {
        for text in [
            "card 4539 1488 0343 6467",
            "pago com 5425-2334-3010-9903",
            "cartão: 4539148803436467",
        ] {
            let found = card(text).unwrap();
            assert_eq!(found.label, "card number", "{text}");
        }
        assert_eq!(card("4539 1488 0343 6467").unwrap().shown, "•••• 6467");
    }

    #[test]
    fn test_cards_ids_and_bare_numbers_pass() {
        for text in [
            "4242 4242 4242 4242",
            "4000 0000 0000 3220",
            "card 4111111111111111",
            "use 5555 5555 5555 4444 in the sandbox",
            "card 378282246310005",
            "order 4539148803436467 shipped",
            "timestamp 1718123456789",
            "4539 1488 0343 6468",
        ] {
            assert!(card(text).is_none(), "{text}");
        }
    }

    #[test]
    fn a_valid_cpf_or_social_security_number_is_found() {
        for text in [
            "CPF do cliente: 529.982.247-25",
            "o cpf é 52998224725",
            "SSN 123-45-6789 on file",
        ] {
            assert!(document(text).is_some(), "{text}");
        }
        assert_eq!(document("529.982.247-25").unwrap().shown, "***.***.***-25");
    }

    #[test]
    fn invalid_or_unnamed_numbers_are_not_documents() {
        for text in [
            "111.111.111-11",
            "529.982.247-26",
            "telefone 52998224725",
            "SSN 000-12-3456",
            "build 123-45-6789",
            "v1.2.3-4",
        ] {
            assert!(document(text).is_none(), "{text}");
        }
    }
}
