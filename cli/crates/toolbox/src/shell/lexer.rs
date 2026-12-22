mod loose;

pub use loose::{ANY, BRACE, GLOB, LOOSE};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Token {
    Word(String),
    Break,
    ReadFrom,
    NotRead,
}

const DELIMITER_ENDS: &str = ";|&<>()";

#[derive(Default)]
struct Lexer {
    chars: Vec<char>,
    at: usize,
    word: String,
    quoted: bool,
    tokens: Vec<Token>,
    joins: Vec<char>,
    depth: usize,
    resume: Vec<(char, usize)>,
    pending: Vec<String>,
}

pub fn tokens(command: &str) -> Vec<Token> {
    read(command).tokens
}

pub fn joined(command: &str) -> (Vec<Token>, Vec<char>) {
    let lexer = read(command);
    (lexer.tokens, lexer.joins)
}

fn read(command: &str) -> Lexer {
    let mut lexer = Lexer {
        chars: command.chars().collect(),
        ..Lexer::default()
    };
    let mut quote = None;
    while let Some(c) = lexer.peek(0) {
        lexer.at += 1;
        quote = match quote {
            Some('\'') => lexer.single(c),
            Some(_) => lexer.double(c),
            None => lexer.plain(c),
        };
    }
    lexer.flush();
    lexer
}

impl Lexer {
    fn peek(&self, ahead: usize) -> Option<char> {
        self.chars.get(self.at + ahead).copied()
    }

    fn flush(&mut self) {
        if std::mem::take(&mut self.quoted) || !self.word.is_empty() {
            let word = std::mem::take(&mut self.word);
            self.tokens.push(Token::Word(word));
        }
    }

    fn cut(&mut self, token: Token) {
        self.flush();
        if token == Token::Break {
            let by = self.at.checked_sub(1).and_then(|at| self.chars.get(at));
            self.joins.push(by.copied().unwrap_or(';'));
        }
        self.tokens.push(token);
    }

    fn escaped(&mut self) {
        if let Some(next) = self.peek(0) {
            self.at += 1;
            if next != '\n' {
                self.word.push(next);
            }
        }
    }

    fn single(&mut self, c: char) -> Option<char> {
        if c == '\'' {
            return None;
        }
        self.word.push(c);
        Some('\'')
    }

    fn double(&mut self, c: char) -> Option<char> {
        match c {
            '"' => return None,
            '\\' => self.escaped(),
            '$' if self.peek(0) == Some('(') => {
                self.at += 1;
                self.quoted = false;
                self.cut(Token::Break);
                self.depth += 1;
                self.resume.push((')', self.depth));
                return None;
            }
            '$' => self.variable(),
            '`' => {
                self.quoted = false;
                self.cut(Token::Break);
                self.resume.push(('`', self.depth));
                return None;
            }
            _ => self.word.push(c),
        }
        Some('"')
    }

    fn plain(&mut self, c: char) -> Option<char> {
        match c {
            '\'' | '"' => {
                self.quoted = true;
                return Some(c);
            }
            '\\' => self.escaped(),
            '#' if self.word.is_empty() => {
                while self.peek(0).is_some_and(|next| next != '\n') {
                    self.at += 1;
                }
            }
            '\n' => {
                self.cut(Token::Break);
                self.bodies();
            }
            ';' | '|' => self.cut(Token::Break),
            '&' if self.peek(0) == Some('>') => {
                self.at += 1;
                self.redirect();
            }
            '&' => self.cut(Token::Break),
            '$' if self.peek(0) == Some('(') => {
                self.at += 1;
                self.open();
            }
            '$' if matches!(self.peek(0), Some('\'' | '"')) => {}
            '$' => self.variable(),
            '*' | '?' => self.word.push(GLOB),
            '[' => self.class(),
            '{' => self.brace(),
            '(' => self.open(),
            ')' => return self.close(')'),
            '`' => return self.close('`'),
            '>' => {
                if self.word.chars().all(|each| each.is_ascii_digit()) {
                    self.word.clear();
                }
                self.redirect();
            }
            '<' => self.less(),
            _ if c.is_whitespace() => self.flush(),
            _ => self.word.push(c),
        }
        None
    }

    fn open(&mut self) {
        self.cut(Token::Break);
        self.depth += 1;
    }

    fn close(&mut self, kind: char) -> Option<char> {
        self.cut(Token::Break);
        let inside = match kind {
            ')' => Some((')', self.depth)),
            _ => self.resume.last().filter(|(open, _)| *open == '`').copied(),
        };
        if kind == ')' {
            self.depth = self.depth.saturating_sub(1);
        }
        match inside.is_some() && self.resume.last().copied() == inside {
            true => {
                self.resume.pop();
                Some('"')
            }
            false => None,
        }
    }

    fn redirect(&mut self) {
        while matches!(self.peek(0), Some('>' | '|' | '&')) {
            self.at += 1;
        }
        self.cut(Token::NotRead);
    }

    fn less(&mut self) {
        match (self.peek(0), self.peek(1)) {
            (Some('<'), Some('<')) => {
                self.at += 2;
                self.cut(Token::NotRead);
            }
            (Some('<'), _) => {
                self.at += 1;
                self.flush();
                self.heredoc();
            }
            (Some('('), _) => {
                self.at += 1;
                self.open();
            }
            _ => self.cut(Token::ReadFrom),
        }
    }

    fn heredoc(&mut self) {
        if self.peek(0) == Some('-') {
            self.at += 1;
        }
        while self.peek(0).is_some_and(|c| c == ' ' || c == '\t') {
            self.at += 1;
        }
        let mut delimiter = String::new();
        while let Some(c) = self.peek(0) {
            if c.is_whitespace() || DELIMITER_ENDS.contains(c) {
                break;
            }
            self.at += 1;
            if !matches!(c, '\'' | '"' | '\\') {
                delimiter.push(c);
            }
        }
        if !delimiter.is_empty() {
            self.pending.push(delimiter);
        }
    }

    fn bodies(&mut self) {
        for delimiter in std::mem::take(&mut self.pending) {
            while self.at < self.chars.len() {
                let line = self.line();
                if line.trim() == delimiter {
                    break;
                }
            }
        }
    }

    fn line(&mut self) -> String {
        let mut line = String::new();
        while let Some(c) = self.peek(0) {
            self.at += 1;
            if c == '\n' {
                break;
            }
            line.push(c);
        }
        line
    }
}

#[cfg(test)]
mod tests;
