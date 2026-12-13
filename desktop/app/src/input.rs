//! The editor takes its text from the system's input, not from raw keys,
//! so accents, dead keys, IME composition, dictation and the emoji picker
//! work as in any other field.

use crate::root::Root;
use desk::ime::{range_from_utf16, range_to_utf16};
use gpui::{Bounds, Context, EntityInputHandler, Pixels, Point, UTF16Selection, Window};
use std::ops::Range;

impl EntityInputHandler for Root {
    fn text_for_range(
        &mut self,
        range: Range<usize>,
        adjusted: &mut Option<Range<usize>>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<String> {
        let text = &self.draft.text;
        let bytes = range_from_utf16(text, &range);
        adjusted.replace(range_to_utf16(text, &bytes));
        Some(text[bytes].to_string())
    }

    fn selected_text_range(
        &mut self,
        _ignore_disabled_input: bool,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        let cursor = self.draft.cursor;
        let range = self.draft.selection().unwrap_or(cursor..cursor);
        Some(UTF16Selection {
            range: range_to_utf16(&self.draft.text, &range),
            reversed: self.draft.anchor.is_some_and(|anchor| anchor > cursor),
        })
    }

    fn marked_text_range(
        &self,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<Range<usize>> {
        let marked = self.composing.marked.as_ref()?;
        Some(range_to_utf16(&self.draft.text, marked))
    }

    fn unmark_text(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        self.composing.marked = None;
        cx.notify();
    }

    fn replace_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        text: &str,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(palette) = self.palette.as_mut() {
            palette.query.push_str(text);
            palette.selected = 0;
        } else {
            self.composing
                .replace(&mut self.draft, range.as_ref(), text);
            self.recalled = None;
            self.unsuggested = false;
            self.suggested = 0;
            if matches!(
                self.draft.completing(),
                Some((desk::draft::Completing::Mention, _))
            ) {
                self.know_files();
            }
        }
        cx.notify();
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        text: &str,
        selected: Option<Range<usize>>,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.composing
            .mark(&mut self.draft, range.as_ref(), text, selected.as_ref());
        cx.notify();
    }

    fn bounds_for_range(
        &mut self,
        _range: Range<usize>,
        element: Bounds<Pixels>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        Some(element)
    }

    fn character_index_for_point(
        &mut self,
        _point: Point<Pixels>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<usize> {
        None
    }

    fn text_length_utf16(
        &mut self,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<usize> {
        Some(self.draft.text.encode_utf16().count())
    }
}
