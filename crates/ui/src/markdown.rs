use super::theme::Theme;

#[derive(Debug, Default)]
pub struct Markdown {
    fenced: bool,
}

impl Markdown {
    pub fn new() -> Markdown {
        Markdown::default()
    }

    pub fn line(&mut self, theme: &Theme, line: &str) -> Option<String> {
        if line.trim_start().starts_with("```") {
            self.fenced = !self.fenced;
            return None;
        }
        if self.fenced {
            Some(theme.cyan(line))
        } else {
            Some(prose(theme, line))
        }
    }
}

fn heading(line: &str) -> Option<&str> {
    let hashes = line.bytes().take_while(|&b| b == b'#').count();
    if !(1..=6).contains(&hashes) {
        return None;
    }
    let rest = &line[hashes..];
    let body = rest.trim_start();
    (body.len() < rest.len()).then_some(body)
}

fn quote(line: &str) -> Option<&str> {
    let rest = line.strip_prefix('>')?;
    Some(rest.strip_prefix(char::is_whitespace).unwrap_or(rest))
}

fn bullet(line: &str) -> Option<String> {
    let indent = line.len() - line.trim_start().len();
    let marker = line[indent..].strip_prefix(['-', '*'])?;
    let body = marker.trim_start();
    (body.len() < marker.len()).then(|| format!("{}• {body}", &line[..indent]))
}

fn prose(theme: &Theme, line: &str) -> String {
    if let Some(body) = heading(line) {
        return theme.bold(&inline(theme, body));
    }
    if let Some(body) = quote(line) {
        return theme.dim(&format!("▎ {body}"));
    }
    let shown = bullet(line).unwrap_or_else(|| line.to_string());
    inline(theme, &shown)
}

fn code_span(rest: &str) -> Option<&str> {
    let inner = rest.strip_prefix('`')?;
    let body = &inner[..inner.find('`')?];
    (!body.is_empty()).then_some(body)
}

fn strong_span(rest: &str) -> Option<&str> {
    let inner = rest.strip_prefix("**")?;
    let body = &inner[..inner.find("**")?];
    (!body.is_empty() && !body.contains('*')).then_some(body)
}

fn emphasis_span(rest: &str, before: Option<char>) -> Option<&str> {
    let inner = rest.strip_prefix('*')?;
    if before.is_some_and(|c| !(c.is_whitespace() || c == '(')) {
        return None;
    }
    let first = inner.chars().next()?;
    if first == '*' || first.is_whitespace() {
        return None;
    }
    Some(&inner[..inner.find('*')?])
}

fn span(theme: &Theme, rest: &str, before: Option<char>) -> (String, usize) {
    if let Some(body) = code_span(rest) {
        return (theme.blue_bright(body), body.len() + 2);
    }
    if let Some(body) = strong_span(rest) {
        return (theme.bold(body), body.len() + 4);
    }
    if let Some(body) = emphasis_span(rest, before) {
        return (theme.italic(body), body.len() + 2);
    }
    let len = rest.chars().next().map_or(1, char::len_utf8);
    (rest[..len].to_string(), len)
}

pub fn inline(theme: &Theme, text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    let mut before: Option<char> = None;
    while !rest.is_empty() {
        let (piece, used) = span(theme, rest, before);
        out.push_str(&piece);
        before = rest[..used].chars().next_back();
        rest = &rest[used..];
    }
    out
}

#[cfg(test)]
mod tests;
