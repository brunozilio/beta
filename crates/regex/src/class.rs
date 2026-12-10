#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Item {
    Range(char, char),
    Digit(bool),
    Word(bool),
    Space(bool),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Class {
    pub items: Vec<Item>,
    pub negated: bool,
}

pub fn is_word(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

pub fn fold(c: char) -> char {
    c.to_lowercase().next().unwrap_or(c)
}

fn upper(c: char) -> char {
    c.to_uppercase().next().unwrap_or(c)
}

impl Item {
    fn matches(self, c: char) -> bool {
        match self {
            Item::Range(low, high) => (low..=high).contains(&c),
            Item::Digit(positive) => c.is_ascii_digit() == positive,
            Item::Word(positive) => is_word(c) == positive,
            Item::Space(positive) => c.is_whitespace() == positive,
        }
    }
}

impl Class {
    pub fn single(item: Item) -> Class {
        Class {
            items: vec![item],
            negated: false,
        }
    }

    pub fn matches(&self, c: char, ignore_case: bool) -> bool {
        let hit = |c: char| self.items.iter().any(|item| item.matches(c));
        let found = hit(c) || (ignore_case && (hit(fold(c)) || hit(upper(c))));
        found != self.negated
    }
}

pub fn shorthand(letter: char) -> Option<Item> {
    match letter {
        'd' => Some(Item::Digit(true)),
        'D' => Some(Item::Digit(false)),
        'w' => Some(Item::Word(true)),
        'W' => Some(Item::Word(false)),
        's' => Some(Item::Space(true)),
        'S' => Some(Item::Space(false)),
        _ => None,
    }
}

pub fn control(letter: char) -> Option<char> {
    match letter {
        't' => Some('\t'),
        'n' => Some('\n'),
        'r' => Some('\r'),
        'f' => Some('\u{c}'),
        'v' => Some('\u{b}'),
        '0' => Some('\0'),
        _ => None,
    }
}

pub fn literal(letter: char) -> Result<char, String> {
    if let Some(c) = control(letter) {
        return Ok(c);
    }
    if letter.is_alphanumeric() {
        return Err(format!(
            "\\{letter} is not a known escape; write \\\\{letter} for a backslash followed by {letter}"
        ));
    }
    Ok(letter)
}

pub fn bracket(chars: &[char], start: usize) -> Result<(Class, usize), String> {
    let mut at = start;
    let negated = chars.get(at) == Some(&'^');
    if negated {
        at += 1;
    }
    let mut items = Vec::new();
    let mut first = true;
    loop {
        let Some(&c) = chars.get(at) else {
            return Err(format!(
                "the class opened at {} is never closed; add ] or escape the [",
                start.saturating_sub(1)
            ));
        };
        if c == ']' && !first {
            return Ok((Class { items, negated }, at + 1));
        }
        first = false;
        let (item, next) = member(chars, at)?;
        items.push(item);
        at = next;
    }
}

fn member(chars: &[char], at: usize) -> Result<(Item, usize), String> {
    let (low, next) = match one(chars, at)? {
        (Ok(c), next) => (c, next),
        (Err(item), next) => return Ok((item, next)),
    };
    let ranged = chars.get(next) == Some(&'-') && chars.get(next + 1).is_some_and(|c| *c != ']');
    if !ranged {
        return Ok((Item::Range(low, low), next));
    }
    match one(chars, next + 1)? {
        (Ok(high), after) if low <= high => Ok((Item::Range(low, high), after)),
        (Ok(high), _) => Err(format!(
            "the range {low}-{high} runs backwards; write the smaller character first"
        )),
        (Err(_), _) => Err(format!(
            "a range cannot end in a class like \\w at {next}; escape the -"
        )),
    }
}

type Member = (Result<char, Item>, usize);

fn one(chars: &[char], at: usize) -> Result<Member, String> {
    let c = chars.get(at).copied().unwrap_or(']');
    if c != '\\' {
        return Ok((Ok(c), at + 1));
    }
    let Some(&letter) = chars.get(at + 1) else {
        return Err("the pattern ends with a lone \\; escape it as \\\\".to_string());
    };
    if let Some(item) = shorthand(letter) {
        return Ok((Err(item), at + 2));
    }
    Ok((Ok(literal(letter)?), at + 2))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parsed(text: &str) -> Class {
        let chars: Vec<char> = text.chars().collect();
        bracket(&chars, 0).unwrap().0
    }

    #[test]
    fn ranges_and_single_characters_match_what_they_name() {
        let class = parsed("a-cx]");
        assert!(class.matches('b', false));
        assert!(class.matches('x', false));
        assert!(!class.matches('d', false));
    }

    #[test]
    fn a_caret_first_negates_the_class() {
        let class = parsed("^0-9]");
        assert!(class.matches('a', false));
        assert!(!class.matches('5', false));
    }

    #[test]
    fn a_closing_bracket_first_and_a_dash_last_are_literal() {
        let class = parsed("]-]");
        assert!(class.matches(']', false));
        assert!(class.matches('-', false));
        assert!(!class.matches('a', false));
    }

    #[test]
    fn shorthands_work_inside_a_class() {
        let class = parsed(r"\d_]");
        assert!(class.matches('7', false));
        assert!(class.matches('_', false));
        assert!(!class.matches('a', false));
    }

    #[test]
    fn ignoring_case_matches_the_other_casing() {
        let class = parsed("a-z]");
        assert!(!class.matches('Q', false));
        assert!(class.matches('Q', true));
    }

    #[test]
    fn an_unclosed_class_or_a_backward_range_says_how_to_fix_it() {
        let chars: Vec<char> = "abc".chars().collect();
        assert!(bracket(&chars, 0).unwrap_err().contains("add ]"));
        let chars: Vec<char> = "z-a]".chars().collect();
        assert!(bracket(&chars, 0).unwrap_err().contains("backwards"));
    }
}
