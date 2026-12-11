use super::Engine;
use crate::codec::{object, string};
use crate::compact::estimate;
use crate::context::{ContextFile, Tracked, adopt};
use crate::log::{Log, RECORD};
use json::Value;
use runtime::held;
use sdk::{Block, Kind, Message, Refusal, Role, Show};

const KIND: &str = "context_edit";

fn noted(messages: &mut [Message], note: String) {
    match messages.last_mut() {
        Some(last) if last.role == Role::User => last.blocks.push(Block::Reminder(note)),
        _ => {}
    }
}

fn number(value: usize) -> Value {
    Value::Number(value as f64)
}

fn tokens(messages: &[Message]) -> Value {
    Value::Number(estimate(messages) as f64)
}

impl Engine<'_> {
    fn context_file(&self) -> ContextFile<'_> {
        ContextFile {
            files: self.host.files,
            home: &self.host.home,
        }
    }

    fn filled(&self, text: &str, holes: &[(&str, &str)]) -> String {
        let path = self.context_file().path(self.conversation);
        let mut text = sys::brand::fill(text).replace("{file}", &path.unwrap_or_default());
        for (hole, value) in holes {
            text = text.replace(hole, value);
        }
        text
    }

    fn record(&self, mut fields: Vec<(&str, Value)>) {
        fields.insert(0, (RECORD, string(KIND)));
        fields.insert(1, ("at", Value::Number(self.host.clock.now_ms() as f64)));
        let log = Log {
            store: self.host.store,
        };
        let _ = log.recorded(self.conversation, &object(fields));
    }

    fn rewritten(&self, tracked: &mut Tracked, messages: &[Message]) {
        let file = self.context_file();
        if let Err(problem) = file.mirror(self.conversation, messages, tracked) {
            self.host.front.show(&Show::Note(&problem));
        }
    }

    pub(crate) fn granted(&self) -> Option<String> {
        self.tracked?;
        self.context_file().granted(self.conversation)
    }

    pub(crate) fn own(&self, path: &str) -> bool {
        let Some(granted) = self.granted() else {
            return false;
        };
        let named = self.context_file().path(self.conversation);
        named.is_ok_and(|named| named == path) || self.host.files.real(path) == granted
    }

    pub(crate) fn editing_prompt(&self) -> String {
        match self.tracked {
            Some(_) => self.filled(self.parts.prompts.context_file, &[]),
            None => String::new(),
        }
    }

    pub(crate) fn point(&self, messages: &mut [Message]) {
        if self.tracked.is_none() {
            return;
        }
        let note = self.filled(self.parts.prompts.context_path, &[]);
        let Some(first) = messages
            .iter_mut()
            .find(|message| message.role == Role::User)
        else {
            return;
        };
        let pointed = |block: &Block| matches!(block, Block::Reminder(said) if *said == note);
        if !first.blocks.iter().any(pointed) {
            first.blocks.push(Block::Reminder(note));
        }
    }

    pub(crate) fn mirror(&self, messages: &[Message]) {
        let Some(lock) = self.tracked else {
            return;
        };
        let mut tracked = held(lock);
        if self
            .context_file()
            .edited(self.conversation, &tracked)
            .is_none()
        {
            self.rewritten(&mut tracked, messages);
        }
    }

    pub(crate) fn replaced(&self, messages: &[Message]) {
        if let Some(lock) = self.tracked {
            self.rewritten(&mut held(lock), messages);
        }
    }

    pub(crate) fn adopt_edit(&self, messages: &mut Vec<Message>) {
        let Some(lock) = self.tracked else {
            return;
        };
        let _ = self.keep(messages);
        let mut tracked = held(lock);
        let Some(text) = self.context_file().edited(self.conversation, &tracked) else {
            return;
        };
        match adopt(&text, messages, tracked.count) {
            Ok(adopted) => {
                let before = std::mem::replace(messages, adopted);
                let (from, to) = (before.len().to_string(), messages.len().to_string());
                let holes = [("{before}", from.as_str()), ("{after}", to.as_str())];
                noted(
                    messages,
                    self.filled(self.parts.prompts.context_loaded, &holes),
                );
                self.saved_up_to(messages.len());
                self.record(vec![
                    ("messages_before", number(before.len())),
                    ("messages_after", number(messages.len())),
                    ("tokens_before", tokens(&before)),
                    ("tokens_after", tokens(messages)),
                ]);
                self.host.front.show(&Show::Note(&format!(
                    "The agent edited its context: {from} -> {to} messages"
                )));
                tracked.edits += 1;
                tracked.before = Some(before);
            }
            Err(reason) => {
                let holes = [("{reason}", reason.as_str())];
                noted(
                    messages,
                    self.filled(self.parts.prompts.context_invalid, &holes),
                );
                self.record(vec![("refused", string(&reason))]);
                self.host.front.show(&Show::Note(&format!(
                    "The agent's edited context was not loaded: {reason}"
                )));
            }
        }
        self.rewritten(&mut tracked, messages);
    }

    pub(crate) fn answered(&self, accepted: bool) {
        let Some(lock) = self.tracked else {
            return;
        };
        let mut tracked = held(lock);
        if accepted && tracked.before.take().is_some() {
            let _ = self.context_file().keep_good(self.conversation);
        }
    }

    pub(crate) fn restore(&self, messages: &mut Vec<Message>, refusal: &Refusal) -> bool {
        let Some(lock) = self.tracked else {
            return false;
        };
        let mut tracked = held(lock);
        if refusal.kind != Kind::Provider {
            return false;
        }
        let Some(before) = tracked.before.take() else {
            return false;
        };
        *messages = before;
        let reason = refusal.to_string();
        let holes = [("{reason}", reason.as_str())];
        noted(
            messages,
            self.filled(self.parts.prompts.context_refused, &holes),
        );
        self.saved_up_to(messages.len());
        self.record(vec![("rejected", string(&reason))]);
        self.rewritten(&mut tracked, messages);
        true
    }
}
