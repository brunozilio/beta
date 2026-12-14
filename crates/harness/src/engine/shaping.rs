use super::{Engine, Seat};
use runtime::{Piece, Shape, Stream};
use sdk::Turn;
use sdk::hook::{Event, Update};

pub(crate) struct Shaping<'s> {
    engine: &'s Engine<'s>,
    seat: Seat<'s>,
}

impl Shape for Shaping<'_> {
    fn request(&self, turn: &mut Turn) -> Result<(), String> {
        if !self.engine.hooked("ModelRequest") {
            return Ok(());
        }
        let event = Event::ModelRequest {
            system: &turn.system,
            messages: &turn.messages,
        };
        let answer = self.engine.fire(&self.seat, &event);
        if let Some(reason) = answer.block {
            return Err(reason);
        }
        if let Some(Update::Request { system, messages }) = answer.update {
            if let Some(system) = system {
                turn.system = system;
            }
            if let Some(messages) = messages {
                turn.messages = messages;
            }
        }
        Ok(())
    }

    fn piece(&self, kind: Stream, text: &str, last: bool) -> Option<Piece> {
        if !self.engine.hooked("ModelStream") {
            return None;
        }
        let event = Event::ModelStream { kind, text, last };
        match self.engine.fire(&self.seat, &event).update {
            Some(Update::Text(text)) => Some(Piece::Both(text)),
            Some(Update::Shown(text)) => Some(Piece::Shown(text)),
            _ => None,
        }
    }
}

impl<'s> Engine<'s> {
    pub(crate) fn shaping(&'s self, seat: Seat<'s>) -> Option<Shaping<'s>> {
        let shapes = self.hooked("ModelRequest") || self.hooked("ModelStream");
        shapes.then_some(Shaping { engine: self, seat })
    }
}
