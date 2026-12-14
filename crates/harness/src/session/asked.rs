use super::Session;
use sdk::hook::Llm;

impl Session<'_> {
    pub fn llm(&mut self, request: Llm) -> Result<String, String> {
        let messages = self.messages.clone();
        let answered =
            self.with_engine(|engine| engine.consult(&engine.seat(&messages), &[], request));
        let answered = answered.map_err(|refusal| refusal.message)?;
        answered.map_err(|refusal| refusal.message)
    }
}
