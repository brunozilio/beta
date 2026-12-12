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
mod tests {
    use super::runs;

    fn seen(line: &str, separators: &[char]) -> Vec<(String, bool, String)> {
        runs(line, separators)
            .into_iter()
            .map(|run| {
                (
                    run.digits,
                    run.grouped,
                    line[run.start..run.end].to_string(),
                )
            })
            .collect()
    }

    #[test]
    fn digits_joined_by_separators_are_one_run_with_its_literal_place() {
        assert_eq!(
            seen("card 4539 1488 0343 6467.", &[' ', '-']),
            vec![(
                "4539148803436467".to_string(),
                true,
                "4539 1488 0343 6467".to_string()
            )]
        );
        assert_eq!(
            seen("tel (11) 98765-4321", &[' ', '-', '(', ')']),
            vec![(
                "11987654321".to_string(),
                true,
                "11) 98765-4321".to_string()
            )]
        );
    }

    #[test]
    fn digits_glued_to_letters_are_not_runs() {
        assert!(seen("v12 abc3 x4y", &[' ']).is_empty());
        assert_eq!(seen("a 12b 34", &[' ']).len(), 1);
    }
}
