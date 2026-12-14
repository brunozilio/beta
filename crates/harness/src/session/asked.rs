use super::Session;
use sdk::hook::Llm;

const TITLE_CHARS: usize = 60;

impl Session<'_> {
    pub fn llm(&mut self, request: Llm) -> Result<String, String> {
        let messages = self.messages.clone();
        let answered =
            self.with_engine(|engine| engine.consult(&engine.seat(&messages), &[], request));
        let answered = answered.map_err(|refusal| refusal.message)?;
        answered.map_err(|refusal| refusal.message)
    }

    pub fn set_title(&mut self, title: &str) -> Result<String, String> {
        let chosen: String = title.trim().chars().take(TITLE_CHARS).collect();
        if chosen.is_empty() {
            return Err("give the session a title: /rename <title>".to_string());
        }
        self.log().title(&self.id, &chosen)?;
        Ok(chosen)
    }

    pub fn ran(&self) -> &[String] {
        &self.ran
    }

    pub fn commanded(&self) -> Option<&str> {
        self.commanded.as_deref()
    }

    pub fn suggesting(&self) -> bool {
        self.saved.suggest
    }

    pub fn set_suggesting(&mut self, on: bool) -> Result<(), String> {
        self.saved.suggest = on;
        self.save()
    }

    pub fn insightful(&self) -> bool {
        self.saved.insights
    }

    pub fn set_insightful(&mut self, on: bool) -> Result<(), String> {
        self.saved.insights = on;
        self.save()
    }
}
