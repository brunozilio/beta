use std::str::Chars;

const ESC: char = '\u{1b}';
const BEL: char = '\u{7}';

pub fn strip(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        if c == ESC {
            skip_sequence(&mut chars);
        } else {
            out.push(c);
        }
    }
    out
}

pub fn as_shown(text: &str) -> String {
    strip(text)
        .split('\n')
        .map(|line| {
            let line = line.strip_suffix('\r').unwrap_or(line);
            line.rsplit('\r').next().unwrap_or(line)
        })
        .collect::<Vec<_>>()
        .join("\n")
}

pub(crate) fn skip_sequence(chars: &mut Chars) {
    match chars.next() {
        Some('[') => skip_through(chars, |c| ('\u{40}'..='\u{7e}').contains(&c)),
        Some(']' | 'P' | 'X' | '^' | '_') => skip_string(chars),
        Some(c) if ('\u{20}'..='\u{2f}').contains(&c) => {
            skip_through(chars, |c| ('\u{30}'..='\u{7e}').contains(&c));
        }
        _ => {}
    }
}

fn skip_through(chars: &mut Chars, is_end: impl Fn(char) -> bool) {
    for c in chars.by_ref() {
        if is_end(c) {
            return;
        }
    }
}

fn skip_string(chars: &mut Chars) {
    while let Some(c) = chars.next() {
        if c == BEL {
            return;
        }
        if c == ESC {
            chars.next();
            return;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::strip;

    #[test]
    fn removes_colour_cursor_and_title_sequences() {
        assert_eq!(strip("\u{1b}[31mred\u{1b}[0m"), "red");
        assert_eq!(strip("a\u{1b}[2K\u{1b}[1;5Hb"), "ab");
        assert_eq!(strip("\u{1b}]0;title\u{7}text"), "text");
        assert_eq!(strip("\u{1b}]8;;http://x\u{1b}\\link"), "link");
        assert_eq!(strip("\u{1b}(Bplain"), "plain");
    }

    #[test]
    fn keeps_plain_and_unicode_text() {
        assert_eq!(strip("héllo → ok\n"), "héllo → ok\n");
        assert_eq!(strip("a\u{1b}"), "a");
    }

    #[test]
    fn a_line_shows_what_its_last_carriage_return_left_and_loses_its_colours() {
        assert_eq!(
            super::as_shown("  0 %\r 50 %\r100 %\n\u{1b}[31mdone\u{1b}[0m\r\n"),
            "100 %\ndone\n"
        );
    }
}
