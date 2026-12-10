use std::ops::Range;

use sys::diff::{Op, script};

const REWRITTEN: f32 = 0.6;

pub(super) fn emphasis(lines: &[(char, String)]) -> Vec<Vec<Range<usize>>> {
    let mut out = vec![Vec::new(); lines.len()];
    let mut at = 0;
    while at < lines.len() {
        let start = at;
        at += lines[at..]
            .iter()
            .take_while(|(sign, _)| *sign == '-')
            .count();
        let middle = at;
        at += lines[at..]
            .iter()
            .take_while(|(sign, _)| *sign == '+')
            .count();
        let pairs = (middle - start).min(at - middle);
        for offset in 0..pairs {
            let (old, new) = changed(&lines[start + offset].1, &lines[middle + offset].1);
            out[start + offset] = old;
            out[middle + offset] = new;
        }
        at = at.max(start + 1);
    }
    out
}

fn changed(old: &str, new: &str) -> (Vec<Range<usize>>, Vec<Range<usize>>) {
    let (a, b) = (words(old), words(new));
    let a_text: Vec<&str> = a.iter().map(|range| &old[range.clone()]).collect();
    let b_text: Vec<&str> = b.iter().map(|range| &new[range.clone()]).collect();
    let (mut old_ranges, mut new_ranges) = (Vec::new(), Vec::new());
    let (mut i, mut j) = (0, 0);
    for op in script(&a_text, &b_text) {
        match op {
            Op::Keep => (i, j) = (i + 1, j + 1),
            Op::Delete => {
                join(&mut old_ranges, a[i].clone(), old);
                i += 1;
            }
            Op::Insert => {
                join(&mut new_ranges, b[j].clone(), new);
                j += 1;
            }
        }
    }
    if rewritten(&old_ranges, old) || rewritten(&new_ranges, new) {
        return (Vec::new(), Vec::new());
    }
    (old_ranges, new_ranges)
}

fn join(ranges: &mut Vec<Range<usize>>, next: Range<usize>, text: &str) {
    if let Some(last) = ranges.last_mut()
        && text[last.end..next.start].trim().is_empty()
    {
        last.end = next.end;
        return;
    }
    if !text[next.clone()].trim().is_empty() {
        ranges.push(next);
    }
}

fn rewritten(ranges: &[Range<usize>], text: &str) -> bool {
    let total = text.trim().len();
    let changed: usize = ranges
        .iter()
        .map(|range| text[range.clone()].trim().len())
        .sum();
    total > 0 && changed as f32 > total as f32 * REWRITTEN
}

fn words(text: &str) -> Vec<Range<usize>> {
    let mut out = Vec::new();
    let mut chars = text.char_indices().peekable();
    while let Some((start, c)) = chars.next() {
        let group = class(c);
        let mut end = start + c.len_utf8();
        if group != 2 {
            while let Some((at, next)) = chars.next_if(|(_, next)| class(*next) == group) {
                end = at + next.len_utf8();
            }
        }
        out.push(start..end);
    }
    out
}

fn class(c: char) -> u8 {
    if c.is_alphanumeric() || c == '_' {
        0
    } else if c.is_whitespace() {
        1
    } else {
        2
    }
}

#[cfg(test)]
mod tests {
    use super::changed;

    #[test]
    fn only_the_changed_words_are_emphasised() {
        let (old, new) = changed("let x = old(1);", "let x = new(1);");
        let spans = |ranges: Vec<std::ops::Range<usize>>| {
            ranges.iter().map(|r| (r.start, r.end)).collect::<Vec<_>>()
        };
        assert_eq!((spans(old), spans(new)), (vec![(8, 11)], vec![(8, 11)]));
        let (old, new) = changed("abc", "xyz");
        assert!(old.is_empty() && new.is_empty());
    }
}
