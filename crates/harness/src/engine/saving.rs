use super::Engine;
use sdk::Message;
use sdk::hook::Event;
use std::sync::atomic::Ordering;

impl Engine<'_> {
    pub(crate) fn saved_up_to(&self, count: usize) {
        self.kept.store(count, Ordering::SeqCst);
    }

    pub(crate) fn keep(&self, messages: &[Message]) -> Result<(), String> {
        let from = self.kept.load(Ordering::SeqCst).min(messages.len());
        if from < messages.len() {
            let event = Event::MessagesAppended {
                messages: &messages[from..],
            };
            let answer = self.fire(&self.seat(messages), &event);
            if let Some(reason) = answer.block {
                return Err(reason);
            }
            self.saved_up_to(messages.len());
        }
        Ok(())
    }
}
