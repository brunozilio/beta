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

const WORDS_BEFORE_PATTERN: [&str; 11] = [
    "return",
    "typeof",
    "case",
    "in",
    "of",
    "yield",
    "await",
    "void",
    "delete",
    "new",
    "instanceof",
];

fn closed(rest: &[char], quote: char) -> usize {
    let mut at = 1;
    while let Some(letter) = rest.get(at) {
        match letter {
            '\\' => at += 2,
            letter if *letter == quote => return at + 1,
            _ => at += 1,
        }
    }
    rest.len()
}

fn pattern(rest: &[char]) -> usize {
    let (mut at, mut class) = (1, false);
    while let Some(letter) = rest.get(at) {
        match letter {
            '\\' => at += 1,
            '\n' => return at,
            '[' => class = true,
            ']' => class = false,
            '/' if !class => return at + 1,
            _ => {}
        }
        at += 1;
    }
    rest.len()
}

fn starts_pattern(before: &[char]) -> bool {
    let mut back = before
        .iter()
        .rev()
        .skip_while(|letter| letter.is_whitespace());
    let word: String = back
        .clone()
        .take_while(|letter| letter.is_alphanumeric() || **letter == '_' || **letter == '$')
        .collect();
    match back.next() {
        None => true,
        Some(_) if !word.is_empty() => {
            let word: String = word.chars().rev().collect();
            WORDS_BEFORE_PATTERN.contains(&word.as_str())
        }
        Some(letter) => !matches!(letter, ')' | ']' | '}' | '"' | '\'' | '`'),
    }
}

fn documented(rest: &[char]) -> usize {
    let end = (3..rest.len()).find(|at| rest[*at - 1] == '*' && rest[*at] == '/');
    end.map_or(rest.len(), |at| at + 1)
}

pub fn script_comment(source: &str, docs: bool) -> Option<usize> {
    let text: Vec<char> = source.chars().collect();
    let (mut at, mut line) = (0, 1);
    while at < text.len() {
        let rest = &text[at..];
        let skip = match rest {
            ['/', '*', '*', next, ..] if docs && *next != '/' => documented(rest),
            ['/', '/' | '*', ..] => return Some(line),
            ['/', ..] if starts_pattern(&text[..at]) => pattern(rest),
            [quote @ ('"' | '\'' | '`'), ..] => closed(rest, *quote),
            _ => 1,
        };
        let passed = rest.iter().take(skip);
        line += passed.filter(|letter| **letter == '\n').count();
        at += skip;
    }
    None
}

#[cfg(test)]
mod tests;
