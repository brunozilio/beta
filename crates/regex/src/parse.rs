use crate::class::{self, Class};

const MAX_NESTING: usize = 64;
const MAX_REPEAT: u32 = 1_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Assert {
    Start,
    End,
    Boundary,
    NotBoundary,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Node {
    Char(char),
    Any,
    Class(Class),
    Assert(Assert),
    Concat(Vec<Node>),
    Alt(Vec<Node>),
    Repeat(Box<Node>, u32, Option<u32>),
}

struct Parser {
    chars: Vec<char>,
    at: usize,
    nesting: usize,
}

pub fn parse(pattern: &str) -> Result<Node, String> {
    let mut parser = Parser {
        chars: pattern.chars().collect(),
        at: 0,
        nesting: 0,
    };
    let node = parser.alternation()?;
    if parser.at < parser.chars.len() {
        return Err(format!(
            "the ) at {} closes no group; escape it as \\)",
            parser.at
        ));
    }
    Ok(node)
}

impl Parser {
    fn peek(&self) -> Option<char> {
        self.chars.get(self.at).copied()
    }

    fn eat(&mut self, c: char) -> bool {
        let found = self.peek() == Some(c);
        if found {
            self.at += 1;
        }
        found
    }

    fn alternation(&mut self) -> Result<Node, String> {
        let mut branches = vec![self.concat()?];
        while self.eat('|') {
            branches.push(self.concat()?);
        }
        Ok(match branches.len() {
            1 => branches.remove(0),
            _ => Node::Alt(branches),
        })
    }

    fn concat(&mut self) -> Result<Node, String> {
        let mut items = Vec::new();
        while let Some(c) = self.peek() {
            if c == '|' || c == ')' {
                break;
            }
            let atom = self.atom()?;
            items.push(self.repeat(atom)?);
        }
        Ok(Node::Concat(items))
    }

    fn atom(&mut self) -> Result<Node, String> {
        let start = self.at;
        let c = self.peek().unwrap_or('\0');
        self.at += 1;
        match c {
            '(' => self.group(),
            '[' => {
                let (class, next) = class::bracket(&self.chars, self.at)?;
                self.at = next;
                Ok(Node::Class(class))
            }
            '.' => Ok(Node::Any),
            '^' => Ok(Node::Assert(Assert::Start)),
            '$' => Ok(Node::Assert(Assert::End)),
            '\\' => self.escape(),
            '*' | '+' | '?' => Err(format!(
                "the {c} at {start} repeats nothing; escape it as \\{c}"
            )),
            _ => Ok(Node::Char(c)),
        }
    }

    fn group(&mut self) -> Result<Node, String> {
        let start = self.at - 1;
        self.nesting += 1;
        if self.nesting > MAX_NESTING {
            return Err(format!(
                "groups nest deeper than {MAX_NESTING}; simplify the pattern"
            ));
        }
        if self.chars.get(self.at..self.at + 2) == Some(&['?', ':']) {
            self.at += 2;
        }
        let inner = self.alternation()?;
        if !self.eat(')') {
            return Err(format!(
                "the group opened at {start} is never closed; add ) or escape the ("
            ));
        }
        self.nesting -= 1;
        Ok(inner)
    }

    fn escape(&mut self) -> Result<Node, String> {
        let Some(letter) = self.peek() else {
            return Err("the pattern ends with a lone \\; escape it as \\\\".to_string());
        };
        self.at += 1;
        if let Some(item) = class::shorthand(letter) {
            return Ok(Node::Class(Class::single(item)));
        }
        match letter {
            'b' => Ok(Node::Assert(Assert::Boundary)),
            'B' => Ok(Node::Assert(Assert::NotBoundary)),
            _ => Ok(Node::Char(class::literal(letter)?)),
        }
    }

    fn repeat(&mut self, atom: Node) -> Result<Node, String> {
        let (min, max) = match self.peek() {
            Some('*') => (0, None),
            Some('+') => (1, None),
            Some('?') => (0, Some(1)),
            Some('{') => match self.bounds()? {
                Some(bounds) => {
                    return Ok(self.lazy(Node::Repeat(Box::new(atom), bounds.0, bounds.1)));
                }
                None => return Ok(atom),
            },
            _ => return Ok(atom),
        };
        self.at += 1;
        Ok(self.lazy(Node::Repeat(Box::new(atom), min, max)))
    }

    fn lazy(&mut self, node: Node) -> Node {
        self.eat('?');
        node
    }

    fn bounds(&mut self) -> Result<Option<(u32, Option<u32>)>, String> {
        let rest: String = self.chars[self.at..].iter().collect();
        let Some(end) = rest.find('}') else {
            return Ok(None);
        };
        let inside = &rest[1..end];
        let (low, high) = match inside.split_once(',') {
            Some((low, high)) => (low, Some(high)),
            None => (inside, None),
        };
        let number = |text: &str| text.parse::<u32>().ok();
        let Some(min) = number(low) else {
            return Ok(None);
        };
        let max = match high {
            None => Some(min),
            Some("") => None,
            Some(text) => match number(text) {
                Some(max) => Some(max),
                None => return Ok(None),
            },
        };
        if max.is_some_and(|max| max < min) || min.max(max.unwrap_or(0)) > MAX_REPEAT {
            return Err(format!(
                "the repeat {{{inside}}} must have its smaller number first and stay up to {MAX_REPEAT}"
            ));
        }
        self.at += rest[..=end].chars().count();
        Ok(Some((min, max)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_plain_word_is_a_sequence_of_characters() {
        assert_eq!(
            parse("ab").unwrap(),
            Node::Concat(vec![Node::Char('a'), Node::Char('b')])
        );
    }

    #[test]
    fn quantifiers_bind_to_the_atom_before_them() {
        let Node::Concat(items) = parse("ab*").unwrap() else {
            panic!("expected a sequence");
        };
        assert_eq!(items[1], Node::Repeat(Box::new(Node::Char('b')), 0, None));
    }

    #[test]
    fn braces_that_are_not_a_repeat_stay_literal() {
        let Node::Concat(items) = parse("a{x}").unwrap() else {
            panic!("expected a sequence");
        };
        assert_eq!(items[1], Node::Char('{'));
    }

    #[test]
    fn bounded_repeats_read_both_numbers() {
        let Node::Concat(items) = parse("a{2,5}").unwrap() else {
            panic!("expected a sequence");
        };
        assert_eq!(
            items[0],
            Node::Repeat(Box::new(Node::Char('a')), 2, Some(5))
        );
    }

    #[test]
    fn broken_patterns_say_how_to_fix_them() {
        assert!(parse("(a").unwrap_err().contains("add )"));
        assert!(parse("a)").unwrap_err().contains("\\)"));
        assert!(parse("*a").unwrap_err().contains("repeats nothing"));
        assert!(
            parse("a{5,2}")
                .unwrap_err()
                .contains("smaller number first")
        );
        assert!(parse("\\q").unwrap_err().contains("not a known escape"));
        assert!(parse("a\\").unwrap_err().contains("lone"));
    }

    #[test]
    fn deep_nesting_is_refused_instead_of_overflowing() {
        let pattern = format!("{}a{}", "(".repeat(500), ")".repeat(500));
        assert!(parse(&pattern).unwrap_err().contains("nest deeper"));
    }
}
