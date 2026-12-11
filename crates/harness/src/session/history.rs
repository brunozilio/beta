use super::Session;
use crate::log::Summary;
use sdk::{Block, Message, Role};

impl<'a> Session<'a> {
    pub fn sessions(&self) -> Vec<Summary> {
        self.log().list()
    }

    pub fn title(&self) -> String {
        self.log().heading(&self.id, &self.messages)
    }

    pub fn resume(&mut self, id: &str) -> Result<(), String> {
        let logged = self.log().load(id)?;
        let edited = self.saved.context_editing;
        let kept = edited.then(|| self.context_file().load(id)).flatten();
        self.messages = kept.unwrap_or(logged);
        self.rename(id.to_string());
        if edited {
            self.mirror()?;
        }
        self.used = 0;
        self.told = super::told::Told::unknown();
        self.parts.begin();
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
        match self.saved.context_editing {
            true => self.mirror()?,
            false => self.log().rewrite(&self.id, &self.messages)?,
        }
        Ok(Some(text))
    }

    pub fn transcript(&self) -> Vec<Message> {
        if !self.saved.context_editing {
            return self.messages.clone();
        }
        let logged = self.log().load(&self.id).unwrap_or_default();
        match logged.is_empty() {
            true => self.messages.clone(),
            false => logged,
        }
    }
}
