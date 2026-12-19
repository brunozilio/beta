use regex::{Regex, escape};

#[derive(Debug, Clone)]
pub struct Glob(Regex);

impl Glob {
    pub fn new(pattern: &str) -> Result<Glob, String> {
        let anchored = pattern.trim_end_matches('/').contains('/');
        let body = translate(pattern.strip_prefix('/').unwrap_or(pattern));
        let prefix = if anchored { "" } else { "(.*/)?" };
        Regex::new(&format!("^{prefix}{body}$"), false)
            .map(Glob)
            .map_err(|problem| format!("{pattern:?} is not a valid glob: {problem}"))
    }

    pub fn matches(&self, relative: &str) -> bool {
        self.0.is_match(relative)
    }
}

fn translate(glob: &str) -> String {
    let chars: Vec<char> = glob.chars().collect();
    let mut out = String::new();
    let mut braces = 0usize;
    let mut at = 0;
    while at < chars.len() {
        let rest = &chars[at..];
        let after_slash = at == 0 || chars[at - 1] == '/';
        let (piece, used) = match rest {
            ['*', '*', '/', ..] if after_slash => ("(.*/)?".to_string(), 3),
            ['*', '*'] if after_slash => (".*".to_string(), 2),
            ['*', '*', ..] => ("[^/]*".to_string(), 2),
            ['*', ..] => ("[^/]*".to_string(), 1),
            ['?', ..] => ("[^/]".to_string(), 1),
            ['[', ..] => class(rest),
            ['\\', c, ..] => (escape(&c.to_string()), 2),
            ['{', ..] => {
                braces += 1;
                ("(".to_string(), 1)
            }
            [',', ..] if braces > 0 => ("|".to_string(), 1),
            ['}', ..] if braces > 0 => {
                braces -= 1;
                (")".to_string(), 1)
            }
            [c, ..] => (escape(&c.to_string()), 1),
            [] => break,
        };
        out.push_str(&piece);
        at += used;
    }
    out
}

fn class(rest: &[char]) -> (String, usize) {
    let mut inside = 1;
    if matches!(rest.get(inside), Some('!' | '^')) {
        inside += 1;
    }
    if rest.get(inside) == Some(&']') {
        inside += 1;
    }
    let Some(close) = (inside..rest.len()).find(|at| rest[*at] == ']') else {
        return ("\\[".to_string(), 1);
    };
    let mut out = String::from("[");
    for (offset, c) in rest[1..close].iter().enumerate() {
        match (offset, c) {
            (0, '!') => out.push('^'),
            (_, '\\' | '[') => {
                out.push('\\');
                out.push(*c);
            }
            _ => out.push(*c),
        }
    }
    out.push(']');
    (out, close + 1)
}

#[cfg(test)]
mod tests;
