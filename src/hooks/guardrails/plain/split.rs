const QUIET_TARGETS: [&str; 3] = ["&1", "&2", "/dev/null"];
const QUIET_FDS: [&str; 2] = ["1", "2"];

pub fn segments(command: &str) -> Option<Vec<Vec<String>>> {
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
    segments: Vec<Vec<String>>,
    words: Vec<String>,
    word: Option<String>,
}

impl Split {
    fn peek(&self, ahead: usize) -> Option<char> {
        self.chars.get(self.at + ahead).copied()
    }

    fn push(&mut self, c: char) {
        self.word.get_or_insert_with(String::new).push(c);
    }

    fn flush(&mut self) {
        if let Some(word) = self.word.take() {
            self.words.push(word);
        }
    }

    fn close(&mut self) -> Option<()> {
        self.flush();
        if self.words.is_empty() {
            return None;
        }
        self.segments.push(std::mem::take(&mut self.words));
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
            '<' => self.flush(),
            '\'' => self.single()?,
            '"' => self.double()?,
            '\\' => self.escaped()?,
            '$' => self.dollar()?,
            '&' | '`' | '(' | ')' => return None,
            _ => self.push(c),
        }
        Some(())
    }

    fn quiet(&mut self, both: bool) -> Option<()> {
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
                '$' => self.dollar()?,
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

    fn dollar(&mut self) -> Option<()> {
        let literal = self
            .peek(0)
            .is_none_or(|c| matches!(c, ' ' | '\t' | '\n' | '"' | '\'' | '|' | ';' | '/'));
        literal.then(|| self.push('$'))
    }
}
