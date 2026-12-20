use super::calendar::{date, time};
use super::letters::Letter;
use super::numbers::{cardinal, decimal, feminine, money, ordinal};

const SHORT: &[(&str, &str)] = &[
    ("sr.", "senhor"),
    ("sra.", "senhora"),
    ("dr.", "doutor"),
    ("dra.", "doutora"),
    ("etc.", "etcétera."),
    ("ex.", "exemplo"),
    ("nº", "número"),
    ("km", "quilômetros"),
    ("kg", "quilos"),
    ("cm", "centímetros"),
    ("mm", "milímetros"),
    ("ms", "milissegundos"),
    ("gb", "giga"),
    ("mb", "mega"),
    ("tb", "tera"),
    ("&", "e"),
    ("+", "mais"),
    ("=", "igual a"),
    ("@", "arroba"),
    ("°c", "graus"),
    ("°", "graus"),
];
const NAMES: &[(&str, &str)] = &[
    ("a", "á"),
    ("b", "bê"),
    ("c", "cê"),
    ("d", "dê"),
    ("e", "ê"),
    ("f", "éfi"),
    ("g", "gê"),
    ("h", "agá"),
    ("i", "í"),
    ("j", "jóta"),
    ("k", "cá"),
    ("l", "éli"),
    ("m", "êmi"),
    ("n", "êni"),
    ("o", "ó"),
    ("p", "pê"),
    ("q", "quê"),
    ("r", "érri"),
    ("s", "éssi"),
    ("t", "tê"),
    ("u", "ú"),
    ("v", "vê"),
    ("w", "dáblio"),
    ("x", "xis"),
    ("y", "ípsilon"),
    ("z", "zê"),
];
const SPOKEN: &[&str] = &["onu", "nasa", "sus", "pix", "ram", "gol", "uti", "ong"];
const MASCULINE: &[&str] = &["dia", "mapa", "para", "ema", "ama", "oma"];
const SCALES: &[&str] = &[
    "mil",
    "milhão",
    "milhões",
    "bilhão",
    "bilhões",
    "trilhão",
    "trilhões",
];
const KEPT: &[&str] = &["wi-fi", "e-mail", "e-mails", "ok"];

fn figure(text: &str) -> Option<String> {
    if !text.starts_with(|letter: char| letter.is_ascii_digit()) {
        return None;
    }
    if let Some(part) = text.strip_suffix('%') {
        return Some(format!("{} por cento", decimal(part)?));
    }
    if let Some(part) = text.strip_suffix(['º', '°']) {
        return ordinal(part.parse().ok()?, false);
    }
    if let Some(part) = text.strip_suffix('ª') {
        return ordinal(part.parse().ok()?, true);
    }
    let split = text
        .find(|letter: char| letter.is_alphabetic())
        .unwrap_or(text.len());
    let with_unit = || {
        let (number, unit) = text.split_at(split);
        let unit = SHORT.iter().find(|(name, _)| *name == unit)?.1;
        Some(format!("{} {unit}", decimal(number)?))
    };
    date(text)
        .or_else(|| time(text))
        .or_else(|| decimal(text))
        .or_else(|| point(text))
        .or_else(with_unit)
}

fn point(text: &str) -> Option<String> {
    let parts: Vec<String> = text
        .split('.')
        .map(|part| part.parse().ok().map(cardinal))
        .collect::<Option<_>>()?;
    Some(parts.join(" ponto "))
}

fn spelled(text: &str) -> Option<String> {
    let letters: Vec<char> = text.chars().collect();
    let capital = letters.len() > 1 && letters.iter().all(|letter| letter.is_ascii_uppercase());
    let lower = text.to_lowercase();
    let vowels = lower.chars().any(|letter| Letter::from(letter).vowel());
    let silent = !vowels && letters.len() > 1 && letters.iter().all(char::is_ascii_alphabetic);
    if !(capital || silent) || SPOKEN.contains(&lower.as_str()) || KEPT.contains(&lower.as_str()) {
        return None;
    }
    if letters.len() > 3 && vowels {
        return None;
    }
    let names = lower.chars().filter_map(|letter| {
        let name = letter.to_string();
        NAMES.iter().find(|(found, _)| *found == name)
    });
    Some(names.map(|(_, said)| *said).collect::<Vec<_>>().join(" "))
}

fn grouped(text: &str) -> bool {
    let mut parts = text.split(',').next().unwrap_or_default().split('.');
    parts.next().is_some_and(|first| first.len() <= 3) && parts.all(|part| part.len() == 3)
}

fn token(text: &str, coin: bool) -> String {
    let lower = text.to_lowercase();
    if coin && let Some(found) = money(text, ["real", "reais"]) {
        return found;
    }
    if let Some((_, said)) = SHORT.iter().find(|(short, _)| *short == lower) {
        return (*said).to_string();
    }
    let found = match text.contains('.') && !grouped(text) {
        true => point(text).or_else(|| figure(text)),
        false => figure(text),
    };
    found
        .or_else(|| spelled(text))
        .unwrap_or_else(|| match KEPT.contains(&lower.as_str()) {
            true => lower,
            false => joined(text),
        })
}

fn joined(text: &str) -> String {
    let address = text.contains('.');
    let mut said = String::new();
    for part in text.split_inclusive(['-', '/', '_', '.', ':']) {
        let word = part.trim_end_matches(['-', '/', '_', '.', ':']);
        if word == text {
            return text.to_string();
        }
        if !word.is_empty() {
            said.push_str(&token(word, false));
        }
        said.push_str(match part.chars().next_back() {
            Some('.') => " ponto ",
            Some('/') if address => " barra ",
            _ => " ",
        });
    }
    said
}

fn trimmed(text: &str) -> (&str, &str) {
    let shortened = SHORT.iter().any(|(short, _)| *short == text.to_lowercase());
    let end = match shortened {
        true => text.len(),
        false => text.trim_end_matches(|letter: char| !inside(letter)).len(),
    };
    text.split_at(end)
}

fn inside(letter: char) -> bool {
    letter.is_alphanumeric() || "%º°ª&+=@".contains(letter)
}

fn pause(tail: &str) -> Option<char> {
    let mut found = tail.chars().filter_map(|letter| match letter {
        '.' | ',' | '!' | '?' | ';' | ':' | '…' => Some(letter),
        '–' | '—' => Some('—'),
        _ => None,
    });
    found.next()
}

fn counts_feminine(next: &str) -> bool {
    let word = next.trim_end_matches(|letter: char| !inside(letter));
    let single = word.strip_suffix('s').unwrap_or(word);
    let exempt = MASCULINE.iter().any(|end| single.ends_with(end));
    single.ends_with('a') && single.len() > 2 && !exempt
}

fn amount(body: &str, coin: bool, next: &str) -> Option<String> {
    let bare = next.trim_end_matches(|letter: char| !inside(letter));
    if coin && SCALES.contains(&bare) {
        return decimal(body);
    }
    if coin || !counts_feminine(next) || !grouped(body) {
        return None;
    }
    body.replace('.', "").parse().ok().map(feminine)
}

pub fn words(text: &str) -> Vec<String> {
    let spaced = text.replace("R$", " R$ ");
    let mut all = Vec::new();
    let (mut coin, mut owed) = (false, "");
    let mut raws = spaced.split_whitespace().peekable();
    while let Some(raw) = raws.next() {
        if raw == "R$" {
            coin = true;
            continue;
        }
        let start = raw.trim_start_matches(|letter: char| !inside(letter));
        if start.is_empty() {
            all.extend(pause(&raw.replace('-', "—")).map(String::from));
            continue;
        }
        let digit = start.starts_with(|letter: char| letter.is_ascii_digit());
        let below = digit && raw[..raw.len() - start.len()].ends_with(['-', '−']);
        all.extend(below.then(|| "menos".to_string()));
        let (body, tail) = trimmed(start);
        let next = raws.peek().copied().unwrap_or_default();
        let scaled = amount(body, coin, next);
        let said = match &scaled {
            Some(said) => said.clone(),
            None => format!("{}{owed}", token(body, coin)),
        };
        owed = match coin && scaled.is_some() {
            true if next.contains("lh") => " de reais",
            true => " reais",
            false => "",
        };
        coin = false;
        for part in said.split_whitespace() {
            let word = part.trim_end_matches('.');
            all.extend((!word.is_empty()).then(|| word.to_string()));
            all.extend(part.ends_with('.').then(|| ".".to_string()));
        }
        all.extend(pause(tail).map(String::from));
    }
    all
}
