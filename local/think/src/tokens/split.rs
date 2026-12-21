use super::classes::{Class, Classes};

type Letter = (usize, char, Class);

pub fn pieces<'a>(text: &'a str, classes: &Classes) -> Vec<&'a str> {
    let letters: Vec<Letter> = text
        .char_indices()
        .map(|(at, letter)| (at, letter, classes.of(letter)))
        .collect();
    let scan = Scan { letters: &letters };
    let offset = |at: usize| letters.get(at).map_or(text.len(), |(offset, _, _)| *offset);
    let mut pieces = Vec::new();
    let mut at = 0;
    while at < letters.len() {
        let end = scan.end(at);
        pieces.extend(text.get(offset(at)..offset(end)));
        at = end;
    }
    pieces
}

struct Scan<'a> {
    letters: &'a [Letter],
}

fn folded(letter: char) -> char {
    match letter {
        'ſ' => 's',
        _ => letter.to_ascii_lowercase(),
    }
}

fn worded(class: Class) -> bool {
    matches!(class, Class::Letter | Class::Mark)
}

fn broken(letter: char) -> bool {
    matches!(letter, '\r' | '\n')
}

impl Scan<'_> {
    fn letter(&self, at: usize) -> Option<char> {
        self.letters.get(at).map(|(_, letter, _)| *letter)
    }

    fn class(&self, at: usize) -> Option<Class> {
        self.letters.get(at).map(|(_, _, class)| *class)
    }

    fn run(&self, from: usize, keep: impl Fn(char, Class) -> bool) -> usize {
        let rest = self.letters.get(from..).unwrap_or_default();
        from + rest
            .iter()
            .take_while(|(_, letter, class)| keep(*letter, *class))
            .count()
    }

    fn end(&self, at: usize) -> usize {
        self.contraction(at)
            .or_else(|| self.word(at))
            .or_else(|| self.number(at))
            .or_else(|| self.symbols(at))
            .or_else(|| self.breaks(at))
            .unwrap_or_else(|| self.spaces(at))
    }

    fn contraction(&self, at: usize) -> Option<usize> {
        if self.letter(at)? != '\'' {
            return None;
        }
        let next = |offset: usize| self.letter(at + offset).map(folded);
        match (next(1)?, next(2)) {
            ('s' | 't' | 'm' | 'd', _) => Some(at + 2),
            ('r' | 'v', Some('e')) | ('l', Some('l')) => Some(at + 3),
            _ => None,
        }
    }

    fn word(&self, at: usize) -> Option<usize> {
        let (_, letter, class) = *self.letters.get(at)?;
        let prefix = !broken(letter) && !matches!(class, Class::Letter | Class::Number);
        if prefix && self.class(at + 1).is_some_and(worded) {
            return Some(self.run(at + 1, |_, class| worded(class)));
        }
        worded(class).then(|| self.run(at, |_, class| worded(class)))
    }

    fn number(&self, at: usize) -> Option<usize> {
        (self.class(at)? == Class::Number).then_some(at + 1)
    }

    fn symbols(&self, at: usize) -> Option<usize> {
        let other = |at: usize| self.class(at) == Some(Class::Other);
        let start = match self.letter(at)? {
            ' ' if other(at + 1) => at + 1,
            _ if other(at) => at,
            _ => return None,
        };
        let end = self.run(start, |_, class| class == Class::Other);
        Some(self.run(end, |letter, _| broken(letter)))
    }

    fn breaks(&self, at: usize) -> Option<usize> {
        let end = self.run(at, |_, class| class == Class::Space);
        let last = (at..end)
            .rev()
            .find(|at| self.letter(*at).is_some_and(broken));
        last.map(|at| at + 1)
    }

    fn spaces(&self, at: usize) -> usize {
        let end = self.run(at, |_, class| class == Class::Space);
        if end == self.letters.len() || end < at + 2 {
            end.max(at + 1)
        } else {
            end - 1
        }
    }
}
