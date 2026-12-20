mod class;
mod compile;
mod parse;
mod vm;

use compile::Inst;
use parse::Node;

const SPECIAL: &str = "\\.+*?()|[]{}^$";

#[derive(Debug, Clone)]
pub struct Regex {
    program: Vec<Inst>,
    needle: Option<String>,
    exact: bool,
    ignore_case: bool,
}

impl Regex {
    pub fn new(pattern: &str, ignore_case: bool) -> Result<Regex, String> {
        let node = parse::parse(pattern)?;
        let program = compile::compile(&node, ignore_case)?;
        let (needle, exact) = match ignore_case {
            true => (None, false),
            false => needle(&node),
        };
        Ok(Regex {
            program,
            needle,
            exact,
            ignore_case,
        })
    }

    pub fn is_match(&self, text: &str) -> bool {
        let mut fuel = usize::MAX;
        self.is_match_within(text, &mut fuel).unwrap_or(false)
    }

    pub fn is_match_within(&self, text: &str, fuel: &mut usize) -> Result<bool, String> {
        if let Some(needle) = &self.needle {
            if !text.contains(needle.as_str()) {
                return Ok(false);
            }
            if self.exact {
                return Ok(true);
            }
        }
        vm::run(&self.program, text, self.ignore_case, fuel).ok_or_else(|| {
            "the pattern needs too much work on this text; use a simpler pattern, fewer repeats or a narrower path".to_string()
        })
    }
}

pub fn escape(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len());
    for c in text.chars() {
        if SPECIAL.contains(c) {
            escaped.push('\\');
        }
        escaped.push(c);
    }
    escaped
}

fn needle(node: &Node) -> (Option<String>, bool) {
    let items = match node {
        Node::Concat(items) => items.as_slice(),
        Node::Char(_) => std::slice::from_ref(node),
        _ => return (None, false),
    };
    let mut best = String::new();
    let mut run = String::new();
    for item in items {
        match item {
            Node::Char(c) => run.push(*c),
            _ => run.clear(),
        }
        if run.len() > best.len() {
            best = run.clone();
        }
    }
    let exact = !items.is_empty() && best.chars().count() == items.len();
    match best.is_empty() {
        true => (None, false),
        false => (Some(best), exact),
    }
}

#[cfg(test)]
mod tests;
