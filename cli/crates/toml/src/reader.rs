use crate::table::set;
use json::Value;

const MAX_DEPTH: usize = 64;

pub(crate) struct Reader {
    letters: Vec<char>,
    at: usize,
    depth: usize,
}

impl Reader {
    pub(crate) fn new(text: &str) -> Self {
        Reader {
            letters: text.chars().collect(),
            at: 0,
            depth: 0,
        }
    }

    pub(crate) fn peek(&self) -> Option<char> {
        self.letters.get(self.at).copied()
    }

    fn take(&mut self) -> Option<char> {
        let letter = self.peek();
        self.at += 1;
        letter
    }

    pub(crate) fn eat(&mut self, wanted: char) -> bool {
        let found = self.peek() == Some(wanted);
        if found {
            self.at += 1;
        }
        found
    }

    pub(crate) fn expect(&mut self, wanted: char) -> Result<(), String> {
        if self.eat(wanted) {
            Ok(())
        } else {
            Err(format!("expected `{wanted}`"))
        }
    }

    pub(crate) fn line(&self) -> usize {
        let seen = self.letters.iter().take(self.at.min(self.letters.len()));
        1 + seen.filter(|letter| **letter == '\n').count()
    }

    pub(crate) fn skip(&mut self, lines: bool) {
        while let Some(letter) = self.peek() {
            match letter {
                ' ' | '\t' | '\r' => self.at += 1,
                '\n' if lines => self.at += 1,
                '#' => {
                    while self.peek().is_some_and(|letter| letter != '\n') {
                        self.at += 1;
                    }
                }
                _ => return,
            }
        }
    }

    pub(crate) fn end_of_line(&mut self) -> Result<(), String> {
        self.skip(false);
        match self.peek() {
            None | Some('\n') => Ok(()),
            Some(letter) => Err(format!(
                "unexpected `{letter}`; put each setting on its own line"
            )),
        }
    }

    fn word(&mut self) -> String {
        let bare = |letter: char| letter.is_ascii_alphanumeric() || "-_.+:".contains(letter);
        let mut word = String::new();
        while let Some(letter) = self.peek().filter(|letter| bare(*letter)) {
            word.push(letter);
            self.at += 1;
        }
        word
    }

    fn quoted(&mut self, quote: char) -> Result<String, String> {
        let mut text = String::new();
        loop {
            match self.take() {
                None | Some('\n') => {
                    return Err("a text value is missing its closing quote".to_string());
                }
                Some(letter) if letter == quote => return Ok(text),
                Some('\\') if quote == '"' => text.push(self.escape()?),
                Some(letter) => text.push(letter),
            }
        }
    }

    fn escape(&mut self) -> Result<char, String> {
        match self.take() {
            Some('n') => Ok('\n'),
            Some('t') => Ok('\t'),
            Some('r') => Ok('\r'),
            Some('"') => Ok('"'),
            Some('\\') => Ok('\\'),
            other => Err(format!(
                "unknown escape `\\{}`; use \\n, \\t, \\\" or \\\\",
                other.unwrap_or(' ')
            )),
        }
    }

    pub(crate) fn key(&mut self) -> Result<Vec<String>, String> {
        let mut parts = Vec::new();
        loop {
            self.skip(false);
            let part = match self.peek() {
                Some(quote @ ('"' | '\'')) => {
                    self.at += 1;
                    self.quoted(quote)?
                }
                _ => {
                    let bare = |letter: char| {
                        letter.is_ascii_alphanumeric() || letter == '-' || letter == '_'
                    };
                    let mut word = String::new();
                    while let Some(letter) = self.peek().filter(|letter| bare(*letter)) {
                        word.push(letter);
                        self.at += 1;
                    }
                    word
                }
            };
            if part.is_empty() {
                return Err("a name is missing".to_string());
            }
            parts.push(part);
            self.skip(false);
            if !self.eat('.') {
                return Ok(parts);
            }
        }
    }

    pub(crate) fn value(&mut self) -> Result<Value, String> {
        self.skip(false);
        match self.peek() {
            Some(quote @ ('"' | '\'')) => {
                self.at += 1;
                self.quoted(quote).map(Value::String)
            }
            Some('[') => self.nested(Self::list),
            Some('{') => self.nested(Self::inline),
            _ => plain(&self.word()),
        }
    }

    fn nested(&mut self, read: fn(&mut Self) -> Result<Value, String>) -> Result<Value, String> {
        if self.depth >= MAX_DEPTH {
            return Err(format!(
                "lists and tables are nested more than {MAX_DEPTH} deep; flatten the value"
            ));
        }
        self.depth += 1;
        let value = read(self);
        self.depth -= 1;
        value
    }

    fn list(&mut self) -> Result<Value, String> {
        self.expect('[')?;
        let mut items = Vec::new();
        loop {
            self.skip(true);
            if self.eat(']') {
                return Ok(Value::Array(items));
            }
            items.push(self.value()?);
            self.skip(true);
            if !self.eat(',') {
                self.skip(true);
                self.expect(']')?;
                return Ok(Value::Array(items));
            }
        }
    }

    fn inline(&mut self) -> Result<Value, String> {
        self.expect('{')?;
        let mut table = Value::Object(Vec::new());
        loop {
            self.skip(false);
            if self.eat('}') {
                return Ok(table);
            }
            let key = self.key()?;
            self.expect('=')?;
            let value = self.value()?;
            set(&mut table, &key, value)?;
            self.skip(false);
            if !self.eat(',') {
                self.expect('}')?;
                return Ok(table);
            }
        }
    }
}

fn plain(word: &str) -> Result<Value, String> {
    match word {
        "true" => Ok(Value::Bool(true)),
        "false" => Ok(Value::Bool(false)),
        "" => Err("a value is missing after `=`".to_string()),
        _ => {
            let number = word.replace('_', "").parse::<f64>();
            number
                .map(Value::Number)
                .map_err(|_| format!("`{word}` is not a value; put text between quotes"))
        }
    }
}
