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
mod tests {
    use super::*;
    use crate::theme::Level;

    fn plain() -> Theme {
        Theme::new(Level::Plain)
    }

    fn render(lines: &[&str]) -> Vec<Option<String>> {
        let theme = plain();
        let mut markdown = Markdown::new();
        lines
            .iter()
            .map(|line| markdown.line(&theme, line))
            .collect()
    }

    #[test]
    fn headings_render_their_text_in_bold() {
        let theme = Theme::new(Level::TrueColor);
        assert_eq!(render(&["# Title"]), vec![Some("Title".to_string())]);
        assert!(theme.bold("x").starts_with("\x1b[1m"));
        assert_eq!(render(&["#nospace"]), vec![Some("#nospace".to_string())]);
        assert_eq!(
            render(&["####### seven"]),
            vec![Some("####### seven".to_string())]
        );
    }

    #[test]
    fn bullets_become_dots_and_keep_indent() {
        assert_eq!(render(&["  - item"]), vec![Some("  • item".to_string())]);
        assert_eq!(render(&["* item"]), vec![Some("• item".to_string())]);
        assert_eq!(render(&["-item"]), vec![Some("-item".to_string())]);
    }

    #[test]
    fn quotes_get_a_bar() {
        assert_eq!(render(&["> hi"]), vec![Some("▎ hi".to_string())]);
        assert_eq!(render(&[">hi"]), vec![Some("▎ hi".to_string())]);
    }

    #[test]
    fn fences_toggle_and_their_lines_are_not_prose() {
        let lines = render(&["```rust", "let **x** = 1;", "```", "**done**"]);
        assert_eq!(
            lines,
            vec![
                None,
                Some("let **x** = 1;".to_string()),
                None,
                Some("done".to_string())
            ]
        );
    }

    #[test]
    fn inline_styles_strip_their_markers_in_plain_text() {
        let theme = plain();
        assert_eq!(inline(&theme, "a **b** `c` *d* e"), "a b c d e");
        assert_eq!(inline(&theme, "(*x*)"), "(x)");
    }

    #[test]
    fn inline_keeps_unbalanced_and_spaced_stars() {
        let theme = plain();
        assert_eq!(inline(&theme, "2 * 3 * 4"), "2 * 3 * 4");
        assert_eq!(inline(&theme, "**open"), "**open");
        assert_eq!(inline(&theme, "a*b*c"), "a*b*c");
    }

    #[test]
    fn inline_styles_use_escape_codes_when_coloured() {
        let theme = Theme::new(Level::Ansi16);
        assert_eq!(inline(&theme, "`c`"), "\x1b[94mc\x1b[39m");
        assert_eq!(inline(&theme, "**b**"), "\x1b[1mb\x1b[22m");
        assert_eq!(inline(&theme, "*i*"), "\x1b[3mi\x1b[23m");
    }

    #[test]
    fn inline_handles_multibyte_text() {
        assert_eq!(inline(&plain(), "é **ü** ☃"), "é ü ☃");
    }
}
