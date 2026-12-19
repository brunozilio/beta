use super::Session;
use super::prompted::hooked;
use sdk::Refusal;

impl<'a> Session<'a> {
    pub fn compact(&mut self, focus: &str) -> Result<bool, Refusal> {
        let window = self.window();
        let mut messages = std::mem::take(&mut self.messages);
        let event = sdk::hook::Event::Compact { focus, window };
        let by_hook = self.with_engine(|engine| hooked(engine, &mut messages, &event));
        self.messages = messages;
        if !by_hook?.map_err(Refusal::from)? {
            return Ok(false);
        }
        self.used = sdk::estimate(&self.messages);
        Ok(true)
    }
}
