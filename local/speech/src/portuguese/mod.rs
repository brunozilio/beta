mod calendar;
mod letters;
mod lexicon;
mod nuclei;
mod numbers;
mod said;
mod sounds;

use letters::Letter;

const PAUSES: [char; 9] = ['.', ',', '!', '?', ';', ':', '—', '…', '"'];

fn word(text: &str) -> String {
    let lower = text.to_lowercase();
    match lexicon::whole(&lower) {
        Some(found) => found.to_string(),
        None => sounds::of(&lower),
    }
}

fn links(before: &str, next: Option<char>) -> bool {
    let voiced = |letter: char| Letter::from(letter).vowel() || "bdgjlmnrvz".contains(letter);
    before.ends_with('s') && next.is_some_and(voiced)
}

fn sounds(text: &str) -> String {
    let words = said::words(text);
    let mut all = String::new();
    for (at, spoken) in words.iter().enumerate() {
        if PAUSES.iter().any(|pause| spoken.starts_with(*pause)) {
            all.push_str(spoken);
            continue;
        }
        if !all.is_empty() {
            all.push(' ');
        }
        let mut sound = word(spoken);
        let next = words.get(at + 1).and_then(|word| word.chars().next());
        if links(&sound, next.and_then(|letter| letter.to_lowercase().next())) {
            sound.pop();
            sound.push('z');
        }
        all.push_str(&sound);
    }
    all
}

fn ended(text: &str) -> String {
    let lines = text.lines().map(str::trim).filter(|line| !line.is_empty());
    let closed = lines.map(|line| match line.ends_with(PAUSES) {
        true => line.to_string(),
        false => format!("{line}."),
    });
    closed.collect::<Vec<_>>().join(" ")
}

fn cut(sounds: &str, longest: usize, marks: &[&[char]]) -> Vec<String> {
    let mut parts: Vec<String> = Vec::new();
    let Some((ends, finer)) = marks.split_first() else {
        let letters: Vec<char> = sounds.chars().collect();
        return letters.chunks(longest).map(String::from_iter).collect();
    };
    for piece in sounds.split_inclusive(*ends) {
        let size = piece.chars().count();
        match parts.last_mut() {
            Some(last) if last.chars().count() + size <= longest => last.push_str(piece),
            _ if size > longest => parts.extend(cut(piece, longest, finer)),
            _ => parts.push(piece.to_string()),
        }
    }
    parts
}

pub fn parts(text: &str, longest: usize) -> Vec<String> {
    let sounds = sounds(&ended(text));
    let marks: [&[char]; 3] = [&['.', '!', '?', '…'], &[',', ';', ':', '—'], &[' ']];
    let cut = cut(&sounds, longest.max(1), &marks);
    let trimmed = cut.iter().map(|part| part.trim().to_string());
    trimmed
        .filter(|part| part.chars().any(char::is_alphabetic))
        .collect()
}

#[cfg(test)]
mod tests;
