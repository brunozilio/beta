use super::Session;
use sdk::{Block, Message, Role};

impl<'a> Session<'a> {
    pub fn resume(&mut self, id: &str, messages: Vec<Message>) -> Result<(), String> {
        if !crate::log::valid(id) {
            return Err(format!(
                "`{id}` is not a session id; pick one from the list"
            ));
        }
        self.rename(id.to_string());
        self.recall_folders(id);
        self.messages = messages;
        self.used = runtime::held(&self.spend).context(crate::engine::MAIN);
        self.told = super::told::Told::default();
        self.told.widened = self.folders.clone();
        self.fire(&sdk::hook::Event::SessionStart { resumed: true });
        Ok(())
    }

    pub fn rewind(&mut self) -> Result<Option<String>, String> {
        let asked = |message: &Message| match message.blocks.first() {
            Some(Block::Text(text)) if message.role == Role::User => Some(text.clone()),
            _ => None,
        };
        let found = self.messages.iter().enumerate().rev();
        let Some((at, text)) = found
            .filter_map(|(at, message)| Some((at, asked(message)?)))
            .next()
        else {
            return Ok(None);
        };
        self.messages.truncate(at);
        self.rewritten("rewind");
        Ok(Some(text))
    }
}
