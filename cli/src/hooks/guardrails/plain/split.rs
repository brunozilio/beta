mod braces;

use braces::{Brace, spread};

const QUIET_TARGETS: [&str; 3] = ["&1", "&2", "/dev/null"];
const QUIET_FDS: [&str; 2] = ["1", "2"];
const MOST: usize = 64;
const ENDS: [char; 8] = [' ', '\t', '\n', ';', '|', '&', '<', '>'];

pub struct Segment {
    pub words: Vec<String>,
    pub patterns: Vec<(usize, usize)>,
    pub inputs: Vec<String>,
}

impl Segment {
    pub fn globbed(&self) -> bool {
        !self.patterns.is_empty()
    }

    pub fn borrowed(&self) -> Vec<&str> {
        self.words.iter().map(String::as_str).collect()
    }
}

pub fn segments(command: &str) -> Option<Vec<Segment>> {
    let mut split = Split {
        chars: command.chars().collect(),
        ..Split::default()
    };
    while split.at < split.chars.len() {
        split.step()?;
    }
    split.close()?;
    Some(split.segments)
}

#[derive(Default)]
struct Split {
    chars: Vec<char>,
    at: usize,
    segments: Vec<Segment>,
    words: Vec<String>,
    word: Option<String>,
    patterns: Vec<(usize, usize)>,
    inputs: Vec<String>,
    braces: Vec<Brace>,
}

impl Split {
    fn peek(&self, ahead: usize) -> Option<char> {
        self.chars.get(self.at + ahead).copied()
    }

    fn push(&mut self, c: char) {
        self.word.get_or_insert_with(String::new).push(c);
    }

    fn flush(&mut self) {
        let Some(word) = self.word.take() else {
            return;
        };
        let braces = std::mem::take(&mut self.braces);
        let Some((first, _)) = braces.first() else {
            return self.words.push(word);
        };
        let at = self.words.len();
        let globs = self.patterns.iter().filter(|(word, _)| *word == at);
        let lead = globs.map(|(_, before)| *before).fold(*first, usize::min);
        self.patterns.retain(|(word, _)| *word != at);
        for each in spread(&word, &braces) {
            self.patterns.push((self.words.len(), lead));
            self.words.push(each);
        }
    }

    fn close(&mut self) -> Option<()> {
        self.flush();
        if self.words.is_empty() {
            return None;
        }
        self.segments.push(Segment {
            words: std::mem::take(&mut self.words),
            patterns: std::mem::take(&mut self.patterns),
            inputs: std::mem::take(&mut self.inputs),
        });
        Some(())
    }

    fn step(&mut self) -> Option<()> {
        let c = self.peek(0)?;
        self.at += 1;
        match c {
            ' ' | '\t' => self.flush(),
            '\n' | ';' => self.close()?,
            '|' | '&' if self.peek(0) == Some(c) => {
                self.at += 1;
                self.close()?;
            }
            '|' => self.close()?,
            '&' if self.peek(0) == Some('>') => {
                self.at += 1;
                self.quiet(true)?;
            }
            '>' => self.quiet(false)?,
            '<' if matches!(self.peek(0), Some('<' | '(')) => return None,
            '<' => self.read_from()?,
            '#' if self.word.is_none() => self.comment(),
            '\'' => self.single()?,
            '"' => self.double()?,
            '\\' => self.escaped()?,
            '$' => self.dollar(false)?,
            '{' => self.brace()?,
            '&' | '`' | '(' | ')' | '}' => return None,
            '~' if self.word.is_none() => return None,
            '*' | '?' | '[' => self.glob(c)?,
            _ => self.push(c),
        }
        Some(())
    }

    fn fixed(&self) -> Option<usize> {
        let before = self.word.as_deref().unwrap_or_default();
        let fixed = match before.starts_with('-') {
            true => before.starts_with("--") && before.contains('='),
            false => !before.is_empty(),
        };
        fixed.then_some(before.len())
    }

    fn glob(&mut self, c: char) -> Option<()> {
        let at = (self.words.len(), self.fixed()?);
        self.patterns.push(at);
        self.push(c);
        Some(())
    }

    fn quiet(&mut self, both: bool) -> Option<()> {
        if !self.braces.is_empty() {
            return None;
        }
        if let Some(fd) = self.word.take()
            && (both || !QUIET_FDS.contains(&fd.as_str()))
        {
            return None;
        }
        while self.peek(0) == Some(' ') {
            self.at += 1;
        }
        let start = self.at;
        while self
            .peek(0)
            .is_some_and(|c| !matches!(c, ' ' | '\t' | '\n' | ';' | '|'))
        {
            self.at += 1;
        }
        let target: String = self.chars[start..self.at].iter().collect();
        QUIET_TARGETS.contains(&target.as_str()).then_some(())
    }

    fn read_from(&mut self) -> Option<()> {
        let numbered = self
            .word
            .as_deref()
            .is_some_and(|word| !word.is_empty() && word.chars().all(|c| c.is_ascii_digit()));
        if numbered {
            return None;
        }
        self.flush();
        while matches!(self.peek(0), Some(' ' | '\t')) {
            self.at += 1;
        }
        let start = self.at;
        while self.peek(0).is_some_and(|c| !ENDS.contains(&c)) {
            self.at += 1;
        }
        let target = &self.chars[start..self.at];
        let plain = |c: &char| c.is_ascii_alphanumeric() || "._-/+@:,=%".contains(*c);
        if target.is_empty() || !target.iter().all(plain) {
            return None;
        }
        self.inputs.push(target.iter().collect());
        Some(())
    }

    fn comment(&mut self) {
        while self.peek(0).is_some_and(|c| c != '\n') {
            self.at += 1;
        }
    }

    fn single(&mut self) -> Option<()> {
        self.word.get_or_insert_with(String::new);
        loop {
            let c = self.peek(0)?;
            self.at += 1;
            if c == '\'' {
                return Some(());
            }
            self.push(c);
        }
    }

    fn double(&mut self) -> Option<()> {
        self.word.get_or_insert_with(String::new);
        loop {
            let c = self.peek(0)?;
            self.at += 1;
            match c {
                '"' => return Some(()),
                '\\' => self.escaped()?,
                '$' => self.dollar(true)?,
                '`' => return None,
                _ => self.push(c),
            }
        }
    }

    fn escaped(&mut self) -> Option<()> {
        let c = self.peek(0)?;
        self.at += 1;
        if c != '\n' {
            self.push(c);
        }
        Some(())
    }

    fn dollar(&mut self, quoted: bool) -> Option<()> {
        let literal = self.peek(0).is_none_or(|c| match c {
            ' ' | '\t' | '\n' | '|' | ';' | '/' => true,
            '"' | '\'' => quoted,
            _ => false,
        });
        literal.then(|| self.push('$'))
    }
}
