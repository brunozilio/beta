use super::Engine;
use crate::log::Log;
use sdk::Message;
use std::sync::atomic::Ordering;

impl Engine<'_> {
    fn log(&self) -> Log<'_> {
        Log {
            store: self.host.store,
        }
    }

    pub(crate) fn saved_up_to(&self, count: usize) {
        self.kept.store(count, Ordering::SeqCst);
    }

    pub(crate) fn keep(&self, messages: &[Message]) -> Result<(), String> {
        let from = self.kept.load(Ordering::SeqCst).min(messages.len());
        if from < messages.len() {
            self.log().append(self.conversation, &messages[from..])?;
            self.saved_up_to(messages.len());
        }
        Ok(())
    }

    pub(crate) fn rewrite(&self, messages: &[Message]) -> Result<(), String> {
        if self.tracked.is_some() {
            self.replaced(messages);
        } else {
            self.log().rewrite(self.conversation, messages)?;
        }
        self.saved_up_to(messages.len());
        Ok(())
    }
}
