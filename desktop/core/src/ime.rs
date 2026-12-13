//! What the system's text input (IME, dead keys, dictation, emoji picker)
//! needs from the editor: ranges in UTF-16, as the platforms count them,
//! and the text being composed ("marked").

use crate::draft::Draft;
use std::ops::Range;

pub fn to_utf16(text: &str, offset: usize) -> usize {
    text[..offset.min(text.len())].encode_utf16().count()
}

pub fn from_utf16(text: &str, offset: usize) -> usize {
    let mut counted = 0;
    for (at, each) in text.char_indices() {
        if counted >= offset {
            return at;
        }
        counted += each.len_utf16();
    }
    text.len()
}

pub fn range_to_utf16(text: &str, range: &Range<usize>) -> Range<usize> {
    to_utf16(text, range.start)..to_utf16(text, range.end)
}

pub fn range_from_utf16(text: &str, range: &Range<usize>) -> Range<usize> {
    from_utf16(text, range.start)..from_utf16(text, range.end)
}

/// The editor as the input system sees it: its draft and the composed part.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Composing {
    pub marked: Option<Range<usize>>,
}

impl Composing {
    fn target(&self, draft: &Draft, range: Option<&Range<usize>>) -> Range<usize> {
        range
            .map(|range| range_from_utf16(&draft.text, range))
            .or_else(|| self.marked.clone())
            .or_else(|| draft.selection())
            .unwrap_or(draft.cursor..draft.cursor)
    }

    /// Text the system typed: replaces the composed part, or the range it names.
    pub fn replace(&mut self, draft: &mut Draft, range: Option<&Range<usize>>, text: &str) {
        let target = self.target(draft, range);
        draft.text.replace_range(target.clone(), text);
        draft.cursor = target.start + text.len();
        draft.anchor = None;
        self.marked = None;
    }

    /// Text still being composed: shown in the draft, marked, until it is committed.
    pub fn mark(
        &mut self,
        draft: &mut Draft,
        range: Option<&Range<usize>>,
        text: &str,
        selected: Option<&Range<usize>>,
    ) {
        let target = self.target(draft, range);
        draft.text.replace_range(target.clone(), text);
        self.marked = (!text.is_empty()).then(|| target.start..target.start + text.len());
        draft.anchor = None;
        draft.cursor = match selected {
            Some(selected) => {
                let start = to_utf16(&draft.text, target.start);
                from_utf16(
                    &draft.text,
                    start + selected.end.min(text.encode_utf16().count()),
                )
            }
            None => target.start + text.len(),
        };
    }
}

#[cfg(test)]
mod tests;
