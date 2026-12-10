use super::text::{closing, strip, width};
use super::{BRANCH, BULLET, ESC};
use crate::keys::escape_len;

pub fn wrap(text: &str, columns: usize) -> Vec<String> {
    let columns = columns.max(1);
    let chars: Vec<char> = text.chars().collect();
    let mut lines = Vec::new();
    let mut start = 0;
    while chars.len() - start > columns {
        let cut = (1..=columns)
            .rev()
            .find(|&k| chars[start + k] == ' ')
            .unwrap_or(columns);
        lines.push(chars[start..start + cut].iter().collect());
        start += cut;
        if chars.get(start) == Some(&' ') {
            start += 1;
        }
    }
    lines.push(chars[start..].iter().collect());
    lines
}

pub fn hang(text: &str, columns: usize) -> Vec<String> {
    let rows = fold(text, columns);
    if rows.len() < 2 {
        return rows;
    }
    let indent = hang_indent(text).min(columns / 2);
    let pad = " ".repeat(indent);
    let rest = without_lead_space(&rows[1..].concat());
    let mut out = vec![rows[0].clone()];
    out.extend(
        fold(&rest, columns - indent)
            .into_iter()
            .map(|row| format!("{pad}{row}")),
    );
    out
}

fn without_lead_space(text: &str) -> String {
    let mut styles = String::new();
    let mut rest = text;
    while rest.starts_with(ESC) {
        let len = escape_len(rest);
        styles.push_str(&rest[..len]);
        rest = &rest[len..];
    }
    format!("{styles}{}", rest.trim_start_matches(' '))
}

fn hang_indent(text: &str) -> usize {
    let plain = strip(text);
    let body = plain.trim_start_matches(' ');
    let lead = plain.len() - body.len();
    let marked = [BRANCH, BULLET].iter().find(|mark| body.starts_with(*mark));
    match marked {
        Some(mark) => {
            let after = &body[mark.len()..];
            lead + 1 + after.len() - after.trim_start_matches(' ').len()
        }
        None => lead,
    }
}

pub fn fold(text: &str, columns: usize) -> Vec<String> {
    let columns = columns.max(1);
    if width(text) <= columns {
        return vec![text.to_string()];
    }
    let mut rows = Vec::new();
    let mut styles = String::new();
    let mut row = String::new();
    let mut shown = 0;
    let mut rest = text;
    while let Some(c) = rest.chars().next() {
        let len = if c == ESC {
            escape_len(rest)
        } else {
            c.len_utf8()
        };
        if c == ESC {
            styles.push_str(&rest[..len]);
        } else if shown == columns {
            row.push_str(&closing(&styles));
            rows.push(std::mem::replace(&mut row, styles.clone()));
            shown = 0;
        }
        shown += usize::from(c != ESC);
        row.push_str(&rest[..len]);
        rest = &rest[len..];
    }
    rows.push(row);
    rows
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_hung_row_does_not_start_with_the_space_it_broke_at() {
        let rows = hang("  ⎿  abcdefghij klmnop", 15);
        assert_eq!(rows[1], "     klmnop");
    }

    #[test]
    fn a_folded_link_is_one_link_on_every_row_and_closed_at_each_cut() {
        let link = crate::theme::Theme::new(crate::theme::Level::Ansi16).link("https://a.test/xyz");
        let rows = fold(&format!("go {link}"), 10);
        assert_eq!(
            rows.iter().map(|row| strip(row)).collect::<Vec<_>>(),
            vec!["go https:/", "/a.test/xy", "z"]
        );
        let open = &link[..link.find("\x1b\\").unwrap_or(0) + 2];
        for row in &rows {
            assert!(row.contains(open));
            assert!(row.ends_with(super::super::LINK_OFF));
        }
    }

    #[test]
    fn fold_cuts_long_rows_and_carries_the_style_over() {
        assert_eq!(fold("abc", 3), vec!["abc"]);
        assert_eq!(fold("abcdefg", 3), vec!["abc\x1b[0m", "def\x1b[0m", "g"]);
        assert_eq!(
            fold("\x1b[1mabcd\x1b[22m", 3),
            vec!["\x1b[1mabc\x1b[0m", "\x1b[1md\x1b[22m"]
        );
    }

    #[test]
    fn wrap_breaks_at_the_last_space_that_fits() {
        assert_eq!(wrap("hello world foo", 7), vec!["hello", "world", "foo"]);
    }

    #[test]
    fn wrap_cuts_long_words_and_keeps_empty_text() {
        assert_eq!(wrap("abcdefghij", 4), vec!["abcd", "efgh", "ij"]);
        assert_eq!(wrap("", 4), vec![""]);
        assert_eq!(wrap("ab", 0), vec!["a", "b"]);
    }
}
