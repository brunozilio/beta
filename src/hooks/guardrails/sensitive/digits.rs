pub struct Run {
    pub digits: String,
    pub grouped: bool,
    pub start: usize,
    pub end: usize,
}

pub fn runs(line: &str, separators: &[char]) -> Vec<Run> {
    let chars: Vec<(usize, char)> = line.char_indices().collect();
    let mut found = Vec::new();
    let mut current: Option<Run> = None;
    let mut glued = false;
    for (at, &(index, letter)) in chars.iter().enumerate() {
        if letter.is_ascii_digit() {
            match &mut current {
                Some(run) => {
                    run.digits.push(letter);
                    run.end = index + 1;
                }
                None if glued => {}
                None => {
                    current = Some(Run {
                        digits: letter.to_string(),
                        grouped: false,
                        start: index,
                        end: index + 1,
                    });
                }
            }
            continue;
        }
        if separators.contains(&letter)
            && let Some(run) = &mut current
        {
            let next = chars[at..]
                .iter()
                .map(|(_, each)| *each)
                .find(|each| !separators.contains(each));
            if next.is_some_and(|each| each.is_ascii_digit()) {
                run.grouped = true;
                continue;
            }
        }
        glued = letter.is_alphanumeric();
        if let Some(run) = current.take()
            && !glued
        {
            found.push(run);
        }
    }
    found.extend(current);
    found
}

pub fn mentions(line: &str, words: &[&str]) -> bool {
    let lower = line.to_lowercase();
    words.iter().any(|word| {
        lower.match_indices(word).any(|(at, _)| {
            let before = lower[..at].chars().next_back();
            let after = lower[at + word.len()..].chars().next();
            !before.is_some_and(char::is_alphanumeric) && !after.is_some_and(char::is_alphanumeric)
        })
    })
}

#[cfg(test)]
mod tests;
