fn quoted(rest: &[char]) -> usize {
    let mut at = 1;
    while let Some(letter) = rest.get(at) {
        match letter {
            '\\' => at += 2,
            '"' => return at + 1,
            _ => at += 1,
        }
    }
    rest.len()
}

fn raw(rest: &[char]) -> usize {
    let hashes = rest.iter().skip(1).take_while(|letter| **letter == '#');
    let hashes = hashes.count();
    if rest.get(1 + hashes) != Some(&'"') {
        return 1;
    }
    let closes = |at: &usize| {
        let tail = rest.get(at + 1..at + 1 + hashes).unwrap_or_default();
        rest[*at] == '"' && tail.len() == hashes && tail.iter().all(|letter| *letter == '#')
    };
    let end = (2 + hashes..rest.len()).find(closes);
    end.map_or(rest.len(), |at| at + 1 + hashes)
}

fn escaped(rest: &[char]) -> usize {
    let end = (3..rest.len()).find(|at| rest[*at] == '\'');
    end.map_or(rest.len(), |at| at + 1)
}

pub fn rust_comment(source: &str) -> Option<usize> {
    let text: Vec<char> = source.chars().collect();
    let (mut at, mut line) = (0, 1);
    while at < text.len() {
        let rest = &text[at..];
        let skip = match rest {
            ['/', '/' | '*', ..] => return Some(line),
            ['"', ..] => quoted(rest),
            ['r', '"' | '#', ..] => raw(rest),
            ['\'', '\\', ..] => escaped(rest),
            ['\'', _, '\'', ..] => 3,
            _ => 1,
        };
        let passed = rest.iter().take(skip);
        line += passed.filter(|letter| **letter == '\n').count();
        at += skip;
    }
    None
}

fn commented(line: &str) -> bool {
    let mut quote = None;
    for letter in line.chars() {
        match (quote, letter) {
            (None, '#') => return true,
            (None, '"' | '\'') => quote = Some(letter),
            (Some(open), _) if open == letter => quote = None,
            _ => {}
        }
    }
    false
}

pub fn hash_comment(text: &str) -> Option<usize> {
    let lines = text.lines().enumerate();
    let mut lines = lines.filter(|(at, line)| !(*at == 0 && line.starts_with("#!")));
    lines
        .find(|(_, line)| commented(line))
        .map(|(at, _)| at + 1)
}

#[cfg(test)]
mod tests;
