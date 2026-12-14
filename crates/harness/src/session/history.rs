use super::Session;
use sdk::spend::{Call, Spend};
use sdk::{Block, Message, Role};

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Resumed {
    pub messages: Vec<Message>,
    pub calls: Vec<Call>,
    pub folders: Vec<String>,
}

impl<'a> Session<'a> {
    pub fn resume(&mut self, id: &str, resumed: Resumed) -> Result<(), String> {
        if !crate::ids::valid(id) {
            return Err(format!(
                "`{id}` is not a session id; pick one from the list"
            ));
        }
        self.rename(id.to_string());
        *runtime::held(&self.spend) = Spend::new(resumed.calls);
        self.recall_folders(resumed.folders);
        self.messages = resumed.messages;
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
