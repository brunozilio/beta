use std::ops::Range;

use super::{ESC, LINK_OFF, LINK_ON, RESET, SELECT_ON};
use crate::keys::escape_len;

pub fn strip(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(c) = rest.chars().next() {
        if c == ESC {
            rest = &rest[escape_len(rest)..];
        } else {
            out.push(c);
            rest = &rest[c.len_utf8()..];
        }
    }
    out
}

pub fn width(text: &str) -> usize {
    strip(text).chars().count()
}

pub fn clip(text: &str, max: usize) -> String {
    if width(text) <= max {
        return text.to_string();
    }
    let keep = max.saturating_sub(1);
    let mut out = String::new();
    let mut shown = 0;
    let mut rest = text;
    while let Some(c) = rest.chars().next().filter(|_| shown < keep) {
        if c == ESC {
            let len = escape_len(rest);
            out.push_str(&rest[..len]);
            rest = &rest[len..];
        } else {
            out.push(c);
            shown += 1;
            rest = &rest[c.len_utf8()..];
        }
    }
    out.push('…');
    if text.contains(ESC) {
        out.push_str(&closing(text));
    }
    out
}

pub(super) fn closing(styles: &str) -> String {
    if styles.contains(LINK_ON) {
        format!("{RESET}{LINK_OFF}")
    } else {
        RESET.to_string()
    }
}

pub fn fit(text: &str, columns: usize) -> String {
    if width(text) > columns {
        clip(&strip(text), columns)
    } else {
        text.to_string()
    }
}

pub fn highlight(line: &str, from: usize, to: usize) -> String {
    let mut out = String::with_capacity(line.len() + 16);
    let mut seen = String::new();
    let mut on = false;
    let mut shown = 0;
    let mut rest = line;
    while let Some(c) = rest.chars().next() {
        let len = if c == ESC {
            escape_len(rest)
        } else {
            c.len_utf8()
        };
        let piece = &rest[..len];
        rest = &rest[len..];
        if c == ESC {
            seen.push_str(piece);
            if !on {
                out.push_str(piece);
            }
            continue;
        }
        if shown == from && from < to {
            out.push_str(SELECT_ON);
            on = true;
        }
        out.push_str(piece);
        shown += 1;
        if on && shown == to {
            out.push_str(RESET);
            out.push_str(&seen);
            on = false;
        }
    }
    if on {
        out.push_str(RESET);
    }
    out
}

pub fn pad(line: &str, columns: usize) -> String {
    format!("{line}{}", " ".repeat(columns.saturating_sub(width(line))))
}

pub fn spread(left: &str, right: &str, columns: usize) -> String {
    let used = width(left) + width(right);
    if columns > used {
        format!("{left}{}{right}", " ".repeat(columns - used))
    } else {
        left.to_string()
    }
}

pub fn format_tokens(tokens: u64) -> String {
    if tokens < 1000 {
        tokens.to_string()
    } else if tokens >= 1_000_000 {
        let millions = format!("{:.1}", tokens as f64 / 1_000_000.0);
        format!("{}m", millions.trim_end_matches(".0"))
    } else {
        format!("{:.1}k", tokens as f64 / 1000.0)
    }
}

pub fn plural(count: usize, noun: &str) -> String {
    let suffix = if count == 1 { "" } else { "s" };
    format!("{count} {noun}{suffix}")
}

pub fn window_around(len: usize, selected: usize, size: usize) -> Range<usize> {
    let wanted = selected as isize - (size / 2) as isize;
    let last = len as isize - size as isize;
    let start = wanted.min(last).max(0) as usize;
    start..(start + size).min(len)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strip_and_width_ignore_escape_codes() {
        let styled = "\x1b[1mhi\x1b[22m";
        assert_eq!(strip(styled), "hi");
        assert_eq!(width(styled), 2);
        assert_eq!(width("é⏺"), 2);
    }

    #[test]
    fn clip_marks_the_cut_with_an_ellipsis() {
        assert_eq!(clip("abcdefgh", 5), "abcd…");
        assert_eq!(clip("abc", 5), "abc");
        assert_eq!(clip("abc", 0), "…");
    }

    #[test]
    fn clip_closes_a_link_it_cuts() {
        let clipped = clip(
            "\x1b]8;;https://a.test\x1b\\https://a.test\x1b]8;;\x1b\\",
            5,
        );
        assert!(clipped.ends_with(&format!("…{RESET}{LINK_OFF}")));
        assert_eq!(strip(&clipped), "http…");
    }

    #[test]
    fn clip_keeps_escape_codes_and_resets_them() {
        assert_eq!(clip("\x1b[2mabcdef\x1b[22m", 3), "\x1b[2mab…\x1b[0m");
    }

    #[test]
    fn fit_strips_styles_only_when_cutting() {
        assert_eq!(fit("\x1b[2mab\x1b[22m", 5), "\x1b[2mab\x1b[22m");
        assert_eq!(fit("\x1b[2mabcdef\x1b[22m", 3), "ab…");
    }

    #[test]
    fn tokens_and_plurals() {
        assert_eq!(format_tokens(999), "999");
        assert_eq!(format_tokens(1500), "1.5k");
        assert_eq!(format_tokens(1_000_000), "1m");
        assert_eq!(format_tokens(1_250_000), "1.2m");
        assert_eq!(plural(1, "line"), "1 line");
        assert_eq!(plural(2, "file"), "2 files");
    }

    #[test]
    fn highlight_inverts_the_chosen_columns_in_one_plain_style() {
        assert_eq!(highlight("abcdef", 1, 3), "a\x1b[0m\x1b[7mbc\x1b[0mdef");
        assert_eq!(highlight("abc", 1, usize::MAX), "a\x1b[0m\x1b[7mbc\x1b[0m");
        assert_eq!(highlight("abc", 5, 9), "abc");
        assert_eq!(highlight("abc", 2, 2), "abc");
        assert_eq!(
            highlight("\x1b[36mab\x1b[39mc", 1, 2),
            "\x1b[36ma\x1b[0m\x1b[7mb\x1b[0m\x1b[36m\x1b[39mc"
        );
    }

    #[test]
    fn spread_puts_the_right_text_at_the_edge_when_it_fits() {
        assert_eq!(spread("ab", "cd", 10), "ab      cd");
        assert_eq!(spread("ab", "cd", 4), "ab");
    }

    #[test]
    fn window_keeps_the_selection_inside_the_visible_rows() {
        assert_eq!(window_around(10, 9, 8), 2..10);
        assert_eq!(window_around(3, 0, 8), 0..3);
        assert_eq!(window_around(10, 0, 8), 0..8);
    }
}
