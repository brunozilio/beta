use crate::chat::TAGS;

pub const MARK: char = '\u{FDD0}';

pub fn hold_partial<'a>(text: &'a str, markers: &[&str]) -> (&'a str, &'a str) {
    let longest = markers.iter().map(|marker| marker.len()).max().unwrap_or(0);
    for length in (1..=text.len().min(longest.saturating_sub(1))).rev() {
        let at = text.len() - length;
        let Some(tail) = text.get(at..) else {
            continue;
        };
        if markers
            .iter()
            .any(|marker| length < marker.len() && marker.starts_with(tail))
        {
            return text.split_at(at);
        }
    }
    (text, "")
}

pub fn unmark(text: &str) -> String {
    text.replace(MARK, "")
}

fn spelled(text: &str) -> Vec<usize> {
    let mut marks = Vec::new();
    let mut at = 0;
    while let Some(rest) = text.get(at..).filter(|rest| !rest.is_empty()) {
        let mut tags: Vec<&str> = TAGS
            .iter()
            .copied()
            .filter(|tag| rest.starts_with(tag))
            .collect();
        tags.sort_by_key(|tag| std::cmp::Reverse(tag.len()));
        match tags.first() {
            Some(tag) => {
                marks.push(at + 1);
                at += tag.len();
            }
            None => at += rest.chars().next().map_or(1, char::len_utf8),
        }
    }
    marks
}

fn marked(text: &str, marks: &[usize]) -> String {
    let mut out = String::with_capacity(text.len() + marks.len() * 3);
    let mut at = 0;
    for mark in marks.iter().copied().filter(|mark| *mark <= text.len()) {
        out.push_str(text.get(at..mark).unwrap_or_default());
        out.push(MARK);
        at = mark;
    }
    out.push_str(text.get(at..).unwrap_or_default());
    out
}

#[derive(Default)]
pub struct Marker {
    held: String,
}

impl Marker {
    pub fn put(&mut self, text: &str, tag: bool) -> String {
        let held = std::mem::take(&mut self.held);
        let whole = format!("{held}{text}");
        if tag {
            let first = held.chars().next().map_or(0, char::len_utf8);
            let marks = if held.is_empty() { vec![] } else { vec![first] };
            return marked(&whole, &marks);
        }
        let marks = spelled(&whole);
        let (ready, rest) = hold_partial(&whole, &TAGS);
        self.held = rest.to_string();
        marked(ready, &marks)
    }

    pub fn flush(&mut self) -> String {
        std::mem::take(&mut self.held)
    }
}
