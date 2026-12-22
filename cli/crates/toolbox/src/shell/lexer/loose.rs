use super::Lexer;

pub const GLOB: char = '\u{e000}';
pub const ANY: char = '\u{e001}';
pub const BRACE: char = '\u{e002}';
pub const LOOSE: [char; 3] = [GLOB, ANY, BRACE];

const SPECIAL: &str = "?$!#@*-";
const HOME: [&str; 2] = ["HOME", "{HOME}"];

fn named(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

impl Lexer {
    fn closing(&self, close: char) -> Option<usize> {
        let rest = &self.chars[self.at..];
        let end = rest.iter().position(|c| c.is_whitespace() || *c == close)?;
        (rest[end] == close).then_some(end)
    }

    fn home(&self) -> bool {
        let rest: String = self.chars[self.at..].iter().take(6).collect();
        HOME.iter().any(|name| {
            rest.strip_prefix(name)
                .is_some_and(|after| !after.starts_with(named))
        })
    }

    pub(super) fn variable(&mut self) {
        if self.home() {
            return self.word.push('$');
        }
        let skipped = match self.peek(0) {
            Some('{') => self.closing('}').map(|end| end + 1),
            Some(c) if named(c) => {
                let rest = &self.chars[self.at..];
                Some(rest.iter().take_while(|c| named(**c)).count())
            }
            Some(c) if SPECIAL.contains(c) => Some(1),
            _ => None,
        };
        match skipped {
            Some(count) => {
                self.at += count;
                self.word.push(ANY);
            }
            None => self.word.push('$'),
        }
    }

    pub(super) fn class(&mut self) {
        match self.closing(']').filter(|end| *end > 0) {
            Some(end) => {
                self.at += end + 1;
                self.word.push(GLOB);
            }
            None => self.word.push('['),
        }
    }

    pub(super) fn brace(&mut self) {
        let inner = self.closing('}').map(|end| {
            let text: String = self.chars[self.at..self.at + end].iter().collect();
            (end, text)
        });
        match inner.filter(|(_, text)| text.contains(',') || text.contains("..")) {
            Some((end, _)) => {
                self.at += end + 1;
                self.word.push(BRACE);
            }
            None => self.word.push('{'),
        }
    }
}
