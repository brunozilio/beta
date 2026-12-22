use crate::value::cut;

const MARK: &str = "remember:";
const LONGEST: usize = 500;
const FENCES: [&str; 2] = ["```", "~~~"];

#[derive(Debug, Default)]
pub struct Passed {
    pub shown: String,
    pub held: String,
    pub facts: Vec<String>,
}

fn bare(line: &str) -> &str {
    let line = line.trim();
    line.strip_prefix(['-', '*']).unwrap_or(line).trim_start()
}

pub fn fact(line: &str) -> Option<String> {
    let bare = bare(line);
    let head = bare.get(..MARK.len())?;
    head.eq_ignore_ascii_case(MARK)
        .then(|| cut(bare[head.len()..].trim(), LONGEST))
}

fn may(line: &str) -> bool {
    let bare = bare(line).to_ascii_lowercase();
    MARK.starts_with(&bare) || bare.starts_with(MARK)
}

fn fenced(words: &str) -> bool {
    let fence = |line: &&str| {
        FENCES
            .iter()
            .any(|mark| line.trim_start().starts_with(mark))
    };
    words.lines().filter(fence).count() % 2 == 1
}

pub fn noted(facts: &mut Vec<String>, fact: String) {
    if !fact.is_empty() && !facts.contains(&fact) {
        facts.push(fact);
    }
}

pub fn passed(before: &str, fresh: &str) -> Passed {
    let mut whole = before.to_string();
    let mut passed = Passed::default();
    for line in fresh.split_inclusive('\n') {
        let starts = whole.is_empty() || whole.ends_with('\n');
        if starts && may(line) && !fenced(&whole) {
            if !line.ends_with('\n') {
                passed.held = line.to_string();
                break;
            }
            if let Some(fact) = fact(line) {
                noted(&mut passed.facts, fact);
                continue;
            }
        }
        whole.push_str(line);
    }
    passed.shown = whole;
    passed
}

pub fn parted(words: &str) -> (String, Vec<String>) {
    let mut passed = passed("", words);
    match fact(&passed.held) {
        Some(fact) => noted(&mut passed.facts, fact),
        None => passed.shown.push_str(&passed.held),
    }
    if passed.shown.len() == words.len() {
        return (passed.shown, passed.facts);
    }
    (passed.shown.trim_end().to_string(), passed.facts)
}

#[cfg(test)]
mod tests;
