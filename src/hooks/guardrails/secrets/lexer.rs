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
    tokens: Vec<Token>,
    depth: usize,
    resume: Vec<(char, usize)>,
    pending: Vec<String>,
}

pub fn tokens(command: &str) -> Vec<Token> {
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
    lexer.tokens
}

impl Lexer {
    fn peek(&self, ahead: usize) -> Option<char> {
        self.chars.get(self.at + ahead).copied()
    }

    fn flush(&mut self) {
        if !self.word.is_empty() {
            let word = std::mem::take(&mut self.word);
            self.tokens.push(Token::Word(word));
        }
    }

    fn cut(&mut self, token: Token) {
        self.flush();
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
                self.cut(Token::Break);
                self.depth += 1;
                self.resume.push((')', self.depth));
                return None;
            }
            '`' => {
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
            '\'' | '"' => return Some(c),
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
mod tests {
    use super::{Token, tokens};

    fn words(command: &str) -> Vec<String> {
        let shown = tokens(command).into_iter().map(|token| match token {
            Token::Word(word) => word,
            Token::Break => "|".to_string(),
            Token::ReadFrom => "<".to_string(),
            Token::NotRead => ">".to_string(),
        });
        shown.collect()
    }

    #[test]
    fn quotes_join_their_text_into_one_word_and_punctuation_breaks_commands() {
        assert_eq!(
            words("git commit -m \"rotate the .env keys\" && git push"),
            [
                "git",
                "commit",
                "-m",
                "rotate the .env keys",
                "|",
                "|",
                "git",
                "push"
            ]
        );
        assert_eq!(words("cat 'my file' a\\ b"), ["cat", "my file", "a b"]);
    }

    #[test]
    fn a_substitution_is_a_command_of_its_own_even_inside_double_quotes() {
        assert_eq!(
            words("echo \"key: $(cat .env) and `cat x`\" done"),
            [
                "echo", "key: ", "|", "cat", ".env", "|", " and ", "|", "cat", "x", "|", "done"
            ]
        );
        assert_eq!(words("X=$(cat .env)"), ["X=", "|", "cat", ".env", "|"]);
    }

    #[test]
    fn redirections_mark_the_next_word_and_drop_their_descriptor() {
        assert_eq!(
            words("cmd 2>&1 >> log < in &> all <<< text"),
            [
                "cmd", ">", "1", ">", "log", "<", "in", ">", "all", ">", "text"
            ]
        );
    }

    #[test]
    fn the_body_of_a_heredoc_and_a_comment_are_left_out() {
        let command = "cat > .gitignore <<'EOF'\n.env\nsecrets/\nEOF\nls # cat .env\n";
        assert_eq!(words(command), ["cat", ">", ".gitignore", "|", "ls", "|"]);
        let message = "git commit -m \"$(cat <<EOF\nrotate .env\nEOF\n)\"";
        assert_eq!(
            words(message),
            ["git", "commit", "-m", "|", "cat", "|", "|"]
        );
    }
}
