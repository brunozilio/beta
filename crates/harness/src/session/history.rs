use super::Session;
use crate::log::Summary;
use sdk::{Block, Message, Role};

impl<'a> Session<'a> {
    pub fn sessions(&self) -> Vec<Summary> {
        self.log().list(&self.host.root)
    }

    pub fn title(&self) -> String {
        self.log().heading(&self.id, &self.messages)
    }

    pub fn resume(&mut self, id: &str) -> Result<(), String> {
        let messages = self.log().load(id)?;
        self.rename(id.to_string());
        self.recall_folders(id);
        self.messages = messages;
        self.used = runtime::held(&self.spend).context(crate::engine::MAIN);
        self.told = super::told::Told::unknown();
        self.told.widened = self.folders.clone();
        self.parts.begin();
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
        self.log().rewrite(&self.id, &self.messages)?;
        self.rewritten("rewind");
        Ok(Some(text))
    }
}
